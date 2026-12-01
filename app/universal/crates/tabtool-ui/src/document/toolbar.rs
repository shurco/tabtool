//! The document toolbar above the grid.

use egui::emath::GuiRounding as _;
use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, vec2};
use tabtool_document::Document;
use tabtool_i18n::{Language, tr};

use crate::grid::{GridAction, GridState};
use crate::widgets::toolbar;
use crate::widgets::toolbar_separator;

use super::{can_export, enabled_filter_count};

/// What the toolbar asked for.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ToolbarResponse {
    /// Structural commands to apply through the display-to-model dispatcher.
    pub actions: Vec<GridAction>,
    /// Export was pressed; the window opens the export panel.
    pub export: bool,
}

/// Draws the toolbar and returns the commands it requested.
///
/// The filter toggle changes the document directly because it is a view flag,
/// not a table edit. Every other button is a [`GridAction`] the caller applies
/// through the display-to-model dispatcher.
pub fn show(
    ui: &mut Ui,
    document: &mut Document,
    state: &GridState,
    language: Language,
) -> ToolbarResponse {
    let mut actions = Vec::new();
    let mut export = false;
    let editable = document.can_edit_structure();
    let can_insert_rows = document.can_insert_rows();
    let row_structure = document.can_edit_row_structure();
    let selection = &state.selection;
    let source = document.row_source();
    let row_count = source.map_or(0, |source| source.row_count());
    let column_count = source.map_or(0, |source| source.column_count());
    let selected_rows = selection.rows.iter().any(|row| *row < row_count);
    let selected_columns = selection
        .columns
        .iter()
        .any(|column| *column < column_count);

    let add_above = can_insert_rows && selected_rows;
    let add_below = can_insert_rows;
    let add_left = editable && selected_columns;
    let add_right = editable;
    let delete = if !editable {
        false
    } else if selected_rows {
        row_structure
    } else {
        selected_columns && column_count > 1
    };
    let export_enabled = can_export(document);
    let filter_enabled = document.can_filter();
    let filter_visible = document.row_filter().is_bar_visible;
    let filter_count = enabled_filter_count(document);

    toolbar(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let insert = |ui: &mut Ui, side: Side, name: &str, enabled: bool| {
            tool_button(ui, Glyph::Insert(side), name, enabled, false)
        };
        if insert(ui, Side::Top, tr(language, "Add Row Above"), add_above).clicked() {
            actions.push(GridAction::AddRowAbove);
        }
        if insert(ui, Side::Bottom, tr(language, "Add Row Below"), add_below).clicked() {
            actions.push(GridAction::AddRowBelow);
        }
        toolbar_separator(ui);
        if insert(ui, Side::Left, tr(language, "Add Column Left"), add_left).clicked() {
            actions.push(GridAction::AddColumnLeft);
        }
        if insert(ui, Side::Right, tr(language, "Add Column Right"), add_right).clicked() {
            actions.push(GridAction::AddColumnRight);
        }
        toolbar_separator(ui);
        if tool_button(
            ui,
            Glyph::Trash,
            tr(language, "Delete Selection"),
            delete,
            false,
        )
        .clicked()
        {
            actions.push(GridAction::DeleteSelection);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let filter_label = if filter_visible {
                tr(language, "Hide Filter")
            } else {
                tr(language, "Show Filter")
            };
            let filter_label = if filter_count > 0 {
                format!("{filter_label} ({filter_count})")
            } else {
                filter_label.to_owned()
            };
            if tool_button(
                ui,
                Glyph::Search,
                &filter_label,
                filter_enabled,
                filter_visible,
            )
            .clicked()
            {
                document.toggle_filter_bar();
            }
            if tool_button(
                ui,
                Glyph::Share,
                tr(language, "Export"),
                export_enabled,
                false,
            )
            .clicked()
            {
                export = true;
            }
        });
    });
    ToolbarResponse { actions, export }
}

/// Which half of the table an insert glyph fills.
#[derive(Clone, Copy)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// The toolbar glyphs, drawn after the SF Symbols the macOS app uses:
/// `rectangle.*half.inset.filled` with a green `plus.circle.fill` badge,
/// `trash`, `square.and.arrow.up` and `magnifyingglass`.
///
/// They are painted shapes, not font glyphs: Linux and Windows system fonts
/// have no such symbols and draw arrows from a mismatched fallback face.
#[derive(Clone, Copy)]
enum Glyph {
    Insert(Side),
    Trash,
    Share,
    Search,
}

/// SwiftUI `.green`, the macOS badge colour.
const BADGE_GREEN: Color32 = Color32::from_rgb(0x34, 0xC7, 0x59);

const BUTTON_SIZE: egui::Vec2 = egui::vec2(34.0, 22.0);

