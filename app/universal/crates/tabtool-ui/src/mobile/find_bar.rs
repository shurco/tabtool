//! The touch find bar under the editor's toolbar.
//!
//! Two lines fit a phone: the search field with Previous and Next, then the
//! Row field with Go, Done and the status. The fields draw no text editor of
//! their own; a tap reports the field so the editor session opens the
//! platform editor over it, like a cell.

use egui::{Rect, RichText, Ui, Vec2};
use tabtool_core::Locale;
use tabtool_document::{Document, FindField};
use tabtool_i18n::tr;

use super::sheets::{SheetStyle, touch_button, touch_field};
use crate::find::{FindAction, status_text};
use crate::theme::current;
use crate::widgets::ButtonKind;

/// What the bar reported this frame.
pub(crate) struct FindBarResponse {
    /// The search and row field rectangles, in screen points.
    pub rects: [Rect; 2],
    /// A tapped field.
    pub open: Option<FindField>,
    /// A tapped button.
    pub action: Option<FindAction>,
}

/// Draws the bar for `document`.
pub(crate) fn find_bar(
    ui: &mut Ui,
    style: SheetStyle,
    document: &Document,
    locale: &Locale,
) -> FindBarResponse {
    let language = style.language;
    let theme = current(ui.ctx());
    let find = document.find();
    let height = style.metrics.control_height;
    let button = height.max(style.metrics.min_touch_target);
    let mut response = FindBarResponse {
        rects: [Rect::NOTHING; 2],
        open: None,
        action: None,
    };
    let mut field = |ui: &mut Ui, field: FindField, value: &str, width: f32| {
        let name = match field {
            FindField::Find => "Find",
            FindField::Row => "Row",
        };
        let tapped = ui
            .allocate_ui(Vec2::new(width, height), |ui| {
                touch_field(
                    ui,
                    style,
                    tr(language, name),
                    value,
                    tr(language, name),
                    true,
                )
            })
            .inner;
        if tapped.clicked() {
            response.open = Some(field);
        }
        tapped.rect
    };

    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
    let mut action = None;
    let query_rect = ui
        .horizontal(|ui| {
            let width = (ui.available_width() - 2.0 * (button + 6.0)).max(80.0);
            let rect = field(ui, FindField::Find, find.query(), width);
            // Enabled even with an empty query: the open field may hold text
            // that the commit before the search delivers.
            for (glyph, label, chosen) in [
                ("\u{2039}", "Previous", FindAction::Previous),
                ("\u{203A}", "Next", FindAction::Next),
            ] {
                if touch_button(style, glyph, ButtonKind::Bordered)
                    .accessible_name(tr(language, label))
                    .show(ui)
                    .clicked()
                {
                    action = Some(chosen);
                }
            }
            rect
        })
        .inner;
    let row_rect = ui
        .horizontal(|ui| {
            let rect = field(ui, FindField::Row, &find.row_text, 90.0);
            if touch_button(style, tr(language, "Go"), ButtonKind::Bordered)
                .show(ui)
                .clicked()
            {
                action = Some(FindAction::GoToRow);
            }
            if touch_button(style, tr(language, "Done"), ButtonKind::Plain)
                .show(ui)
                .clicked()
            {
                action = Some(FindAction::Close);
            }
            if let Some(status) = find.status() {
                ui.add(
                    egui::Label::new(
                        RichText::new(status_text(language, locale, status))
                            .size(style.metrics.caption)
                            .color(theme.colors.secondary_label),
                    )
                    .truncate(),
                );
            }
            rect
        })
        .inner;
    response.rects = [query_rect, row_rect];
    response.action = action;
    response
}
