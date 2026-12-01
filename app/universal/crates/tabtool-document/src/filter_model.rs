//! The row filter of one document: the criteria being edited, the filter that
//! is applied, and the rows it lets through.
//!
//! The draft `criteria` are edited freely and affect nothing until applied.
//! The applied filter is a snapshot: `visible_rows` is evaluated by an apply
//! or a refresh, never by a cell edit, so rows do not vanish while they are
//! typed into. The state is per document and is not undoable.
//!
//! An in-memory table is evaluated on the spot. A large file is scanned on a
//! worker thread ([`RowFilterModel::start`]); the previous result stays in
//! place until the scan lands through [`RowFilterModel::poll_job`], and a
//! newer apply, a clear or a dropped model cancels it.
//!
//! The document side owns availability, evaluation against its table, the
//! row-structure lock that applies while a filter is active, the filtered
//! table used by export, and the selection trim after an apply.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};

use tabtool_core::{ColumnId, CriterionId, FilterCriterion, FilterOperator, RowFilter, RowSource};

mod document;

static NEXT_CRITERION_ID: AtomicU64 = AtomicU64::new(1);

/// One draft filter row with its own identity.
fn new_criterion() -> FilterCriterion {
    FilterCriterion {
        id: NEXT_CRITERION_ID.fetch_add(1, Ordering::Relaxed),
        is_enabled: true,
        column_id: None,
        op: FilterOperator::Contains,
        value: String::new(),
    }
}

/// A filter scan running on a worker thread.
#[derive(Debug)]
struct FilterJob {
    /// The filter that becomes `applied` when the scan lands.
    filter: RowFilter,
    cancel: Arc<AtomicBool>,
    /// Rows scanned so far, updated before every wave of chunks.
    scanned: Arc<AtomicUsize>,
    row_count: usize,
    /// `None` only after the result was taken.
    handle: Option<JoinHandle<Option<Vec<usize>>>>,
}

impl Drop for FilterJob {
    /// Stops the scan and joins the worker, so no thread keeps the source's
    /// mapping alive after the job is gone.
    // ponytail: joining blocks for at most one wave of chunks (tens of
    // milliseconds); detach instead if that ever shows up as a hitch.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// The row filter of one document: the draft criteria, the applied filter and
/// the rows it lets through.
///
/// The state is view state, not document content: it has no undo entry and
/// does not bump the revision.
#[derive(Debug)]
pub struct RowFilterModel {
    /// The filter bar rows. Never empty.
    pub criteria: Vec<FilterCriterion>,
    /// The applied filter, or `None` when the whole table is visible.
    pub applied: Option<RowFilter>,
    /// Ascending model indexes of the rows that pass `applied`; `None` when no
    /// filter is applied.
    pub visible_rows: Option<Vec<usize>>,
    /// Whether the filter bar is shown; hiding it keeps an applied filter.
    pub is_bar_visible: bool,
    /// The columns of the source at the last apply or refresh.
    known_column_ids: Vec<ColumnId>,
    /// The background scan of a large file, if one runs.
    job: Option<FilterJob>,
    /// The filter of a scan a streaming save stopped, to re-run afterwards.
    interrupted: Option<RowFilter>,
}

impl Default for RowFilterModel {
    fn default() -> Self {
        Self {
            criteria: vec![new_criterion()],
            applied: None,
            visible_rows: None,
            is_bar_visible: false,
            known_column_ids: Vec::new(),
            job: None,
            interrupted: None,
        }
    }
}

impl RowFilterModel {
    /// Whether an applied filter currently narrows the rows.
    pub fn is_filtering(&self) -> bool {
        self.applied.is_some()
    }

    /// The share of rows the running background scan has read, or `None`
    /// when no scan runs.
    pub fn progress(&self) -> Option<f64> {
        let job = self.job.as_ref()?;
        if job.row_count == 0 {
            return Some(1.0);
        }
        let scanned = job.scanned.load(Ordering::Relaxed);
        Some((scanned as f64 / job.row_count as f64).min(1.0))
    }

    /// Applies every enabled criterion of the draft (AND).
    pub fn apply_all(&mut self, source: &dyn RowSource, decimal_mark: &str) {
        let filter = self.draft_filter();
        self.evaluate(filter, source, decimal_mark);
    }

