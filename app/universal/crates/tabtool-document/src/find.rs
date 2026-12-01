//! Find and Go to Row: the find bar's state and the searches behind it.
//!
//! Find walks the displayed rows (the filter's visible rows, or all rows) in
//! reading order with [`CellFinder`], starting after the last match or the
//! selection and wrapping once. An in-memory table is searched on the spot; a
//! large file is searched on a worker thread that a newer find, a query
//! change, closing the bar, or a source swap (open, reload, save) cancels.
//! Go to Row selects a row by its 1-based number, as in the row-number column.
//!
//! The state is view state, not document content: it has no undo entry and
//! does not bump the revision.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};

use tabtool_core::{CellFinder, CellPosition, FindOutcome, RowSource};

use crate::Document;
use crate::types::GridSelection;

/// The find bar field that takes keyboard focus when the bar opens.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FindField {
    /// The search text.
    Find,
    /// The row number of Go to Row.
    Row,
}

/// What the find bar reports next to its fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FindStatus {
    /// A large-file search runs; the value is the share of rows checked.
    Searching(f64),
    /// No shown cell contains the query.
    NotFound,
    /// The row lies beyond the rows indexed so far.
    RowNotIndexed(usize),
    /// The row number is not between 1 and the value.
    RowOutOfRange(usize),
    /// The row exists but the applied filter hides it.
    RowHidden(usize),
}

/// A request to scroll a cell into view, numbered so the grid handles each
/// request once.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FindReveal {
    /// The model cell to show.
    pub position: CellPosition,
    /// Grows with every request.
    pub id: u64,
}

/// A large-file search running on a worker thread.
#[derive(Debug)]
struct FindJob {
    cancel: Arc<AtomicBool>,
    /// Rows checked so far, updated before every wave of chunks.
    checked: Arc<AtomicUsize>,
    /// Rows to check: the shown rows plus the start row checked again.
    total: usize,
    /// `None` only after the result was taken.
    handle: Option<JoinHandle<FindOutcome>>,
}

impl Drop for FindJob {
    /// Stops the search and joins the worker, so no thread keeps the source's
    /// mapping alive after the job is gone.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// The find bar of one document.
#[derive(Debug, Default)]
pub struct FindModel {
    query: String,
    is_bar_visible: bool,
    /// The field to focus once; the bar clears it after focusing.
    pub focus: Option<FindField>,
    /// The text of the Row field.
    pub row_text: String,
    last_match: Option<CellPosition>,
    status: Option<FindStatus>,
    reveal: Option<FindReveal>,
    job: Option<FindJob>,
}

impl FindModel {
    /// The search text.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Whether the find bar is shown.
    pub fn is_bar_visible(&self) -> bool {
        self.is_bar_visible
    }

    /// The cell the last search found.
    pub fn last_match(&self) -> Option<CellPosition> {
        self.last_match
    }

    /// The status to show: the progress of a running search, or the outcome
    /// of the last search or Go to Row.
    pub fn status(&self) -> Option<FindStatus> {
        match &self.job {
            Some(job) => {
                let checked = job.checked.load(Ordering::Relaxed);
                Some(FindStatus::Searching(
                    (checked as f64 / job.total.max(1) as f64).min(1.0),
                ))
            }
            None => self.status,
        }
    }

    /// The latest scroll request; the grid remembers the last `id` it handled.
    pub fn reveal(&self) -> Option<FindReveal> {
        self.reveal
    }

    /// Stops a running search; its result never lands.
    pub(crate) fn cancel_job(&mut self) {
        self.job = None;
    }

    fn request_reveal(&mut self, position: CellPosition) {
        let id = self.reveal.map_or(1, |reveal| reveal.id + 1);
        self.reveal = Some(FindReveal { position, id });
    }
}

impl Document {
    /// The find bar of this document.
    pub fn find(&self) -> &FindModel {
        &self.find
    }

    /// The find bar of this document, for its fields.
    pub fn find_mut(&mut self) -> &mut FindModel {
        &mut self.find
    }

    /// Whether Find and Go to Row are available: the document has rows to
    /// read. A large file qualifies while it is still indexing (the rows
    /// indexed so far are searched); a streaming save leaves no rows.
    pub fn can_find(&self) -> bool {
        self.row_source().is_some()
    }

    /// Shows the find bar and asks it to focus `field`.
    pub fn show_find(&mut self, field: FindField) {
        if !self.can_find() {
            return;
        }
        self.find.is_bar_visible = true;
        self.find.focus = Some(field);
    }

    /// Hides the find bar and cancels a running search.
    pub fn close_find(&mut self) {
        self.find.is_bar_visible = false;
        self.find.focus = None;
        self.find.cancel_job();
    }

    /// Replaces the search text. A change cancels a running search and
    /// forgets the last match and the status.
    pub fn set_find_query(&mut self, query: &str) {
        if self.find.query == query {
            return;
        }
        query.clone_into(&mut self.find.query);
        self.find.cancel_job();
        self.find.last_match = None;
        self.find.status = None;
    }

    /// Finds the next cell containing the query, in reading order.
    pub fn find_next(&mut self) {
        self.find_step(true);
    }

    /// Finds the previous cell containing the query.
    pub fn find_previous(&mut self) {
        self.find_step(false);
    }

