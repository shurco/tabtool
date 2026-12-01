import Foundation
import Testing
@testable import TabToolKit

private let table = CSVTable(rows: [["apple", "x"], ["b", "Apple pie"], ["c", "d"], ["APPLE", "e"]],
                             headers: nil)

private func find(_ query: String = "apple", rows: [Int]? = nil, after start: CellPosition?,
                  forward: Bool = true) -> CellFinder.Outcome {
    CellFinder.find(query, in: table, rows: rows, after: start, forward: forward)
}

private func at(_ row: Int, _ column: Int) -> CellFinder.Outcome { .found(CellPosition(row: row, column: column)) }

@Test func findsFromTheTopWithoutAStart() {
    #expect(find(after: nil) == at(0, 0))
    #expect(find(after: nil, forward: false) == at(3, 0))
}

@Test func findsTheNextCellInReadingOrderAndWraps() {
    #expect(find(after: CellPosition(row: 0, column: 0)) == at(1, 1))
    #expect(find(after: CellPosition(row: 1, column: 1)) == at(3, 0))
    #expect(find(after: CellPosition(row: 3, column: 0)) == at(0, 0))
}

@Test func findsBackwards() {
    #expect(find(after: CellPosition(row: 3, column: 0), forward: false) == at(1, 1))
    #expect(find(after: CellPosition(row: 0, column: 0), forward: false) == at(3, 0))
}

@Test func aSingleMatchFindsItselfAgain() {
    #expect(find("pie", after: CellPosition(row: 1, column: 1)) == at(1, 1))
    #expect(find("pie", after: CellPosition(row: 1, column: 1), forward: false) == at(1, 1))
}

@Test func searchesOnlyShownRows() {
    #expect(find(rows: [0, 2, 3], after: CellPosition(row: 0, column: 0)) == at(3, 0))
    #expect(find(rows: [2], after: nil) == .notFound)
}

@Test func aHiddenStartRowStartsAtTheNextShownRow() {
    #expect(find(rows: [0, 3], after: CellPosition(row: 1, column: 1)) == at(3, 0))
    #expect(find(rows: [0, 3], after: CellPosition(row: 2, column: 0), forward: false) == at(0, 0))
}

@Test func emptyQueryOrMissingTextFindsNothing() {
    #expect(find("", after: nil) == .notFound)
    #expect(find("zzz", after: nil) == .notFound)
}

@Test func findStopsWhenAsked() {
    #expect(CellFinder.find("zzz", in: table, after: nil, shouldStop: { _ in true }) == .stopped)
}

@Test func findsAcrossChunksInALargeFile() throws {
    let dir = TempDirectory()
    let rows = ParallelScan.chunkRows * 3
    let text = (0..<rows).map { "r\($0),\($0 == rows - 5 ? "needle" : "hay")" }.joined(separator: "\n")
    let file = try MappedFile(url: dir.file("t.csv", Array(text.utf8)))
    let indexer = LargeFileIndexer(file: file, configuration: CSVConfiguration(), stepBytes: 1 << 20,
                                   progressInterval: 0)
    indexer.start { _ in }
    indexer.wait()
    let source = LargeCSVSource(file: file, configuration: CSVConfiguration(), indexer: indexer)
    #expect(CellFinder.find("NEEDLE", in: source, after: nil) == .found(CellPosition(row: rows - 5, column: 1)))
    try source.setCell("needle", row: 2, column: 0)
    #expect(CellFinder.find("needle", in: source, after: nil) == .found(CellPosition(row: 2, column: 0)))
    #expect(CellFinder.find("needle", in: source, after: nil, forward: false)
        == .found(CellPosition(row: rows - 5, column: 1)))
}

@Test func needleMatchesCaseInsensitively() {
    #expect(CaseInsensitiveNeedle("aPP").isFound(in: "An Apple"))
    #expect(CaseInsensitiveNeedle("le").isFound(in: "apple"))
    #expect(!CaseInsensitiveNeedle("lex").isFound(in: "apple"))
    #expect(!CaseInsensitiveNeedle("apple").isFound(in: "app"))
    #expect(CaseInsensitiveNeedle("é").isFound(in: "CAFÉ"))
    #expect(CaseInsensitiveNeedle("Ж").isFound(in: "ёжик"))
    #expect(CaseInsensitiveNeedle("e").isFound(in: "café e"))
    #expect(!CaseInsensitiveNeedle("[").isFound(in: "{"))
}
