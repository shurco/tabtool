import SwiftUI
import TabToolKit

/// The find bar above the grid: a query with Previous and Next, a row number
/// with Go, and a status line for searches and Go to Row.
///
/// Return in the query finds the next match, Shift-Return the previous one;
/// Return in the row field goes to the row.
struct FindBar: View {
    @ObservedObject var document: CSVDocument
    @ObservedObject private var model: FindModel
    @FocusState private var focused: FindModel.Field?
    #if os(iOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    #endif

    init(document: CSVDocument) {
        self.document = document
        _model = ObservedObject(wrappedValue: document.finder)
    }

    var body: some View {
        layout {
            HStack(spacing: 6) {
                TextField("Find", text: $model.query)
                    .textFieldStyle(.roundedBorder)
                    .focused($focused, equals: .find)
                    .onSubmit { document.findNext() }
                    .frame(minWidth: 120, maxWidth: 280)
                    .accessibilityIdentifier("find-query")
                Button { document.findPrevious() } label: {
                    Image(systemName: "chevron.up")
                }
                .keyboardShortcut(.return, modifiers: .shift)
                .accessibilityLabel("Previous")
                .accessibilityIdentifier("find-previous")
                Button { document.findNext() } label: {
                    Image(systemName: "chevron.down")
                }
                .accessibilityLabel("Next")
                .accessibilityIdentifier("find-next")
            }
            .disabled(!document.canFind)
            HStack(spacing: 6) {
                TextField("Row", text: $model.rowText)
                    .textFieldStyle(.roundedBorder)
                    .focused($focused, equals: .row)
                    .onSubmit { document.goToRow() }
                    .frame(width: 100)
                    #if os(iOS)
                    .keyboardType(.numbersAndPunctuation)
                    #endif
                    .accessibilityIdentifier("find-row")
                Button("Go") { document.goToRow() }
                    .disabled(!document.canFind)
                    .accessibilityIdentifier("find-go")
                if let status = model.status {
                    Text(FindStatusText.text(for: status))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.tail)
                        .accessibilityIdentifier("find-status")
                }
                Spacer(minLength: 0)
                Button("Done") { model.isBarVisible = false }
                    .accessibilityIdentifier("find-done")
            }
        }
        .controlSize(.small)
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .background(.bar)
        #if os(macOS)
        .onExitCommand { model.isBarVisible = false }
        #endif
        .onChange(of: model.focusRequest, initial: true) { _, field in
            guard let field else { return }
            focused = field
            model.focusRequest = nil
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("find-bar")
    }

    /// One line, or two on a narrow iPhone screen.
    private var layout: AnyLayout {
        #if os(iOS)
        if sizeClass == .compact { return AnyLayout(VStackLayout(alignment: .leading, spacing: 6)) }
        #endif
        return AnyLayout(HStackLayout(spacing: 12))
    }
}

/// Status wording of the find bar.
enum FindStatusText {
    static func text(for status: FindStatus) -> String {
        switch status {
        case .searching(let fraction):
            return String(localized: "Searching… \(LargeStatusText.percent(fraction))%")
        case .notFound:
            return String(localized: "Not found")
        case .rowNotIndexed(let row):
            return String(localized: "Row \(row.formatted()) is not indexed yet.")
        case .rowOutOfRange(let max):
            return String(localized: "Enter a row from 1 to \(max.formatted()).")
        case .rowHidden(let row):
            return String(localized: "Row \(row.formatted()) is hidden by the filter.")
        }
    }
}
