//! The find bar: Find, Find Next and Previous, and Go to Row, inline between
//! the toolbar and the grid.
//!
//! The bar edits the document's query and row text in place; the caller runs
//! the chosen [`FindAction`] so it can commit an open cell editor first. A
//! match or a row the bar went to is selected and scrolled into view through
//! the document's reveal request.

use egui::{Key, Modifiers, Response, RichText, Ui};
use tabtool_core::Locale;
use tabtool_document::{Document, FindField, FindStatus};
use tabtool_i18n::{Language, tr};

use crate::document::{grouped_count, percent};
use crate::theme::current;
use crate::widgets::{ButtonKind, PushButton, text_field_sized};

/// Below this width the bar puts Go to Row on a second line.
const TWO_LINE_WIDTH: f32 = 620.0;

/// One find-bar action chosen in this frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FindAction {
    /// Find the next match.
    Next,
    /// Find the previous match.
    Previous,
    /// Go to the row typed in the Row field.
    GoToRow,
    /// Hide the bar and stop a running search.
    Close,
}

impl FindAction {
    /// Runs the action on `document`.
    pub fn apply(self, document: &mut Document) {
        match self {
            Self::Next => document.find_next(),
            Self::Previous => document.find_previous(),
            Self::GoToRow => {
                let text = document.find().row_text.clone();
                document.go_to_row(&text);
            }
            Self::Close => document.close_find(),
        }
    }
}

/// The localized status line of the find bar. Row numbers are grouped like the status line's row counts.
pub fn status_text(language: Language, locale: &Locale, status: FindStatus) -> String {
    let fill =
        |key: &str, number: usize| tr(language, key).replace("%@", &grouped_count(number, locale));
    match status {
        FindStatus::Searching(fraction) => tr(language, "Searching… %lld%%")
            .replace("%lld", &percent(fraction).to_string())
            .replace("%%", "%"),
        FindStatus::NotFound => tr(language, "Not found").to_owned(),
        FindStatus::RowNotIndexed(row) => fill("Row %@ is not indexed yet.", row),
        FindStatus::RowOutOfRange(max) => fill("Enter a row from 1 to %@.", max),
        FindStatus::RowHidden(row) => fill("Row %@ is hidden by the filter.", row),
    }
}

/// Draws the find bar for `document`; returns the action the user chose.
///
/// Return in the find field finds the next match and Shift+Return the
/// previous one; Return in the Row field goes to the row. Escape closes the
/// bar. `keys_enabled` is false while a modal owns the keyboard. A narrow
/// bar puts the Row field and Done on a second line.
pub fn show(
    ui: &mut Ui,
    document: &mut Document,
    language: Language,
    locale: &Locale,
    keys_enabled: bool,
) -> Option<FindAction> {
    let focus = document.find_mut().focus.take();
    let mut query = document.find().query().to_owned();
    let mut row_text = document.find().row_text.clone();
    let status = document
        .find()
        .status()
        .map(|status| status_text(language, locale, status));
    ui.spacing_mut().item_spacing.x = 6.0;

    let (find, row) = if ui.available_width() < TWO_LINE_WIDTH {
        let find = ui
            .horizontal(|ui| {
                find_group(
                    ui,
                    &mut query,
                    status.as_deref(),
                    focus,
                    language,
                    keys_enabled,
                )
            })
            .inner;
        let row = ui
            .horizontal(|ui| row_group(ui, &mut row_text, focus, language, keys_enabled))
            .inner;
        (find, row)
    } else {
        ui.horizontal(|ui| {
            let find = find_group(
                ui,
                &mut query,
                status.as_deref(),
                focus,
                language,
                keys_enabled,
            );
            ui.separator();
            (
                find,
                row_group(ui, &mut row_text, focus, language, keys_enabled),
            )
        })
        .inner
    };
    let mut action = find.or(row);
    if keys_enabled
        && action.is_none()
        && !ui.ctx().text_edit_focused()
        && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
    {
        action = Some(FindAction::Close);
    }
    document.set_find_query(&query);
    document.find_mut().row_text = row_text;
    action
}

/// The find field, Previous and Next, and the status.
fn find_group(
    ui: &mut Ui,
    query: &mut String,
    status: Option<&str>,
    focus: Option<FindField>,
    language: Language,
    keys_enabled: bool,
) -> Option<FindAction> {
    let theme = current(ui.ctx());
    let mut action = None;
    let field = text_field_sized(ui, tr(language, "Find"), query, tr(language, "Find"), 200.0);
    if focus == Some(FindField::Find) {
        field.request_focus();
    }
    match field_key(ui, &field, keys_enabled) {
        Some(FieldKey::Escape) => action = Some(FindAction::Close),
        Some(key) => {
            action = Some(if key == FieldKey::ShiftReturn {
                FindAction::Previous
            } else {
                FindAction::Next
            });
            // Keep typing: Return again finds the next match.
            field.request_focus();
        }
        None => {}
    }
    let has_query = !query.is_empty();
    for (glyph, label, chosen) in [
        ("\u{2039}", "Previous", FindAction::Previous),
        ("\u{203A}", "Next", FindAction::Next),
    ] {
        if PushButton::new(glyph, ButtonKind::Bordered)
            .accessible_name(tr(language, label))
            .enabled(has_query)
            .show(ui)
            .on_hover_text(tr(language, label))
            .clicked()
        {
            action = Some(chosen);
        }
    }
    if let Some(status) = status {
        ui.label(
            RichText::new(status)
                .size(theme.typography.caption)
                .color(theme.colors.secondary_label),
        );
    }
    action
}

/// The Row field, Go and Done.
fn row_group(
    ui: &mut Ui,
    row_text: &mut String,
    focus: Option<FindField>,
    language: Language,
    keys_enabled: bool,
) -> Option<FindAction> {
    let mut action = None;
    let field = text_field_sized(ui, tr(language, "Row"), row_text, tr(language, "Row"), 80.0);
    if focus == Some(FindField::Row) {
        field.request_focus();
    }
    match field_key(ui, &field, keys_enabled) {
        Some(FieldKey::Escape) => action = Some(FindAction::Close),
        Some(_) => action = Some(FindAction::GoToRow),
        None => {}
    }
    if PushButton::new(tr(language, "Go"), ButtonKind::Bordered)
        .show(ui)
        .clicked()
    {
        action = Some(FindAction::GoToRow);
    }
    if PushButton::new(tr(language, "Done"), ButtonKind::Plain)
        .show(ui)
        .clicked()
    {
        action = Some(FindAction::Close);
    }
    action
}

/// The key that ended editing in a bar field.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FieldKey {
    Return,
    ShiftReturn,
    Escape,
}

/// Return, Shift+Return or Escape pressed in `field` this frame.
fn field_key(ui: &Ui, field: &Response, keys_enabled: bool) -> Option<FieldKey> {
    if !keys_enabled || !field.lost_focus() {
        return None;
    }
    ui.input(|input| {
        if input.key_pressed(Key::Escape) {
            Some(FieldKey::Escape)
        } else if input.key_pressed(Key::Enter) {
            Some(if input.modifiers.shift {
                FieldKey::ShiftReturn
            } else {
                FieldKey::Return
            })
        } else {
            None
        }
    })
}
