//! The decoded-block cache behind [`LargeCSVSource`].

use std::collections::HashMap;
use std::sync::Arc;

use super::LargeCSVSource;
use crate::block::LargeBlock;
use crate::index::RowIndex;
use crate::overlay::CellKey;
use crate::{LargeFile, lock};

const CACHE_CAPACITY: usize = 64;

/// One decoded 64-row block in the cache.
pub(super) struct CachedBlock {
    block: Arc<LargeBlock>,
    /// The index end the block was decoded at; a longer block re-decodes.
    end: usize,
    last_use: u64,
}

impl LargeCSVSource {
    // MARK: Blocks

    /// Rows whose end is known: all of them once indexing is done, else all but
    /// the one still being scanned.
    pub(super) fn visible_rows(&self, scanned_bytes: usize, row_count: usize) -> usize {
        if scanned_bytes >= self.file.size() {
            row_count
        } else {
            row_count.saturating_sub(1)
        }
    }

    pub(super) fn header_offset(&self) -> usize {
        lock(&self.state).header_rows
    }

    pub(super) fn base_cell(&self, physical: usize, column: usize) -> String {
        let Some(block) = self.block(physical / LargeFile::BLOCK_ROWS) else {
            return String::new();
        };
        let row = physical % LargeFile::BLOCK_ROWS;
        block
            .rows
            .get(row)
            .and_then(|fields| fields.get(column))
            .cloned()
            .unwrap_or_default()
    }

    /// The block index, refreshed when the scan has advanced. Only a new scan
    /// position copies the checkpoints; cached blocks then validate their end
    /// against it.
    fn index(&self) -> Arc<RowIndex> {
        let counters = self.indexer.counters();
        {
            let state = lock(&self.state);
            if state.index.scanned_bytes == counters.scanned_bytes
                && state.index.row_count == counters.row_count
            {
                return Arc::clone(&state.index);
            }
        }
        let fresh = Arc::new(self.indexer.snapshot());
        let mut state = lock(&self.state);
        // A thread that read older counters must not replace a newer index.
        if fresh.scanned_bytes > state.index.scanned_bytes
            || (fresh.scanned_bytes == state.index.scanned_bytes
                && fresh.row_count > state.index.row_count)
        {
            state.index = fresh;
        }
        Arc::clone(&state.index)
    }

    /// Reads the blocks of `rows` straight from the file, bypassing the cache
    /// the grid uses, so several threads can scan at once without evicting
    /// the rows on screen. Each block is decoded once per call; edits win over
    /// the file's bytes, as in [`LargeCSVSource::cell`].
    pub(super) fn block_cells(&self, rows: &[usize]) -> Vec<Vec<String>> {
        let index = self.index();
        let offset = self.header_offset();
        let count = self
            .visible_rows(index.scanned_bytes, index.row_count)
            .saturating_sub(offset);
        let columns = index.max_field_count.min(LargeFile::MAX_COLUMNS);
        let file_size = index.scanned_bytes.min(self.file.size());
        let readable = self.file.is_readable();
        let edits = if self.overlay.is_empty() {
            HashMap::new()
        } else {
            self.overlay.copy()
        };
        let mut decoded: Option<(usize, Vec<Vec<String>>)> = None;
        rows.iter()
            .map(|&row| {
                if !readable || row >= count {
                    return vec![String::new(); columns];
                }
                let physical = row + offset;
                let number = physical / LargeFile::BLOCK_ROWS;
                if decoded
                    .as_ref()
                    .is_none_or(|(decoded, _)| *decoded != number)
                {
                    let rows = index.block_range(number, file_size).map(|range| {
                        self.file.with_bytes(range, |bytes| {
                            LargeBlock::decode_indexed(
                                bytes,
                                &self.configuration,
                                index.block_row_count(number),
                            )
                            .rows
                        })
                    });
                    decoded = Some((number, rows.unwrap_or_default()));
                }
                let block_rows = decoded.as_ref().map_or(&[][..], |(_, rows)| rows);
                let mut cells = block_rows
                    .get(physical % LargeFile::BLOCK_ROWS)
                    .cloned()
                    .unwrap_or_default();
                cells.resize(columns, String::new());
                if !edits.is_empty() {
                    for (column, cell) in cells.iter_mut().enumerate() {
                        if let Some(text) = edits.get(&CellKey {
                            row: physical,
                            column,
                        }) {
                            cell.clone_from(text);
                        }
                    }
                }
                cells
            })
            .collect()
    }

    /// The decoded block, from the cache or the file; `None` when it is not
    /// indexed or the mapped file was truncated or rewritten. A file replaced
    /// at the path (a save) still reads from the mapping.
    pub(super) fn block(&self, number: usize) -> Option<Arc<LargeBlock>> {
        let index = self.index();
        let file_size = index.scanned_bytes.min(self.file.size());
        let range = index.block_range(number, file_size)?;
        if let Some(hit) = self.lookup(number, range.end) {
            return Some(hit);
        }
        if !self.file.is_readable() {
            return None;
        }
        let bytes = self.file.with_bytes(range.clone(), <[u8]>::to_vec);
        let block = Arc::new(LargeBlock::decode_indexed(
            &bytes,
            &self.configuration,
            index.block_row_count(number),
        ));
        Some(self.store(number, block, range.end))
    }

    fn lookup(&self, number: usize, end: usize) -> Option<Arc<LargeBlock>> {
        let mut state = lock(&self.state);
        state.use_counter += 1;
        let last_use = state.use_counter;
        let is_hit = state
            .cache
            .get(&number)
            .is_some_and(|entry| entry.end == end);
        if !is_hit {
            state.cache_misses += 1;
            return None;
        }
        state.cache_hits += 1;
        let entry = state.cache.get_mut(&number).expect("the entry was checked");
        entry.last_use = last_use;
        Some(Arc::clone(&entry.block))
    }

    fn store(&self, number: usize, block: Arc<LargeBlock>, end: usize) -> Arc<LargeBlock> {
        let mut state = lock(&self.state);
        state.use_counter += 1;
        let last_use = state.use_counter;
        state.cache.insert(
            number,
            CachedBlock {
                block: Arc::clone(&block),
                end,
                last_use,
            },
        );
        if state.cache.len() > CACHE_CAPACITY
            && let Some(oldest) = state
                .cache
                .iter()
                .min_by_key(|(_, entry)| entry.last_use)
                .map(|(&number, _)| number)
        {
            state.cache.remove(&oldest);
        }
        block
    }
}
