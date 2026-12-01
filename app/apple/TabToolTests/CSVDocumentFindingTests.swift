import Foundation
import Testing
import TabToolKit
@testable import TabTool

@Suite @MainActor struct CSVDocumentFindingTests {
    private func loaded(_ csv: String) async -> CSVDocument {
        let doc = CSVDocument(data: Data(csv.utf8), fileURL: nil, configuration: .init(),
                              undoManager: UndoManager())
        await doc.load()
        return doc
    }

    private func waitForSearch(_ doc: CSVDocument) async throws {
        var attempts = 0
        while case .searching = doc.finder.status, attempts < 400 {
            try await Task.sleep(for: .milliseconds(10))
            attempts += 1
        }
        try await Task.sleep(for: .milliseconds(10))
    }

    @Test func findNextSelectsAndRevealsMatchesInOrder() async throws {
        let doc = await loaded("a,x\nb,apple\napple,c\n")
        doc.finder.query = "APPLE"

        doc.findNext()
        try await waitForSearch(doc)
        #expect(doc.selection.rows == [1])
        #expect(doc.revealRequest?.position == CellPosition(row: 1, column: 1))

        doc.findNext()
        try await waitForSearch(doc)
        #expect(doc.revealRequest?.position == CellPosition(row: 2, column: 0))

        doc.findPrevious()
        try await waitForSearch(doc)
        #expect(doc.revealRequest?.position == CellPosition(row: 1, column: 1))
    }

    @Test func findStartsFromTheSelectedRow() async throws {
        let doc = await loaded("apple\nb\napple\n")
        doc.finder.query = "apple"
        doc.selection = GridSelection(rows: [1])
        doc.findNext()
        try await waitForSearch(doc)
        #expect(doc.selection.rows == [2])
    }

    @Test func aMissingQueryReportsNotFound() async throws {
        let doc = await loaded("a\nb\n")
        doc.finder.query = "zzz"
        doc.findNext()
        try await waitForSearch(doc)
        #expect(doc.finder.status == .notFound)
        doc.finder.query = "zz"
        #expect(doc.finder.status == nil)
    }

    @Test func findSkipsRowsTheFilterHides() async throws {
        let doc = await loaded("apple,1\napple,2\napple,3\n")
        let column = try #require(doc.table?.columnIDs[1])
        doc.rowFilter.criteria = [FilterCriterion(columnID: column, op: .notEquals, value: "2")]
        doc.applyAllFilters()
        doc.finder.query = "apple"
        doc.findNext()
        try await waitForSearch(doc)
        doc.findNext()
        try await waitForSearch(doc)
        #expect(doc.selection.rows == [2])
    }

    @Test func goToRowSelectsTheNumberedRow() async throws {
        let doc = await loaded("a\nb\nc\n")
        doc.finder.rowText = " 3 "
        doc.goToRow()
        #expect(doc.selection.rows == [2])
        #expect(doc.revealRequest?.position.row == 2)
        #expect(doc.finder.status == nil)
    }

    @Test func goToRowReportsRowsOutOfRangeOrHidden() async throws {
        let doc = await loaded("a\nb\nc\n")
        doc.finder.rowText = "4"
        doc.goToRow()
        #expect(doc.finder.status == .rowOutOfRange(max: 3))
        doc.finder.rowText = "0"
        doc.goToRow()
        #expect(doc.finder.status == .rowOutOfRange(max: 3))

        let column = try #require(doc.table?.columnIDs[0])
        doc.rowFilter.criteria = [FilterCriterion(columnID: column, op: .equals, value: "a")]
        doc.applyAllFilters()
        doc.finder.rowText = "2"
        doc.goToRow()
        #expect(doc.finder.status == .rowHidden(2))
        #expect(doc.selection.rows.isEmpty)
    }

    @Test func goToRowWhileIndexingReportsRowsNotIndexedYet() async throws {
        let dir = LargeTestDirectory()
        let doc = try await openedLargeDocument(dir.csv(rows: 300))
        let rows = try #require(doc.largeSource?.rowCount)
        doc.setLargeStatus(.indexing(0.5))
        doc.finder.rowText = "\(rows + 1)"
        doc.goToRow()
        #expect(doc.finder.status == .rowNotIndexed(rows + 1))
        doc.finder.rowText = "\(rows)"
        doc.goToRow()
        #expect(doc.selection.rows == [rows - 1])
    }

    @Test func findSearchesALargeFileIncludingEdits() async throws {
        let dir = LargeTestDirectory()
        let doc = try await openedLargeDocument(dir.csv(rows: 300))
        if doc.configuration.firstRowAsHeader { doc.setHeaderEnabled(false) }
        doc.setCell("needle", row: 250, column: 2)
        doc.finder.query = "NEEDLE"
        doc.findNext()
        try await waitForSearch(doc)
        #expect(doc.revealRequest?.position == CellPosition(row: 250, column: 2))
    }

    @Test func closingTheBarCancelsTheSearch() async throws {
        let doc = await loaded("a\napple\n")
        doc.finder.query = "apple"
        doc.findNext()
        doc.finder.isBarVisible = false
        try await Task.sleep(for: .milliseconds(100))
        #expect(doc.selection.rows.isEmpty)
        #expect(doc.finder.status == nil)
    }

    @Test func statusTexts() {
        #expect(FindStatusText.text(for: .searching(0.5)).contains("50"))
        #expect(FindStatusText.text(for: .rowOutOfRange(max: 1_000)).contains("1"))
        #expect(!FindStatusText.text(for: .notFound).isEmpty)
    }
}