/// A bordered icon button like the macOS grid toolbar's.
fn tool_button(
    ui: &mut Ui,
    glyph: Glyph,
    name: &str,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    let theme = crate::theme::current(ui.ctx());
    let colors = theme.colors;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(BUTTON_SIZE, sense);
    let fill = if selected {
        colors.accent
    } else if enabled && (response.hovered() || response.is_pointer_button_down_on()) {
        colors.control_border
    } else if enabled {
        colors.header_background
    } else {
        colors
            .header_background
            .lerp_to_gamma(colors.window_background, 0.5)
    };
    let (fg, badge) = if selected {
        (Color32::WHITE, BADGE_GREEN)
    } else if enabled {
        (colors.label, BADGE_GREEN)
    } else {
        (
            colors.tertiary_label.gamma_multiply(0.6),
            BADGE_GREEN.gamma_multiply(0.45),
        )
    };
    let painter = ui.painter();
    let ppp = painter.pixels_per_point();
    let rect = rect.round_to_pixels(ppp);
    painter.rect_filled(rect, theme.metrics.corner_radius, fill);
    paint_glyph(
        painter,
        rect.center().round_to_pixels(ppp),
        glyph,
        fg,
        badge,
        fill,
    );

    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, name));
    crate::widgets::focus_ring(ui, &response);
    response.on_hover_text(name)
}

/// Paints `glyph` around `c` inside a 22 × 20 point frame.
///
/// Straight strokes are filled rectangles rounded to physical pixels, so they
/// stay one crisp pixel row at 1× instead of a blurred two-pixel line. Only
/// the diagonals and circles rely on anti-aliasing.
fn paint_glyph(
    painter: &egui::Painter,
    c: Pos2,
    glyph: Glyph,
    fg: Color32,
    badge: Color32,
    background: Color32,
) {
    let ppp = painter.pixels_per_point();
    // 1 px at 1×, 3 px (1.5 pt) at 2×: always a whole number of pixels.
    let w = (1.3 * ppp).round().max(1.0) / ppp;
    let at = |x: f32, y: f32| c + vec2(x, y);
    let bar = |x0: f32, y0: f32, x1: f32, y1: f32, color: Color32| {
        let rect = Rect::from_min_max(at(x0, y0), at(x1, y1)).round_to_pixels(ppp);
        painter.rect_filled(rect, 0.0, color);
    };
    let outline = |x0: f32, y0: f32, x1: f32, y1: f32, radius: CornerRadius| {
        let rect = Rect::from_min_max(at(x0, y0), at(x1, y1)).round_to_pixels(ppp);
        painter.rect_stroke(rect, radius, Stroke::new(w, fg), StrokeKind::Inside);
    };
    let stroke = Stroke::new(w, fg);
    match glyph {
        Glyph::Insert(side) => {
            outline(-9.0, -7.0, 8.0, 6.0, CornerRadius::same(2));
            let gap = w + 1.0;
            let (x0, y0, x1, y1) = (-9.0 + gap, -7.0 + gap, 8.0 - gap, 6.0 - gap);
            let (mx, my) = (((x0 + x1) / 2.0).round(), ((y0 + y1) / 2.0).round());
            match side {
                Side::Top => bar(x0, y0, x1, my, fg),
                Side::Bottom => bar(x0, my, x1, y1, fg),
                Side::Left => bar(x0, y0, mx, y1, fg),
                Side::Right => bar(mx, y0, x1, y1, fg),
            }
            let center = at(8.0, 6.0);
            painter.circle_filled(center, 5.5, background);
            painter.circle_filled(center, 4.5, badge);
            bar(5.5, 6.0 - w / 2.0, 10.5, 6.0 + w / 2.0, Color32::WHITE);
            bar(8.0 - w / 2.0, 3.5, 8.0 + w / 2.0, 8.5, Color32::WHITE);
        }
        Glyph::Trash => {
            bar(-6.0, -5.0, 6.0, -5.0 + w, fg);
            outline(-2.5, -7.0, 2.5, -4.0, CornerRadius::same(1));
            outline(
                -4.5,
                -5.0,
                4.5,
                7.0,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 2,
                    se: 2,
                },
            );
            bar(-2.0, -2.5, -2.0 + w, 4.5, fg);
            bar(1.0, -2.5, 1.0 + w, 4.5, fg);
        }
        Glyph::Share => {
            bar(-6.0, -2.0, -3.0, -2.0 + w, fg);
            bar(3.0, -2.0, 6.0, -2.0 + w, fg);
            bar(-6.0, -2.0, -6.0 + w, 7.0, fg);
            bar(6.0 - w, -2.0, 6.0, 7.0, fg);
            bar(-6.0, 7.0 - w, 6.0, 7.0, fg);
            bar(-w / 2.0, -7.5, w / 2.0, 3.0, fg);
            painter.add(Shape::line(
                vec![at(-3.2, -4.6), at(0.0, -7.8), at(3.2, -4.6)],
                stroke,
            ));
        }
        Glyph::Search => {
            painter.circle_stroke(at(-1.5, -1.5), 4.8, Stroke::new(w * 1.2, fg));
            painter.line_segment([at(2.2, 2.2), at(6.0, 6.0)], Stroke::new(w * 1.5, fg));
        }
    }
}