    /// Applies one draft criterion alone, even when its checkbox is off.
    pub fn apply(&mut self, criterion_id: CriterionId, source: &dyn RowSource, decimal_mark: &str) {
        let Some(filter) = self.single_filter(criterion_id) else {
            return;
        };
        self.evaluate(filter, source, decimal_mark);
    }

    /// Removes the applied filter, cancels a running scan and resets the draft
    /// to one empty row.
    pub fn clear(&mut self) {
        self.job = None;
        self.interrupted = None;
        self.applied = None;
        self.visible_rows = None;
        self.criteria = vec![new_criterion()];
    }

    /// Inserts an empty criterion after `after`, or at the end for an unknown
    /// id.
    pub fn add_criterion(&mut self, after: CriterionId) {
        let index = self
            .criteria
            .iter()
            .position(|criterion| criterion.id == after)
            .map_or(self.criteria.len(), |index| index + 1);
        self.criteria.insert(index, new_criterion());
    }

    /// Gives every draft criterion that has no column the column `id`, so a
    /// new row starts on a real column instead of matching nothing.
    pub fn fill_missing_columns(&mut self, id: ColumnId) {
        for criterion in &mut self.criteria {
            if criterion.column_id.is_none() {
                criterion.column_id = Some(id);
            }
        }
    }

    /// Removes a criterion; the last remaining row is reset instead, so the
    /// bar always has a row to edit.
    pub fn remove_criterion(&mut self, id: CriterionId) {
        self.criteria.retain(|criterion| criterion.id != id);
        if self.criteria.is_empty() {
            self.criteria = vec![new_criterion()];
        }
    }

    /// Re-evaluates the applied filter against the current rows and forgets
    /// columns that no longer exist: a draft criterion loses its column, an
    /// applied one is dropped, and the filter ends when none is active.
    ///
    /// A reload gives every column a new identity; that case keeps the
    /// criteria on the columns at the same positions.
    pub fn refresh(&mut self, source: &dyn RowSource, decimal_mark: &str) {
        if let Some(filter) = self.refreshed_filter(source) {
            self.evaluate(filter, source, decimal_mark);
        }
    }

    /// Every enabled criterion of the draft.
    pub(crate) fn draft_filter(&self) -> RowFilter {
        RowFilter {
            criteria: self.criteria.clone(),
        }
    }

    /// One draft criterion alone and enabled, or `None` for an unknown id.
    pub(crate) fn single_filter(&self, criterion_id: CriterionId) -> Option<RowFilter> {
        let mut criterion = self
            .criteria
            .iter()
            .find(|criterion| criterion.id == criterion_id)
            .cloned()?;
        criterion.is_enabled = true;
        Some(RowFilter {
            criteria: vec![criterion],
        })
    }

    /// The first half of [`RowFilterModel::refresh`]: forgets missing
    /// columns and returns the filter to re-evaluate, or `None` when nothing
    /// is applied or pending.
    ///
    /// A running scan's filter wins over the applied one, because it is the
    /// newer request.
    pub(crate) fn refreshed_filter(&mut self, source: &dyn RowSource) -> Option<RowFilter> {
        let column_ids = source.column_ids();
        self.remap_replaced_columns(&column_ids);
        let remaining: HashSet<ColumnId> = column_ids.into_iter().collect();
        let is_missing = |criterion: &FilterCriterion| {
            criterion
                .column_id
                .is_some_and(|id| !remaining.contains(&id))
        };
        for criterion in &mut self.criteria {
            if is_missing(criterion) {
                criterion.column_id = None;
            }
        }
        let mut filter = match &self.job {
            Some(job) => job.filter.clone(),
            None => self.applied.clone()?,
        };
        filter.criteria.retain(|criterion| !is_missing(criterion));
        Some(filter)
    }

    /// Moves the criteria to the new columns when none of the known columns
    /// survived and the column count did not change.
    fn remap_replaced_columns(&mut self, column_ids: &[ColumnId]) {
        let known = std::mem::replace(&mut self.known_column_ids, column_ids.to_vec());
        if known.is_empty() || known.len() != column_ids.len() {
            return;
        }
        let known_ids: HashSet<ColumnId> = known.iter().copied().collect();
        if column_ids.iter().any(|id| known_ids.contains(id)) {
            return;
        }
        let replacements: HashMap<ColumnId, ColumnId> =
            known.into_iter().zip(column_ids.iter().copied()).collect();
        for criterion in &mut self.criteria {
            remap_column(criterion, &replacements);
        }
        let pending = self.job.as_mut().map(|job| &mut job.filter);
        for filter in self.applied.iter_mut().chain(pending) {
            for criterion in &mut filter.criteria {
                remap_column(criterion, &replacements);
            }
        }
    }

