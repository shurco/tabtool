import Foundation
import TabToolKit

/// What the find bar reports under its fields.
enum FindStatus: Equatable {
    /// A search runs; the value is the share of rows checked.
    case searching(Double)
    case notFound
    /// Go to Row asked for a row the index has not reached yet.
    case rowNotIndexed(Int)
    /// Go to Row asked for a row outside 1...`max`.
    case rowOutOfRange(max: Int)
    /// Go to Row asked for a row the applied filter hides.
    case rowHidden(Int)
}

/// The find bar of one document: the query, the row to go to, the last match
/// and the search in flight.
///
/// Every search runs on a background task, so a large file never blocks the
/// grid; a new search, a new query or closing the bar cancels it. The state is
/// per document and is not undoable.
@MainActor
final class FindModel: ObservableObject {
    enum Field: Hashable { case find, row }

    @Published var query = "" {
        didSet {
            guard query != oldValue else { return }
            cancel()
            lastMatch = nil
            status = nil
        }
    }
    @Published var rowText = ""
    @Published var isBarVisible = false {
        didSet { if !isBarVisible { cancel() } }
    }
    /// The field to focus; the bar reads and clears it.
    @Published var focusRequest: Field?
    @Published var status: FindStatus?
    /// The cell the last search found.
    private(set) var lastMatch: CellPosition?

    private var search: Task<Void, Never>?
    /// Tells progress reports of a cancelled search from those of the current one.
    private var generation = 0

    nonisolated init() {}

    deinit {
        search?.cancel()
    }

    /// Opens the bar with `field` focused.
    func show(_ field: Field) {
        isBarVisible = true
        focusRequest = field
    }

    /// Stops a running search.
    func cancel() {
        search?.cancel()
        search = nil
        generation += 1
        if case .searching = status { status = nil }
    }

    /// Searches `source` off the main actor and calls `found` with the match.
    func run(forward: Bool, in source: any RowSource, rows: [Int]?, after start: CellPosition?,
             found: @escaping @MainActor (CellPosition) -> Void) {
        cancel()
        let current = generation
        let query = query
        let total = max((rows?.count ?? source.rowCount) + 1, 1)
        status = .searching(0)
        search = Task.detached(priority: .userInitiated) { [weak self] in
            let outcome = CellFinder.find(query, in: source, rows: rows, after: start, forward: forward) { done in
                Task { @MainActor in self?.report(Double(done) / Double(total), generation: current) }
                return Task.isCancelled
            }
            await MainActor.run {
                guard let self, !Task.isCancelled, self.generation == current else { return }
                self.search = nil
                switch outcome {
                case .found(let position):
                    self.lastMatch = position
                    self.status = nil
                    found(position)
                case .notFound:
                    self.status = .notFound
                case .stopped:
                    break
                }
            }
        }
    }

    private func report(_ fraction: Double, generation reported: Int) {
        guard generation == reported, case .searching = status else { return }
        status = .searching(fraction)
    }
}
