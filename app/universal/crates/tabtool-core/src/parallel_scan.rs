//! Runs a scan over many rows on every core, a wave of chunks at a time.
//!
//! Between waves the calling thread asks `should_stop`, so a scan can report
//! progress and be cancelled without the chunks knowing about either.

use std::num::NonZero;
use std::ops::Range;
use std::thread;

/// Rows per chunk: large enough to amortize a block decode, small enough that
/// a wave ends within tens of milliseconds.
pub(crate) const CHUNK_ROWS: usize = 16_384;

/// Calls `scan` for the chunks of `0..count` and returns their results in
/// order, or `None` when `should_stop` asks to stop.
///
/// `should_stop` gets the number of positions done, before every wave and once
/// at the end. `is_settled` sees the results so far after each wave; when it
/// returns `true` the scan ends early with those results. The first chunk of a
/// wave runs on the calling thread, so a small scan starts no thread.
pub(crate) fn run<T: Send>(
    count: usize,
    mut should_stop: impl FnMut(usize) -> bool,
    is_settled: impl Fn(&[T]) -> bool,
    scan: impl Fn(Range<usize>) -> T + Sync,
) -> Option<Vec<T>> {
    let width = thread::available_parallelism().map_or(1, NonZero::get);
    let mut results = Vec::new();
    let mut done = 0;
    while done < count {
        if should_stop(done) {
            return None;
        }
        let end = count.min(done + width * CHUNK_ROWS);
        let chunks: Vec<Range<usize>> = (done..end)
            .step_by(CHUNK_ROWS)
            .map(|start| start..end.min(start + CHUNK_ROWS))
            .collect();
        thread::scope(|scope| {
            let scan = &scan;
            let others: Vec<_> = chunks[1..]
                .iter()
                .map(|chunk| scope.spawn(move || scan(chunk.clone())))
                .collect();
            results.push(scan(chunks[0].clone()));
            for other in others {
                let result = other
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
                results.push(result);
            }
        });
        done = end;
        if is_settled(&results) {
            return Some(results);
        }
    }
    if should_stop(count) {
        None
    } else {
        Some(results)
    }
}
