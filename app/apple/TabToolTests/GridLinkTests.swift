import AppKit
import Foundation
import TabToolKit
import Testing
@testable import TabTool

@Suite @MainActor struct GridLinkTests {
    private let csv = "https://example.com/a,plain\nsee https://example.com,http://example.org\n"

    private func loaded() async -> CSVDocument {
        let doc = CSVDocument(data: Data(csv.utf8), configuration: .init(), undoManager: UndoManager())
        await doc.load()
        return doc
    }

    /// The grid in a window, so clicks hit real rows and cell views.
    private func windowed(_ tableView: CSVTableView) -> NSWindow {
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 300),
                              styleMask: [.titled], backing: .buffered, defer: false)
        let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 400, height: 300))
        scroll.documentView = tableView
        window.contentView = scroll
        tableView.layoutSubtreeIfNeeded()
        return window
    }

    private func click(_ tableView: CSVTableView, in window: NSWindow, row: Int, column: Int,
                       modifiers: NSEvent.ModifierFlags, clicks: Int = 1) {
        let center = NSPoint(x: tableView.rect(ofColumn: column).midX, y: tableView.rect(ofRow: row).midY)
        func event(_ type: NSEvent.EventType) -> NSEvent {
            NSEvent.mouseEvent(
                with: type, location: tableView.convert(center, to: nil),
                modifierFlags: modifiers, timestamp: 0, windowNumber: window.windowNumber, context: nil,
                eventNumber: 0, clickCount: clicks, pressure: 1)!
        }
        // NSTableView tracks the mouse until it goes up; the queued mouse-up
        // ends that loop at once.
        NSApp.postEvent(event(.leftMouseUp), atStart: false)
        tableView.mouseDown(with: event(.leftMouseDown))
        // A Command-click that opened a link never read the queued mouse-up.
        while let pending = NSApp.nextEvent(matching: .leftMouseUp, until: nil, inMode: .default, dequeue: true) {
            _ = pending
        }
    }

    @Test func coordinatorFindsLinksOnlyInLinkCells() async {
        let doc = await loaded()
        let (coordinator, _, _) = GridTestSupport.makeGrid(doc)
        #expect(coordinator.link(row: 0, column: 0)?.absoluteString == "https://example.com/a")
        #expect(coordinator.link(row: 1, column: 1)?.absoluteString == "http://example.org")
        #expect(coordinator.link(row: 0, column: 1) == nil)
        #expect(coordinator.link(row: 1, column: 0) == nil)
        #expect(coordinator.link(row: -1, column: 0) == nil)
        #expect(coordinator.link(row: 0, column: 5) == nil)
    }

    @Test func commandClickOnALinkOpensItAndKeepsTheSelection() async {
        let doc = await loaded()
        let (coordinator, tableView, _) = GridTestSupport.makeGrid(doc)
        var opened: [URL] = []
        coordinator.openLink = { opened.append($0) }
        let window = windowed(tableView)
        doc.selection = GridSelection(rows: [1])
        GridTestSupport.update(coordinator, from: doc)

        click(tableView, in: window, row: 0, column: 0, modifiers: .command)
        #expect(opened.map(\.absoluteString) == ["https://example.com/a"])
        #expect(doc.selection.rows == [1])
    }

    @Test func plainClickOnALinkDoesNotOpen() async {
        let doc = await loaded()
        let (coordinator, tableView, _) = GridTestSupport.makeGrid(doc)
        var opened: [URL] = []
        coordinator.openLink = { opened.append($0) }
        let window = windowed(tableView)

        click(tableView, in: window, row: 0, column: 0, modifiers: [])
        #expect(opened.isEmpty)
    }

    @Test func commandClickOnPlainTextDoesNotOpen() async {
        let doc = await loaded()
        let (coordinator, tableView, _) = GridTestSupport.makeGrid(doc)
        var opened: [URL] = []
        coordinator.openLink = { opened.append($0) }
        let window = windowed(tableView)

        click(tableView, in: window, row: 1, column: 0, modifiers: .command)
        #expect(opened.isEmpty)
    }

    @Test func rowMenuOffersOpenLinkOnlyForALinkCell() async {
        let doc = await loaded()
        let (coordinator, tableView, _) = GridTestSupport.makeGrid(doc)
        var opened: [URL] = []
        coordinator.openLink = { opened.append($0) }

        let menu = tableView.contextMenu(forRow: 0, column: 0)!
        #expect(menu.items.map(\.title) == ["Open Link", "", "Add Row Above", "Add Row Below"])
        let item = menu.items[0]
        _ = (item.target as AnyObject).perform(item.action, with: item)
        #expect(opened.map(\.absoluteString) == ["https://example.com/a"])

        #expect(tableView.contextMenu(forRow: 0, column: 1)!.items.map(\.title)
            == ["Add Row Above", "Add Row Below"])
    }

    @Test func returnEditsALinkCellAndTheEditDropsTheLinkColor() async throws {
        let doc = await loaded()
        let (coordinator, tableView, _) = GridTestSupport.makeGrid(doc)
        var opened: [URL] = []
        coordinator.openLink = { opened.append($0) }
        let window = windowed(tableView)

        let cell = try #require(tableView.view(atColumn: 0, row: 0, makeIfNecessary: true) as? CSVGridCellView)
        #expect(cell.isLink)
        #expect(cell.textField?.textColor == .linkColor)

        tableView.selectRowIndexes(IndexSet(integer: 0), byExtendingSelection: false)
        let returnKey = try #require(NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0,
            windowNumber: window.windowNumber, context: nil, characters: "\r",
            charactersIgnoringModifiers: "\r", isARepeat: false, keyCode: 36
        ))
        tableView.keyDown(with: returnKey)
        #expect(opened.isEmpty)

        let editor = try #require(window.firstResponder as? NSTextView)
        #expect(editor.isFieldEditor)
        #expect(editor.string == "https://example.com/a")
        editor.string = "not a link"
        coordinator.endEditing()
        #expect(doc.table?.columns[0].cells[0] == "not a link")

        GridTestSupport.update(coordinator, from: doc)
        let updated = try #require(tableView.view(atColumn: 0, row: 0, makeIfNecessary: true) as? CSVGridCellView)
        #expect(!updated.isLink)
        #expect(updated.textField?.textColor == .controlTextColor)
    }
}
