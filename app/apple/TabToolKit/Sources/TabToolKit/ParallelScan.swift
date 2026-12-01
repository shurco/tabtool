import Foundation

/// Runs a scan over many rows on every core, a wave of chunks at a time.
///
/// Between waves the calling thread asks `shouldStop`, so a scan can report
/// progress and be cancelled without the chunks knowing about either.
enum ParallelScan {
    /// Rows per chunk: large enough to amortize a block decode, small enough
    /// that a wave ends within tens of milliseconds.
    static let chunkRows = 16_384

    /// Calls `scan` for the chunks of `0..<count` and returns their results in
    /// order, or `nil` when `shouldStop` asks to stop.
    ///
    /// `shouldStop` gets the number of positions done, before every wave and
    /// once at the end. `isSettled` sees the results so far after each wave;
    /// when it returns true the scan ends early with those results.
    static func run<T>(count: Int, shouldStop: (Int) -> Bool,
                       isSettled: ([T]) -> Bool = { _ in false },
                       scan: (Range<Int>) -> T) -> [T]? {
        let width = max(ProcessInfo.processInfo.activeProcessorCount, 1)
        var results: [T] = []
        var done = 0
        while done < count {
            if shouldStop(done) { return nil }
            let end = min(count, done + width * chunkRows)
            let chunks = stride(from: done, to: end, by: chunkRows).map { $0..<min($0 + chunkRows, end) }
            var wave = [T?](repeating: nil, count: chunks.count)
            wave.withUnsafeMutableBufferPointer { buffer in
                nonisolated(unsafe) let buffer = buffer
                DispatchQueue.concurrentPerform(iterations: chunks.count) { buffer[$0] = scan(chunks[$0]) }
            }
            results += wave.map { $0! }
            done = end
            if isSettled(results) { return results }
        }
        return shouldStop(count) ? nil : results
    }
}