    /// Selects the row numbered `text` (1-based, as in the row-number column)
    /// and scrolls it into view, or reports why it cannot. Text that is not a
    /// whole number does nothing.
    ///
    /// While a large file is indexing, a number beyond the rows indexed so far
    /// reports [`FindStatus::RowNotIndexed`]; otherwise a number outside
    /// `1...rows` reports [`FindStatus::RowOutOfRange`]. A row the filter
    /// hides reports [`FindStatus::RowHidden`].
    pub fn go_to_row(&mut self, text: &str) {
        let Some(row_count) = self.row_source().map(RowSource::row_count) else {
            return;
        };
        let Ok(number) = text.trim().parse::<i64>() else {
            return;
        };
        let number = usize::try_from(number).unwrap_or(0);
        if number == 0 || number > row_count {
            let is_indexing = self
                .large
                .as_ref()
                .is_some_and(|large| !large.indexer.is_finished());
            self.find.status = Some(if is_indexing && number > row_count {
                FindStatus::RowNotIndexed(number)
            } else {
                FindStatus::RowOutOfRange(row_count)
            });
            return;
        }
        let row = number - 1;
        if self
            .row_filter
            .visible_rows
            .as_ref()
            .is_some_and(|rows| rows.binary_search(&row).is_err())
        {
            self.find.status = Some(FindStatus::RowHidden(number));
            return;
        }
        let column = self.selection.columns.first().copied().unwrap_or(0);
        self.selection = GridSelection {
            rows: BTreeSet::from([row]),
            columns: BTreeSet::new(),
        };
        self.find.status = None;
        self.find.request_reveal(CellPosition { row, column });
    }

    /// Publishes a finished large-file search; polling calls it.
    pub(crate) fn poll_find_job(&mut self) {
        let finished = self
            .find
            .job
            .as_ref()
            .and_then(|job| job.handle.as_ref())
            .is_some_and(JoinHandle::is_finished);
        if !finished {
            return;
        }
        let outcome = self
            .find
            .job
            .take()
            .and_then(|mut job| job.handle.take())
            .and_then(|handle| handle.join().ok());
        if let Some(outcome) = outcome {
            self.land_find(outcome);
        }
    }

    fn find_step(&mut self, forward: bool) {
        if self.find.query.is_empty() || !self.can_find() {
            return;
        }
        self.find.cancel_job();
        let after = self.find_start(forward);
        let query = self.find.query.clone();
        if let Some(large) = &self.large {
            let source = Arc::clone(&large.source);
            // ponytail: copies the visible rows for the worker; share them
            // behind an Arc if huge filtered finds show up as a hitch.
            let rows = self.row_filter.visible_rows.clone();
            let total = rows.as_ref().map_or_else(|| source.row_count(), Vec::len) + 1;
            let cancel = Arc::new(AtomicBool::new(false));
            let checked = Arc::new(AtomicUsize::new(0));
            let worker_cancel = Arc::clone(&cancel);
            let worker_checked = Arc::clone(&checked);
            let spawned = thread::Builder::new()
                .name("tabtool-find".to_owned())
                .spawn(move || {
                    CellFinder::find(
                        &query,
                        source.as_ref(),
                        rows.as_deref(),
                        after,
                        forward,
                        |rows| {
                            worker_checked.store(rows, Ordering::Relaxed);
                            worker_cancel.load(Ordering::Relaxed)
                        },
                    )
                });
            if let Ok(handle) = spawned {
                self.find.job = Some(FindJob {
                    cancel,
                    checked,
                    total,
                    handle: Some(handle),
                });
            }
            return;
        }
        let Some(table) = self.table.as_deref() else {
            return;
        };
        let rows = self.row_filter.visible_rows.as_deref();
        let outcome = CellFinder::find(&query, table, rows, after, forward, |_| false);
        self.land_find(outcome);
    }

    /// The cell a search starts after: the last match while the selection is
    /// exactly its row, else the edge of the first selected row, else none.
    fn find_start(&self, forward: bool) -> Option<CellPosition> {
        let selected = &self.selection.rows;
        if let Some(last) = self.find.last_match
            && selected.len() == 1
            && selected.contains(&last.row)
        {
            return Some(last);
        }
        let &row = selected.first()?;
        let source = self.row_source()?;
        let columns = source.column_count();
        if !forward {
            return Some(CellPosition {
                row,
                column: columns,
            });
        }
        // Searching from before the row's first cell visits the cells in the
        // same order as searching after the last cell of the shown row before
        // it, wrapping to the last shown row for the first.
        let rows = self.row_filter.visible_rows.as_deref();
        let count = rows.map_or_else(|| source.row_count(), <[usize]>::len);
        if count == 0 || columns == 0 {
            return None;
        }
        let index = rows.map_or(row.min(count), |rows| {
            rows.partition_point(|&shown| shown < row)
        });
        let previous = (index + count - 1) % count;
        Some(CellPosition {
            row: rows.map_or(previous, |rows| rows[previous]),
            column: columns - 1,
        })
    }

    fn land_find(&mut self, outcome: FindOutcome) {
        match outcome {
            FindOutcome::Found(position) => {
                self.find.last_match = Some(position);
                self.find.status = None;
                self.selection = GridSelection {
                    rows: BTreeSet::from([position.row]),
                    columns: BTreeSet::new(),
                };
                self.find.request_reveal(position);
            }
            FindOutcome::NotFound => self.find.status = Some(FindStatus::NotFound),
            FindOutcome::Stopped => {}
        }
    }
}
