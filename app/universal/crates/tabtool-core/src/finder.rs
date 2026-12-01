//! Find: the next cell whose text contains a query, in reading order.

use std::ops::Range;

use crate::RowSource;
use crate::needle::CaseInsensitiveNeedle;
use crate::parallel_scan;

/// A cell of a row source: a model row and a column.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CellPosition {
    /// Model row, from 0.
    pub row: usize,
    /// Column, from 0.
    pub column: usize,
}

/// What [`CellFinder::find`] found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FindOutcome {
    /// The first matching cell after the start.
    Found(CellPosition),
    /// No shown cell contains the query.
    NotFound,
    /// `should_stop` asked to stop.
    Stopped,
}

/// Finds the next cell whose text contains a query, in reading order.
///
/// The search runs over the displayed rows (all rows, or the rows a filter
/// lets through), left to right and top to bottom, or the reverse when going
/// back. It starts right after `after` and wraps around once, so the start
/// cell itself is the last one checked. Matching is a case-insensitive
/// "contains" on folded text, the same as the filter's Contains operator.
pub struct CellFinder;

impl CellFinder {
    /// Searches `source` for `query`.
    ///
    /// `rows` holds the ascending model rows that are shown, or `None` for all
    /// rows. `after` is the cell to search after; its row need not be shown:
    /// the search then starts at the next shown row in the search direction.
    /// `None` starts before the first cell (or after the last when going
    /// back). `should_stop` is called on the calling thread with the number of
    /// rows checked, before each wave of chunks and once at the end. An empty
    /// query finds nothing.
    pub fn find(
        query: &str,
        source: &dyn RowSource,
        rows: Option<&[usize]>,
        after: Option<CellPosition>,
        forward: bool,
        should_stop: impl FnMut(usize) -> bool,
    ) -> FindOutcome {
        let count = rows.map_or_else(|| source.row_count(), <[usize]>::len);
        let columns = source.column_count();
        if query.is_empty() || count == 0 || columns == 0 {
            return FindOutcome::NotFound;
        }
        let model_row = |index: usize| rows.map_or(index, |rows| rows[index]);
        let needle = CaseInsensitiveNeedle::new(query);

        // The display index the search begins on and the column it starts
        // after (forward) or before (back); -1 and `columns` mean the whole
        // row.
        let mut first = if forward { 0 } else { count - 1 };
        let mut column = if forward { -1 } else { columns as isize };
        if let Some(start) = after {
            let index = insertion_index(start.row, rows, count);
            if index < count && model_row(index) == start.row {
                first = index;
                column = start.column.min(columns) as isize;
            } else if forward {
                first = index % count;
            } else {
                first = (index + count - 1) % count;
            }
        }

        // Step `count` is the start row again, for the cells before the start.
        let position = |step: usize| {
            if forward {
                (first + step) % count
            } else {
                (first + count - step) % count
            }
        };
        let clamp = |column: isize| column.clamp(0, columns as isize) as usize;
        let checked_columns = |step: usize| -> Range<usize> {
            match (step == 0, step == count, forward) {
                (true, _, true) => clamp(column + 1)..columns,
                (true, _, false) => 0..clamp(column),
                (false, true, true) => 0..clamp(column + 1),
                (false, true, false) => clamp(column)..columns,
                (false, false, _) => 0..columns,
            }
        };

        let chunks = parallel_scan::run(
            count + 1,
            should_stop,
            |results: &[Option<CellPosition>]| results.iter().any(Option::is_some),
            |steps| {
                let models: Vec<usize> = steps
                    .clone()
                    .map(|step| model_row(position(step)))
                    .collect();
                let cells = source.cells_of_rows(&models);
                for ((step, &row), cells) in steps.zip(&models).zip(&cells) {
                    let is_match = |&column: &usize| {
                        cells.get(column).is_some_and(|cell| needle.is_found(cell))
                    };
                    let range = checked_columns(step);
                    let found = if forward {
                        range.into_iter().find(is_match)
                    } else {
                        range.rev().find(is_match)
                    };
                    if let Some(column) = found {
                        return Some(CellPosition { row, column });
                    }
                }
                None
            },
        );
        match chunks {
            None => FindOutcome::Stopped,
            Some(chunks) => chunks
                .into_iter()
                .flatten()
                .next()
                .map_or(FindOutcome::NotFound, FindOutcome::Found),
        }
    }
}

/// The display index of the first shown row at or after model row `row`.
fn insertion_index(row: usize, rows: Option<&[usize]>, count: usize) -> usize {
    match rows {
        Some(rows) => rows.partition_point(|&shown| shown < row),
        None => row.min(count),
    }
}
