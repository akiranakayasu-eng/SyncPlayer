//! Seats (a PC and its projectors): the list behind the seat chip (ControlView.swift `SeatsPanel`
//! :549, SeatsView.swift `SeatChip` :23), the window that asks which seat this PC is when a show
//! with several seats is first opened (`SeatChooserView` :44, AppModel.swift `chooseSeat` :576), and
//! switching (`switchSeat` :613).
use crate::edit::{self, Change};
use crate::panels::{Action, Edit, Prefs, View};
use crate::settings::{self, ConfirmKind, Question};
use egui::{Color32, CornerRadius, RichText, Ui};

#[derive(Debug, Clone, PartialEq)]
pub struct SeatRow {
    pub id: String,
    pub name: String,
    /// "Screen 1 · 2 layers" and the front layers' names.
    pub summary: String,
    /// Machines the master hears in this seat.
    pub who: Vec<String>,
}

/// A, B, C … by the seat's place in the list.
pub fn letter(i: usize) -> String { if i < 26 { ((b'A' + i as u8) as char).to_string() } else { (i + 1).to_string() } }

/// What the list and the chooser show for each seat of `doc`.
pub fn rows(doc: &serde_json::Value, peers: &[(String, String)], japanese: bool) -> Vec<SeatRow> {
    let list = |v: &serde_json::Value| v.as_array().cloned().unwrap_or_default();
    let clip_name = |id: &str| list(&doc["clips"]).iter().find(|c| c["id"] == id).and_then(|c| c["path"].as_str())
        .map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string()).unwrap_or_default();
    list(&doc["seats"]).iter().map(|s| {
        let name = s["name"].as_str().unwrap_or("?").to_string();
        let outputs = list(&s["outputs"]);
        // front first
        let layers: Vec<serde_json::Value> = outputs.iter().flat_map(|o| list(&o["layers"])).collect();
        let names: Vec<String> = layers.iter().rev().map(|l| l["name"].as_str().map(String::from).unwrap_or_else(|| clip_name(l["clipID"].as_str().unwrap_or(""))))
            .filter(|n| !n.is_empty()).collect();
        let mut summary = if japanese { format!("Screen {} · レイヤー {}", outputs.len(), layers.len()) }
            else { format!("{} screen(s) · {} layer(s)", outputs.len(), layers.len()) };
        if !names.is_empty() {
            summary += &format!("\n{}{}", names.iter().take(4).cloned().collect::<Vec<_>>().join(if japanese { "、" } else { ", " }), if names.len() > 4 { "…" } else { "" });
        }
        SeatRow { id: s["id"].as_str().unwrap_or("").to_string(), who: peers.iter().filter(|p| p.1 == name).map(|p| p.0.clone()).collect(), name, summary }
    }).collect()
}

fn switch_question(p: &Prefs, from: &str, to: &str) -> Question {
    let ja = p.japanese;
    Question { kind: None, title: if ja { format!("この PC を Seat「{to}」にしますか？") } else { format!("Make this PC seat \"{to}\"?") },
        detail: if ja { format!("Screen・レイヤー・音がその Seat のものに変わります。いまの Seat「{from}」の設定はファイルに残ります。") }
            else { format!("Screens, layers and sound change to that seat's. The current seat \"{from}\" stays in the file as it is.") },
        ok: if ja { "切り替える".into() } else { "Switch".into() }, then: Action::SwitchSeat(to.to_string()), never_again: false }
}

/// Asks, then switches (the seat menu and the list).
pub fn ask_switch(p: &Prefs, v: &View, e: &mut Edit, out: &mut Vec<Action>, to: &str) {
    let from = v.seats.get(v.seat_index).cloned().unwrap_or_default();
    e.seats_open = false;
    settings::ask(p, e, out, switch_question(p, &from, to));
}

fn delete_question(p: &Prefs, name: &str, id: &str) -> Question {
    let ja = p.japanese;
    Question { kind: Some(ConfirmKind::Seat), title: if ja { format!("Seat「{name}」を消しますか？") } else { format!("Delete seat \"{name}\"?") },
        detail: if ja { "その Seat の Screen とレイヤーがファイルから消えます（Ctrl+Z で戻せます）。映像は消えません。".into() }
            else { "Its screens and layers are removed from the file (Ctrl+Z brings them back). Clips are kept.".into() },
        ok: if ja { "消す".into() } else { "Delete".into() }, then: Action::Edit(Change::RemoveSeat { seat: id.into() }), never_again: false }
}

/// A seat's letter in a box, lit when it is this PC's.
fn badge(ui: &mut Ui, text: &str, on: bool, size: f32) {
    let t = crate::theme::theme(ui.visuals().dark_mode);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(rect, size * 0.25, if on { t.select } else { t.button });
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(size * 0.6), if on { t.select_text } else { t.text });
}

