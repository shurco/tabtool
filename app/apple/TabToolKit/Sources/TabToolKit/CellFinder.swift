import Foundation

/// A cell of a row source: a model row and a column.
public struct CellPosition: Hashable, Sendable {
    public var row: Int
    public var column: Int

    public init(row: Int, column: Int) {
        self.row = row
        self.column = column
    }
}

/// Finds the next cell whose text contains a query, in reading order.
///
/// The search runs over the displayed rows (all rows, or the rows a filter
/// lets through), left to right and top to bottom, or the reverse when going
/// back. It starts right after `start` and wraps around once, so the start
/// cell itself is the last one checked. Matching is a case-insensitive
/// "contains" on lowercased text, the same as the filter's Contains operator.
public enum CellFinder {
    public enum Outcome: Equatable, Sendable {
        case found(CellPosition)
        case notFound
        /// `shouldStop` asked to stop.
        case stopped
    }

    /// Searches `source` for `query`.
    ///
    /// - Parameters:
    ///   - rows: Ascending model rows that are shown, or `nil` for all rows.
    ///   - start: The cell to search after. Its row need not be shown: the
    ///     search then starts at the next shown row in the search direction.
    ///     `nil` starts before the first cell (or after the last when going back).
    ///   - shouldStop: Called on the calling thread with the number of rows
    ///     checked, before each wave of chunks and once at the end.
    public static func find(_ query: String, in source: some RowSource, rows: [Int]? = nil,
                            after start: CellPosition?, forward: Bool = true,
                            shouldStop: (Int) -> Bool = { _ in false }) -> Outcome {
        let count = rows?.count ?? source.rowCount
        let columns = source.columnCount
        guard !query.isEmpty, count > 0, columns > 0 else { return .notFound }
        func modelRow(_ index: Int) -> Int { rows?[index] ?? index }
        let needle = CaseInsensitiveNeedle(query)

        // The display index the search begins on and the column it starts
        // after (forward) or before (back); -1 and `columns` mean the whole row.
        var first = forward ? 0 : count - 1
        var column = forward ? -1 : columns
        if let start {
            let index = insertionIndex(of: start.row, in: rows, count: count)
            if index < count, modelRow(index) == start.row {
                first = index
                column = start.column
            } else {
                first = forward ? index % count : (index - 1 + count) % count
            }
        }

        // Step `count` is the start row again, for the cells before the start.
        func position(_ step: Int) -> Int {
            ((forward ? first + step : first - step) % count + count) % count
        }
        func columnOrder(_ step: Int) -> [Int] {
            let all = forward ? Array(0..<columns) : Array((0..<columns).reversed())
            if step == 0 { return all.filter { forward ? $0 > column : $0 < column } }
            if step == count { return all.filter { forward ? $0 <= column : $0 >= column } }
            return all
        }

        let chunks = ParallelScan.run(count: count + 1, shouldStop: shouldStop,
                                      isSettled: { $0.contains { $0 != nil } }) { steps in
            let models = steps.map { modelRow(position($0)) }
            for (step, (row, cells)) in zip(steps, zip(models, source.cells(ofRows: models))) {
                for column in columnOrder(step) where column < cells.count
                    && needle.isFound(in: cells[column]) {
                    return CellPosition(row: row, column: column)
                }
            }
            return nil
        }
        guard let chunks else { return .stopped }
        return chunks.lazy.compactMap { $0 }.first.map(Outcome.found) ?? .notFound
    }

    /// The display index of the first shown row at or after model row `row`.
    private static func insertionIndex(of row: Int, in rows: [Int]?, count: Int) -> Int {
        guard let rows else { return min(max(row, 0), count) }
        var low = 0, high = rows.count
        while low < high {
            let middle = (low + high) / 2
            if rows[middle] < row { low = middle + 1 } else { high = middle }
        }
        return low
    }
}
