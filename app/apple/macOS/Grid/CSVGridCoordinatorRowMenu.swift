import AppKit

/// The data rows' context menu.
extension CSVGridCoordinator {
    /// Builds the menu for a right click on a row. A `link` in the clicked cell
    /// adds Open Link at the top.
    func rowMenu(link: URL? = nil) -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false
        if let link {
            let item = menuItem(String(localized: "Open Link"), #selector(openLinkItem(_:)), enabled: true)
            item.representedObject = link
            menu.addItem(item)
            menu.addItem(.separator())
        }
        menu.addItem(menuItem(String(localized: "Add Row Above"),
                              #selector(addRowAbove(_:)), enabled: allowsRowStructuralEdits))
        menu.addItem(menuItem(String(localized: "Add Row Below"),
                              #selector(addRowBelow(_:)), enabled: allowsRowStructuralEdits))
        return menu
    }

    /// The link in the cell at a display row and column, or `nil` when the
    /// position is outside the grid or the cell holds other text.
    func link(row: Int, column: Int) -> URL? {
        guard row >= 0, row < presenter.numberOfRows,
              column >= 0, column < presenter.numberOfColumns else { return nil }
        return presenter.link(row: row, column: column)
    }

    @objc private func openLinkItem(_ sender: NSMenuItem) {
        guard let url = sender.representedObject as? URL else { return }
        openLink(url)
    }

    @objc private func addRowAbove(_ sender: NSMenuItem) {
        document.addRowAboveSelection()
    }

    @objc private func addRowBelow(_ sender: NSMenuItem) {
        document.addRowBelowSelection()
    }
}
