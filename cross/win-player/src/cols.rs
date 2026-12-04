//! Column widths dragged by the line beside a column name (BlenderStyle.swift `ColumnGrip`), used by
//! every list and table with column names. A width of 0 means automatic; the widths are kept in Prefs.
use egui::{RichText, Ui};

const LEAST: f32 = 36.0;
const MOST: f32 = 600.0;
const GRIP: f32 = 8.0;

/// The line itself. `shown` is the column's width now; `after`: the column is to the right of the
/// line, so dragging left widens it. A drag sets `width`, a double press puts it back to automatic.
pub fn grip(ui: &mut Ui, width: &mut f32, shown: f32, after: bool, japanese: bool) {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(GRIP, 16.0), egui::Sense::click_and_drag());
    let r = r.on_hover_cursor(egui::CursorIcon::ResizeHorizontal).on_hover_text(if japanese { "ドラッグで列の幅を変える。ダブルクリックで自動の幅に戻す" } else { "Drag to change the column width. Double-click for the automatic width" });
    if r.dragged() { ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal); }
    let weak = ui.visuals().weak_text_color();
    ui.painter().line_segment([egui::pos2(rect.center().x, rect.top() + 2.0), egui::pos2(rect.center().x, rect.bottom() - 2.0)], egui::Stroke::new(1.0, weak));
    let by = r.drag_delta().x * if after { -1.0 } else { 1.0 };
    if r.double_clicked() { *width = 0.0; }
    else if r.dragged() && by != 0.0 { *width = (shown + by).clamp(LEAST, MOST); }
}

/// A table's column name with its line at the right. `seen` is the widest cell of the frame before.
pub fn title(ui: &mut Ui, width: &mut f32, seen: f32, text: RichText, japanese: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let set = *width;
        if set > 0.0 { ui.set_max_width(set); }
        let words = egui::Label::new(text).selectable(false);
        let label = ui.scope(|ui| {
            if set > 0.0 { ui.set_max_width((set - GRIP).max(1.0)); ui.add(words.truncate()) } else { ui.add(words.extend()) }
        }).inner;
        let shown = if set > 0.0 { set } else { seen.max(label.rect.width() + GRIP) };
        ui.add_space((shown - label.rect.width() - GRIP).max(0.0));
        grip(ui, width, shown, false, japanese);
    });
}

/// One cell of a table: as wide as its column is set to (the words cut with …), and its width noted.
pub fn cell(ui: &mut Ui, width: f32, seen: &mut f32, add: impl FnOnce(&mut Ui)) {
    ui.scope(|ui| {
        if width > 0.0 {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        }
        add(ui);
        *seen = seen.max(ui.min_rect().width());
    });
}

/// Kept widths as read from the settings file.
pub fn read<const N: usize>(v: &serde_json::Value) -> [f32; N] {
    let mut out = [0.0f32; N];
    if let Some(list) = v.as_array() { for (i, w) in list.iter().take(N).enumerate() { out[i] = w.as_f64().unwrap_or(0.0).clamp(0.0, MOST as f64) as f32; } }
    out
}