/// The list behind the seat chip.
pub fn list_window(root: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    if !e.seats_open { return; }
    let t = crate::theme::theme(root.visuals().dark_mode);
    let l = |ja: &'static str, en: &'static str| if p.japanese { ja } else { en };
    let current = v.seat_rows.get(v.seat_index).map(|s| s.id.clone()).unwrap_or_default();
    let picked = e.seat_row.clone().filter(|id| v.seat_rows.iter().any(|s| &s.id == id)).unwrap_or_else(|| current.clone());
    let mut open = true;
    let mut action: Option<(char, String)> = None;
    let r = egui::Modal::new(egui::Id::unique("seats")).show(root.ctx(), |ui| {
        ui.set_width(380.0);
        let title = ui.horizontal(|ui| { ui.label(RichText::new("Seats").strong().size(13.5)); ui.allocate_exact_size(egui::vec2(16.0, 14.0), egui::Sense::hover()).0 });
        if let Some(url) = crate::guide::manual_part("seats") { crate::panels::help_mark(ui, &t, title.response.rect, title.inner, url, out); }
        ui.label(RichText::new(l("Seat は PC 1 台とそのプロジェクターの組。Screen・レイヤー・音はこの Seat のものです。", "A seat is one machine and its projectors. Screens, layers and sound are the seat's.")).small().color(t.weak));
        ui.add_space(4.0);
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for (k, s) in v.seat_rows.iter().enumerate() {
                let chosen = s.id == picked;
                let renaming = e.renaming.as_ref().map(|r| r.0 == s.id).unwrap_or(false);
                let fill = if chosen { t.header } else { Color32::TRANSPARENT };
                let inner = egui::Frame::new().fill(fill).corner_radius(CornerRadius::same(t.radius)).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        badge(ui, &letter(k), s.id == current, 18.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if s.id == current { ui.label(RichText::new(l("この PC", "This PC")).small().strong().color(t.select)); }
                            else {
                                let who = if !s.who.is_empty() { s.who.join(", ") } else if v.is_master { l("空き", "free").to_string() } else { String::new() };
                                ui.label(RichText::new(who).small().color(if s.who.len() > 1 { t.warn } else { t.weak }));
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                if renaming {
                                    if let Some(done) = crate::panels::name_field(ui, e, &s.name) {
                                        let name = done.trim();
                                        if !name.is_empty() && name != s.name {
                                            if v.seat_rows.iter().any(|o| o.id != s.id && o.name == name) {
                                                out.push(Action::Notice(if p.japanese { format!("Seat「{name}」はもうあります") } else { format!("There is already a seat \"{name}\"") }));
                                            } else { out.push(Action::Edit(Change::RenameSeat { seat: s.id.clone(), name: name.to_string() })); }
                                        }
                                    }
                                } else {
                                    ui.add(egui::Label::new(&s.name).truncate().selectable(false));
                                }
                            });
                        });
                    });
                });
                let row = ui.interact(inner.response.rect, ui.scope_id().with(("seat row", k)), if renaming { egui::Sense::hover() } else { egui::Sense::click() });
                if row.clicked() || row.secondary_clicked() { e.seat_row = Some(s.id.clone()); }
                if row.double_clicked() { e.renaming = Some((s.id.clone(), s.name.clone(), true)); }
                row.context_menu(|ui| {
                    if ui.button(l("名前を変える", "Rename")).clicked() { e.renaming = Some((s.id.clone(), s.name.clone(), true)); ui.close(); }
                    if ui.button(l("複製", "Duplicate")).clicked() { action = Some(('d', s.id.clone())); ui.close(); }
                    if ui.add_enabled(s.id != current, egui::Button::new(l("この PC をこの Seat にする", "Make This PC This Seat"))).clicked() { action = Some(('s', s.id.clone())); ui.close(); }
                    if ui.add_enabled(v.seat_rows.len() > 1, egui::Button::new(l("Seat を消す…", "Delete Seat…"))).clicked() { action = Some(('x', s.id.clone())); ui.close(); }
                });
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button(l("追加", "Add")).on_hover_text(l("Seat を足す", "Add a seat")).clicked() { action = Some(('a', String::new())); }
            if ui.button(l("複製", "Duplicate")).clicked() { action = Some(('d', picked.clone())); }
            if ui.add_enabled(v.seat_rows.len() > 1, egui::Button::new(l("消す…", "Delete…"))).clicked() { action = Some(('x', picked.clone())); }
        });
        if ui.add_enabled(picked != current && !v.busy, egui::Button::new(l("この PC をこの Seat にする", "Make This PC This Seat"))).clicked() { action = Some(('s', picked.clone())); }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button(l("閉じる", "Close")).clicked() { open = false; } });
    });
    if r.should_close() && e.renaming.is_none() { open = false; }
    if !open { (e.seats_open, e.renaming) = (false, None); }
    let Some((what, id)) = action else { return };
    let name = v.seat_rows.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
    match what {
        'a' => { let new = edit::new_id(); e.seat_row = Some(new.clone()); out.push(Action::Edit(Change::AddSeat { id: new })); }
        'd' => { let new = edit::new_id(); e.seat_row = Some(new.clone()); out.push(Action::Edit(Change::DuplicateSeat { seat: id, id: new })); }
        's' => ask_switch(p, v, e, out, &name),
        _ => { e.seats_open = false; settings::ask(p, e, out, delete_question(p, &name, &id)); }
    }
}

