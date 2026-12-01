import UIKit
import TabToolKit

extension GridController {
    var focusedColumn: Int? {
        document?.selection.columns.first ?? focus?.column
    }

    func addRowAbove() { document?.addRowAboveSelection() }
    func addRowBelow() { document?.addRowBelowSelection() }
    func addColumnLeft() { insertColumn(offset: 0) }
    func addColumnRight() { insertColumn(offset: 1) }

    func deleteGridSelection() {
        guard allowsStructuralEdits else { return }
        document?.deleteSelection()
    }

    @discardableResult
    func copySelection() -> Bool {
        guard let text = document?.copySelection() else { return false }
        UIPasteboard.general.string = text
        return true
    }

    @discardableResult
    func paste() -> Bool {
        guard allowsStructuralEdits, document?.canEditRowStructure == true,
              let text = UIPasteboard.general.string, !text.isEmpty else { return false }
        document?.pasteTSV(text)
        return true
    }

    func selectAll() {
        guard let presenter, presenter.numberOfRows > 0 else { return }
        let rows = presenter.modelRows(forDisplayRows: IndexSet(integersIn: 0..<presenter.numberOfRows))
        document?.selection = GridSelection(rows: rows)
        collectionView?.reloadData()
    }

    func sortFocusedColumn(_ direction: CSVSortDirection) {
        guard allowsStructuralEdits, let column = focusedColumn else { return }
        document?.sortRows(column: column, direction: direction)
    }

    func removeSort() {
        document?.removeSort()
    }

    func renameFocusedColumn(to name: String) {
        guard allowsStructuralEdits, let column = focusedColumn else { return }
        document?.renameColumn(at: column, to: name)
    }

    func moveRow(fromDisplayRow: Int, beforeDisplayRow: Int) {
        guard allowsStructuralEdits, document?.canEditRowStructure == true,
              let model = presenter?.modelRow(forDisplayRow: fromDisplayRow) else { return }
        let destination = presenter?.modelRow(forDisplayRow: beforeDisplayRow)
            ?? document?.table?.rowCount
            ?? beforeDisplayRow
        document?.moveRows(at: IndexSet(integer: model), to: destination)
    }

    func moveColumn(from column: Int, before destination: Int) {
        guard allowsStructuralEdits else { return }
        document?.moveColumns(at: IndexSet(integer: column), to: destination)
    }

    func beginRenamingFocusedColumn() {
        guard allowsStructuralEdits, let column = focusedColumn,
              document?.canRenameColumn(at: column) == true else { return }
        let alert = UIAlertController(title: String(localized: "Rename Column"), message: nil, preferredStyle: .alert)
        alert.addTextField { [weak self] field in
            field.text = self?.presenter?.header(at: column)
        }
        alert.addAction(UIAlertAction(title: String(localized: "Cancel"), style: .cancel))
        alert.addAction(UIAlertAction(title: String(localized: "Rename"), style: .default) { [weak self] _ in
            self?.renameFocusedColumn(to: alert.textFields?.first?.text ?? "")
        })
        KeyWindow.present(alert)
    }

    /// The menu for a long press on a cell. A `link` in the pressed cell adds
    /// Open Link in its own section at the top.
    func cellMenu(link: URL? = nil) -> UIMenu {
        var items: [UIMenuElement] = [
            action("Add Row Above", enabled: allowsStructuralEdits && document?.canInsertRows == true) { $0.addRowAbove() },
            action("Add Row Below", enabled: allowsStructuralEdits && document?.canInsertRows == true) { $0.addRowBelow() },
            action("Add Column Left", enabled: allowsStructuralEdits) { $0.addColumnLeft() },
            action("Add Column Right", enabled: allowsStructuralEdits) { $0.addColumnRight() },
            action("Delete", enabled: allowsStructuralEdits) { $0.deleteGridSelection() },
            action("Copy", enabled: hasCopyableSelection) { $0.copySelection() },
            action("Paste", enabled: allowsStructuralEdits && UIPasteboard.general.hasStrings) { $0.paste() },
            action("Select All", enabled: (presenter?.numberOfRows ?? 0) > 0) { $0.selectAll() }
        ]
        if let link {
            items.insert(UIMenu(options: .displayInline, children: [
                action("Open Link", enabled: true) { _ in UIApplication.shared.open(link) }
            ]), at: 0)
        }
        return UIMenu(children: items)
    }

    func headerMenu() -> UIMenu {
        UIMenu(children: [
            action("Sort Ascending", enabled: allowsStructuralEdits) { $0.sortFocusedColumn(.ascending) },
            action("Sort Descending", enabled: allowsStructuralEdits) { $0.sortFocusedColumn(.descending) },
            action("Remove Sort", enabled: document?.canRemoveSort == true) { $0.removeSort() },
            action("Rename Column", enabled: allowsStructuralEdits && focusedColumn != nil) { $0.beginRenamingFocusedColumn() }
        ])
    }

    private var hasCopyableSelection: Bool {
        guard let document else { return false }
        return !document.selection.rows.isEmpty || !document.selection.columns.isEmpty
    }

    private func insertColumn(offset: Int) {
        guard allowsStructuralEdits, let column = focusedColumn else { return }
        document?.selection = GridSelection(columns: IndexSet(integer: column))
        if offset == 0 {
            document?.addColumnLeftOfSelection()
        } else {
            document?.addColumnRightOfSelection()
        }
    }

    private func action(_ title: String, enabled: Bool,
                        run: @escaping (GridController) -> Void) -> UIAction {
        UIAction(title: String(localized: String.LocalizationValue(title)),
                 attributes: enabled ? [] : .disabled) { [weak self] _ in
            guard let self else { return }
            run(self)
        }
    }
}
