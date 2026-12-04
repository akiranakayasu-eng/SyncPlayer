//! Seats (a PC and its projectors): the list behind the seat chip (ControlView.swift `SeatsPanel`
//! :549, SeatsView.swift `SeatChip` :23), the window that asks which seat this PC is when a show
//! with several seats is first opened (`SeatChooserView` :44, AppModel.swift `chooseSeat` :576), and
//! switching (`switchSeat` :613).
use crate::edit::Change;
use crate::panels::{Action, Edit, Prefs, View};
use crate::settings::{self, ConfirmKind, Question};
use egui::{CornerRadius, RichText, Ui};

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

/// The seat the master's beacon (`sa`) newly gives this PC, as the Mac's applySeatAssign: only a value
/// not taken before (one chosen by hand afterwards stays), and only a seat the open show has (until the
/// show arrives, the next beacon says it again).
pub fn assigned(sa: &std::collections::BTreeMap<String, String>, name: &str, last: Option<&str>, seats: &[String]) -> Option<String> {
    sa.get(name).filter(|w| Some(w.as_str()) != last && seats.contains(w)).cloned()
}

/// The ping's `sc` (the Mac's seatIsChosen): the seat was given at launch or is the remembered one;
/// nothing for a show with one seat.
pub fn chosen(seats: usize, given: bool, remembered: Option<&str>, current: &str) -> Option<bool> {
    (seats > 1).then(|| given || remembered == Some(current))
}

/// Asks, then switches (the seat menu and the list).
pub fn ask_switch(p: &Prefs, from: &str, e: &mut Edit, out: &mut Vec<Action>, to: &str) {
    settings::ask(p, e, out, switch_question(p, from, to));
}

pub fn ask_delete(p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, name: &str, id: &str) {
    settings::ask(p, e, out, delete_question(p, name, id));
}

fn delete_question(p: &Prefs, name: &str, id: &str) -> Question {
    let ja = p.japanese;
    Question { kind: Some(ConfirmKind::Seat), title: if ja { format!("Seat「{name}」を消しますか？") } else { format!("Delete seat \"{name}\"?") },
        detail: if ja { "その Seat の Screen とレイヤーがファイルから消えます（Ctrl+Z で戻せます）。映像は消えません。".into() }
            else { "Its screens and layers are removed from the file (Ctrl+Z brings them back). Clips are kept.".into() },
        ok: if ja { "消す".into() } else { "Delete".into() }, then: Action::Edit(Change::RemoveSeat { seat: id.into() }), never_again: false }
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
        ui.add(egui::Label::new(RichText::new(if p.japanese { format!("この展示には {} つの Seat があります。Seat は PC 1 台とそのプロジェクターの組です。選んだ Seat はこの PC が覚え、次からは聞きません（あとから Seat Map で変えられます）。", v.seat_rows.len()) }
            else { format!("This show has {} seats. A seat is one machine and its projectors. This PC remembers the seat you choose (change it later in the Seat Map).", v.seat_rows.len()) }).color(t.weak)).wrap());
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

    #[test]
    fn a_seat_only_taken_by_default_says_it_was_not_chosen() {
        assert_eq!(chosen(1, true, Some("A"), "A"), None);
        assert_eq!(chosen(2, false, None, "A"), Some(false));
        assert_eq!(chosen(2, false, Some("B"), "A"), Some(false));
        assert_eq!(chosen(2, false, Some("B"), "B"), Some(true));
        assert_eq!(chosen(2, true, None, "A"), Some(true));
        let mut ping = syncplayer_proto::Message::default();
        assert!(!String::from_utf8(ping.encode()).unwrap().contains("\"sc\""));
        ping.sc = Some(false);
        assert!(String::from_utf8(ping.encode()).unwrap().contains("\"sc\":false"));
    }

    #[test]
    fn the_master_moves_this_pc_once_per_new_seat() {
        let seats: Vec<String> = vec!["A".into(), "B".into()];
        let beacon = |json: &str| serde_json::from_str::<syncplayer_proto::Message>(json).unwrap().sa.unwrap_or_default();
        let sa = beacon(r#"{"k":"b","sa":{"win":"B","air":"A"}}"#);
        assert_eq!(assigned(&sa, "win", None, &seats), Some("B".into()));
        // taken before: a seat chosen by hand afterwards stays
        assert_eq!(assigned(&sa, "win", Some("B"), &seats), None);
        assert_eq!(assigned(&sa, "pi", None, &seats), None);
        // the show with that seat has not come yet
        assert_eq!(assigned(&beacon(r#"{"k":"b","sa":{"win":"C"}}"#), "win", Some("B"), &seats), None);
        assert!(beacon(r#"{"k":"b"}"#).is_empty());
    }
}