/// "Which seat is this PC?" over the control window.
pub fn chooser(root: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    if !v.choose_seat { e.choosing = None; return; }
    let t = crate::theme::theme(root.visuals().dark_mode);
    let l = |ja: &'static str, en: &'static str| if p.japanese { ja } else { en };
    let picked = e.choosing.unwrap_or(v.seat_index).min(v.seat_rows.len().saturating_sub(1));
    let mut done: Option<Option<String>> = None;
    egui::Modal::new(egui::Id::unique("which seat")).show(root.ctx(), |ui| {
        ui.set_width(540.0);
        ui.label(RichText::new(l("この PC はどの Seat ですか", "Which seat is this PC?")).strong().size(16.0));
        ui.add(egui::Label::new(RichText::new(if p.japanese { format!("この展示には {} つの Seat があります。Seat は PC 1 台とそのプロジェクターの組です。選んだ Seat はこの PC が覚え、次からは聞きません（あとから左上の Seat の札で変えられます）。", v.seat_rows.len()) }
            else { format!("This show has {} seats. A seat is one machine and its projectors. This PC remembers the seat you choose (change it later with the seat label at the top).", v.seat_rows.len()) }).color(t.weak)).wrap());
        ui.add_space(6.0);
        egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            for (r, row) in v.seat_rows.chunks(3).enumerate() {
                ui.horizontal_top(|ui| {
                    for (c, s) in row.iter().enumerate() {
                        let k = r * 3 + c;
                        let on = k == picked;
                        let card = egui::Frame::new().fill(if on { t.header } else { t.panel }).corner_radius(CornerRadius::same(t.radius)).inner_margin(egui::Margin::same(8))
                            .stroke(egui::Stroke::new(if on { 2.0 } else { 1.0 }, if on { t.select } else { t.active }))
                            .show(ui, |ui| ui.vertical(|ui| {
                                ui.set_width(150.0);
                                ui.set_min_height(90.0);
                                ui.label(RichText::new(letter(k)).strong().size(22.0));
                                ui.add(egui::Label::new(RichText::new(&s.name).strong()).truncate().selectable(false));
                                ui.add(egui::Label::new(RichText::new(&s.summary).small().color(t.weak)).wrap().selectable(false));
                            }));
                        let press = ui.interact(card.response.rect, ui.scope_id().with(("seat card", k)), egui::Sense::click());
                        if press.clicked() { e.choosing = Some(k); }
                        if press.double_clicked() { done = Some(Some(s.name.clone())); }
                    }
                });
                ui.add_space(6.0);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let name = v.seat_rows.get(picked).map(|s| s.name.clone()).unwrap_or_default();
            let use_it = if p.japanese { format!("{name} にする") } else { format!("Use {name}") };
            if ui.button(use_it).clicked() { done = Some(Some(name)); }
            if ui.button(l("あとで（最初の Seat にする）", "Later (use the first seat)")).clicked() { done = Some(None); }
        });
    });
    if let Some(d) = done { out.push(Action::ChoseSeat(d)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_seat_is_described_with_its_front_layers_and_who_is_in_it() {
        let doc = json!({ "clips": [ { "id": "c1", "path": "movies/back.mp4" }, { "id": "c2", "path": "b.mp4" } ],
            "seats": [ { "id": "s1", "name": "Left", "outputs": [ { "layers": [ { "clipID": "c1" }, { "clipID": "c2", "name": "Sky" } ] }, { "layers": [] } ] } ] });
        let r = rows(&doc, &[("air".into(), "Left".into()), ("pc".into(), "Other".into())], false);
        assert_eq!((r[0].summary.as_str(), r[0].who.clone()), ("2 screen(s) · 2 layer(s)\nSky, back.mp4", vec!["air".to_string()]));
        assert_eq!((letter(0), letter(27)), ("A".to_string(), "28".to_string()));
    }
}
