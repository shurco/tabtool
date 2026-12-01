import Combine
import Foundation
import TabToolKit

/// A cell the grid should scroll into view. `id` changes with every request,
/// so asking for the same cell twice scrolls twice.
struct RevealRequest: Equatable {
    let position: CellPosition
    let id: Int
}

/// Find, Find Next and Previous, and Go to Row: the document side of the find bar.
extension CSVDocument {
    /// Whether find and Go to Row can run: whenever there are rows to show.
    /// A large file being indexed searches the rows indexed so far.
    var canFind: Bool { rowSource != nil }

    /// Opens the find bar on the query field.
    func showFind() {
        guard canFind else { return }
        finder.show(.find)
    }

    /// Opens the find bar on the row field.
    func showGoToRow() {
        guard canFind else { return }
        finder.show(.row)
    }

    func findNext() { find(forward: true) }

    func findPrevious() { find(forward: false) }

    /// Searches from the last match while it is still the selected row, else
    /// from the selected row, else from the top (or the bottom going back).
    private func find(forward: Bool) {
        endEditing()
        guard let source = rowSource, !finder.query.isEmpty else { return }
        let start: CellPosition?
        if let match = finder.lastMatch, selection.rows == IndexSet(integer: match.row) {
            start = match
        } else if let row = selection.rows.first {
            start = CellPosition(row: row, column: forward ? -1 : source.columnCount)
        } else {
            start = nil
        }
        finder.run(forward: forward, in: source, rows: rowFilter.visibleRows, after: start) { [weak self] in
            self?.reveal($0)
        }
    }

    /// Selects the row typed in the row field, numbered as in the row-number
    /// column, and scrolls to it.
    func goToRow() {
        endEditing()
        guard let source = rowSource,
              let number = Int(finder.rowText.trimmingCharacters(in: .whitespaces)) else { return }
        let rowCount = source.rowCount
        guard number >= 1, number <= rowCount else {
            finder.status = isIndexing && number > rowCount
                ? .rowNotIndexed(number) : .rowOutOfRange(max: rowCount)
            return
        }
        let row = number - 1
        if let visible = rowFilter.visibleRows, !visible.contains(row) {
            finder.status = .rowHidden(number)
            return
        }
        finder.status = nil
        reveal(CellPosition(row: row, column: selection.columns.first ?? 0))
    }

    /// Selects the row of `position` and asks the grid to show the cell.
    func reveal(_ position: CellPosition) {
        selection = GridSelection(rows: IndexSet(integer: position.row))
        revealRequest = RevealRequest(position: position, id: (revealRequest?.id ?? 0) + 1)
    }

    /// Makes the find bar's changes republish the document, so the toolbar,
    /// menus and the bar itself update.
    func observeFinder() {
        guard findObservation == nil else { return }
        findObservation = finder.objectWillChange.sink { [weak self] in
            MainActor.assumeIsolated { self?.objectWillChange.send() }
        }
    }
}
