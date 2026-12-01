import Foundation
import Testing
import TabToolKit
@testable import TabTool

@Suite @MainActor struct CSVDocumentLargeFilteringTests {
    /// A ready large document over `rows` rows like `r5,v5,"q 5"`, without a header row.
    private func open(rows: Int = 300, in dir: LargeTestDirectory) async throws -> CSVDocument {
        let document = try await openedLargeDocument(dir.csv(rows: rows))
        if document.configuration.firstRowAsHeader { document.setHeaderEnabled(false) }
        try await waitForFilter(of: document)
        return document
    }

    /// Sets the draft to "column contains `value`" and applies it.
    private func apply(_ document: CSVDocument, contains value: String, column: Int = 1) throws {
        let columnID = try #require(document.largeSource?.columnIDs[column])
        document.rowFilter.criteria = [FilterCriterion(columnID: columnID, op: .contains, value: value)]
        document.applyAllFilters()
    }

    private func waitForFilter(of document: CSVDocument) async throws {
        var attempts = 0
        while document.rowFilter.progress != nil, attempts < 400 {
            try await Task.sleep(for: .milliseconds(10))
            attempts += 1
        }
        #expect(document.rowFilter.progress == nil)
    }

    @Test func filtersOnceIndexed() async throws {
        let dir = LargeTestDirectory()
        let document = try await open(in: dir)
        #expect(document.canFilter)

        try apply(document, contains: "v3")
        #expect(document.rowFilter.progress != nil)
        try await waitForFilter(of: document)

        #expect(document.rowFilter.visibleRows == Array(stride(from: 3, to: 300, by: 7)))
        #expect(document.rowFilter.isFiltering)
    }

    @Test func cannotFilterWhileIndexingOrSaving() async throws {
        let dir = LargeTestDirectory()
        let document = try await open(in: dir)
        document.setLargeStatus(.indexing(0.5))
        #expect(!document.canFilter)
        document.setLargeStatus(.saving(0.5))
        #expect(!document.canFilter)
    }

    @Test func matchesEditedCellsByTheirText() async throws {
        let dir = LargeTestDirectory()
        let document = try await open(in: dir)
        document.setCell("v3", row: 0, column: 1)
        document.setCell("v0", row: 3, column: 1)

        try apply(document, contains: "v3")
        try await waitForFilter(of: document)

        let rows = try #require(document.rowFilter.visibleRows)
        #expect(rows.first == 0)
        #expect(!rows.contains(3))
        #expect(rows.contains(10))
    }

    @Test func clearCancelsTheScan() async throws {
        let dir = LargeTestDirectory()
        let document = try await open(rows: 20_000, in: dir)

        try apply(document, contains: "v3")
        document.clearFilter()
        #expect(document.rowFilter.progress == nil)
        try await Task.sleep(for: .milliseconds(200))

        #expect(document.rowFilter.visibleRows == nil)
        #expect(!document.rowFilter.isFiltering)
    }

    @Test func aNewApplyReplacesTheRunningScan() async throws {
        let dir = LargeTestDirectory()
        let document = try await open(rows: 20_000, in: dir)

        try apply(document, contains: "v3")
        try apply(document, contains: "v5")
        try await waitForFilter(of: document)
        try await Task.sleep(for: .milliseconds(100))

        #expect(document.rowFilter.visibleRows == Array(stride(from: 5, to: 20_000, by: 7)))
    }

    @Test func togglingTheHeaderRunsTheFilterAgain() async throws {
        let dir = LargeTestDirectory()
        let document = try await open(in: dir)
        try apply(document, contains: "v3")
        try await waitForFilter(of: document)

        document.setHeaderEnabled(true)
        try await waitForFilter(of: document)

        #expect(document.rowFilter.visibleRows == Array(stride(from: 2, to: 299, by: 7)))
    }

    @Test func togglingTheHeaderDuringAScanKeepsTheNewFilter() async throws {
        let dir = LargeTestDirectory()
        let document = try await open(rows: 20_000, in: dir)

        try apply(document, contains: "v3")
        document.setHeaderEnabled(true)
        #expect(document.rowFilter.progress != nil)
        try await waitForFilter(of: document)

        #expect(document.rowFilter.visibleRows == Array(stride(from: 2, to: 19_999, by: 7)))
    }

    @Test func statusTextShowsFilterProgress() {
        #expect(LargeStatusText.filtering(fraction: 0.42).contains("42"))
    }
}