    /// Applies `filter`, or removes the applied filter when no criterion of it
    /// is active, so an empty bar never reports a filtered view.
    pub(crate) fn evaluate(
        &mut self,
        filter: RowFilter,
        source: &dyn RowSource,
        decimal_mark: &str,
    ) {
        if !self.prepare(&filter, source, decimal_mark) {
            return;
        }
        self.visible_rows = Some(filter.matching_rows(source, decimal_mark));
        self.applied = Some(filter);
    }

    /// Starts scanning `source` for `filter` on a worker thread.
    ///
    /// An inactive filter removes the applied one at once, like
    /// [`RowFilterModel::evaluate`]. Otherwise the applied filter and its rows
    /// stay until [`RowFilterModel::poll_job`] collects the result.
    pub(crate) fn start<S>(&mut self, filter: RowFilter, source: Arc<S>, decimal_mark: &str)
    where
        S: RowSource + Send + Sync + 'static,
    {
        if !self.prepare(&filter, source.as_ref(), decimal_mark) {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let scanned = Arc::new(AtomicUsize::new(0));
        let row_count = source.row_count();
        let worker_filter = filter.clone();
        let worker_cancel = Arc::clone(&cancel);
        let worker_scanned = Arc::clone(&scanned);
        let decimal_mark = decimal_mark.to_owned();
        let handle = thread::Builder::new()
            .name("tabtool-filter".to_owned())
            .spawn(move || {
                worker_filter.matching_rows_until(source.as_ref(), &decimal_mark, |rows| {
                    worker_scanned.store(rows, Ordering::Relaxed);
                    worker_cancel.load(Ordering::Relaxed)
                })
            });
        // A thread that cannot start leaves the previous result in place.
        let Ok(handle) = handle else {
            return;
        };
        self.job = Some(FilterJob {
            filter,
            cancel,
            scanned,
            row_count,
            handle: Some(handle),
        });
    }

    /// Publishes a finished background scan. Returns `true` when the visible
    /// rows changed.
    pub(crate) fn poll_job(&mut self) -> bool {
        let finished = self
            .job
            .as_ref()
            .and_then(|job| job.handle.as_ref())
            .is_some_and(JoinHandle::is_finished);
        if !finished {
            return false;
        }
        let Some(mut job) = self.job.take() else {
            return false;
        };
        let rows = job
            .handle
            .take()
            .and_then(|handle| handle.join().ok().flatten());
        let Some(rows) = rows else {
            return false;
        };
        self.visible_rows = Some(rows);
        self.applied = Some(std::mem::take(&mut job.filter));
        true
    }

    /// Stops a running background scan; its result never lands.
    pub(crate) fn cancel_job(&mut self) {
        self.job = None;
    }

    /// Stops a running background scan and keeps its filter for
    /// [`RowFilterModel::take_interrupted`].
    pub(crate) fn interrupt_job(&mut self) {
        if let Some(mut job) = self.job.take() {
            self.interrupted = Some(std::mem::take(&mut job.filter));
        }
    }

    /// The filter of the scan [`RowFilterModel::interrupt_job`] stopped.
    pub(crate) fn take_interrupted(&mut self) -> Option<RowFilter> {
        self.interrupted.take()
    }

    /// Cancels a running scan and records the columns of `source`. Clears the
    /// applied filter and returns `false` when `filter` is inactive.
    fn prepare(&mut self, filter: &RowFilter, source: &dyn RowSource, decimal_mark: &str) -> bool {
        self.job = None;
        self.interrupted = None;
        self.known_column_ids = source.column_ids();
        if !filter.is_active(source, decimal_mark) {
            self.applied = None;
            self.visible_rows = None;
            return false;
        }
        true
    }
}

/// Moves one criterion to its replacement column, if any.
fn remap_column(criterion: &mut FilterCriterion, replacements: &HashMap<ColumnId, ColumnId>) {
    criterion.column_id = criterion
        .column_id
        .and_then(|id| replacements.get(&id).copied());
}
