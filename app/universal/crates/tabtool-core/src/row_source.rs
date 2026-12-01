//! Read-only tabular view used by the grid, filters and sorting.

use crate::{ColumnId, CsvTable};

/// A read-only view of tabular data that a grid can display.
///
/// [`CsvTable`] implements it for in-memory documents. A large-file source can
/// implement it later and materialize only the rows being read.
pub trait RowSource: Send + Sync {
    /// The number of cells in each column.
    fn row_count(&self) -> usize;

    /// The number of columns.
    fn column_count(&self) -> usize;

    /// The identities of the columns, in visual order.
    fn column_ids(&self) -> Vec<ColumnId>;

    /// The column names, or `None` when the data has no header row.
    fn headers(&self) -> Option<Vec<String>>;

    /// Returns the cell text, or an empty string for any invalid index.
    fn cell(&self, row: usize, column: usize) -> String;

    /// The cells of each of `rows`, [`RowSource::column_count`] per row; an
    /// invalid row gives empty cells. A source that decodes in blocks reads
    /// each block once here, so a scan over many rows should use it.
    fn cells_of_rows(&self, rows: &[usize]) -> Vec<Vec<String>> {
        let columns = self.column_count();
        rows.iter()
            .map(|&row| (0..columns).map(|column| self.cell(row, column)).collect())
            .collect()
    }
}

impl RowSource for CsvTable {
    fn row_count(&self) -> usize {
        CsvTable::row_count(self)
    }

    fn column_count(&self) -> usize {
        self.columns.len()
    }

    fn column_ids(&self) -> Vec<ColumnId> {
        self.columns.iter().map(|column| column.id).collect()
    }

    fn headers(&self) -> Option<Vec<String>> {
        CsvTable::headers(self)
    }

    fn cell(&self, row: usize, column: usize) -> String {
        CsvTable::cell(self, row, column)
    }
}
