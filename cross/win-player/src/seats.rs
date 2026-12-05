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

/// A seat in a menu: its name and the machines in it, so a seat is known by its machine
/// ("Seat「B」 — NAKA-MOUSE, box-1"; "Seat「C」（空き）" when none), as the Mac's seatMenuTitle (#268).
/// `pc`: this PC's name when the row is this PC's own seat.
pub fn menu_title(row: &SeatRow, pc: Option<&str>, japanese: bool) -> String {
    let mut names: Vec<&str> = pc.into_iter().collect();
    for w in &row.who { if !names.contains(&w.as_str()) { names.push(w); } }
    let who = if names.is_empty() { (if japanese { "（空き）" } else { " (free)" }).to_string() } else { format!(" — {}", names.join(", ")) };
    format!("Seat「{}」{who}", row.name)
}

fn switch_question(p: &Prefs, from: &str, to: &str) -> Question {
    let ja = p.japanese;
    Question { kind: None, title: if ja { format!("この PC を Seat「{to}」にしますか？") } else { format!("Make this PC seat \"{to}\"?") },
        detail: if ja { format!("Screen・レイヤー・音がその Seat のものに変わります。いまの Seat「{from}」の設定はファイルに残ります。") }
            else { format!("Screens, layers and sound change to that seat's. The current seat \"{from}\" stays in the file as it is.") },
        ok: if ja { "切り替える".into() } else { "Switch".into() }, then: Action::SwitchSeat(to.to_string()), never_again: false, cancel_first: false }
}

/// The seat the master's beacon (`sa`) newly gives this PC, as the Mac's applySeatAssign: only a value
/// not taken before (one chosen by hand afterwards stays), and only a seat the open show has (until the
/// show arrives, the next beacon says it again).
pub fn assigned(sa: &std::collections::BTreeMap<String, String>, name: &str, last: Option<&str>, seats: &[String]) -> Option<String> {
    sa.get(name).filter(|w| Some(w.as_str()) != last && seats.contains(w)).cloned()
}

/// The Screen (and layer) the master's beacon (`se`: seat name, screen id, and from Mac #197 a layer id) newly
/// says it edits on this PC's seat, as the Mac's applyEditing (#190, #197): once per new value (one chosen by
/// hand afterwards stays until the master picks another), and only a Screen this seat has (until the show
/// arrives, the next beacon says it again). The layer only when that Screen has it; else it is left alone.
pub fn edited_screen(se: Option<&[String]>, seat: &str, last: Option<&[String]>, doc: &serde_json::Value) -> Option<(String, Option<String>)> {
    let se = se.filter(|e| (e.len() == 2 || e.len() == 3) && Some(*e) != last && e[0] == seat)?;
    let seat = doc["seats"].as_array()?.iter().find(|s| s["name"].as_str() == Some(seat))?;
    let screen = seat["outputs"].as_array()?.iter().find(|o| o["id"].as_str() == Some(se[1].as_str()))?;
    let layer = se.get(2).filter(|l| screen["layers"].as_array().is_some_and(|a| a.iter().any(|x| x["id"].as_str() == Some(l.as_str())))).cloned();
    Some((se[1].clone(), layer))
}

/// The ping's `sc` (the Mac's seatIsChosen): the seat was given at launch or is the remembered one;
/// nothing for a show with one seat.
pub fn chosen(seats: usize, given: bool, remembered: Option<&str>, current: &str) -> Option<bool> {
    (seats > 1).then(|| given || remembered == Some(current))
}

/// A seat switch asked for on this PC: it waits while a file dialog or another read is under way,
/// is remembered only once it can be shown, and is read again if the show changed under the read.
#[derive(Default)]
pub struct Switch { wanted: Option<String>, reading: Option<(u64, String)>, 
    /// Counts the times the open show was put up or changed.
    pub shows: u64 }

#[derive(Debug, PartialEq)]
pub enum Next { Nothing,
    /// Already in it: only remembered.
    Stay(String),
    /// Read the show again for this seat.
    Load(String),
    /// The open show no longer has it.
    Gone(String) }

impl Switch {
    /// The latest one asked wins.
    pub fn ask(&mut self, name: String) { self.wanted = Some(name); }
    /// What to do now. `busy`: a dialog or a read is under way (the seat stays waiting).
    pub fn next(&mut self, busy: bool, current: &str, seats: &[String]) -> Next {
        if busy { return Next::Nothing; }
        let Some(w) = self.wanted.take() else { return Next::Nothing };
        if !seats.contains(&w) { return Next::Gone(w); }
        if w == current { return Next::Stay(w); }
        self.reading = Some((self.shows, w.clone()));
        Next::Load(w)
    }
    /// The read ended. true: show it. false: the open show changed meanwhile (the master's arrived,
    /// say), so what was read is old: the seat is asked for again, unless another was asked since.
    pub fn finished(&mut self) -> bool {
        match self.reading.take() {
            Some((at, w)) if at != self.shows => { self.wanted.get_or_insert(w); false }
            _ => true,
        }
    }
}

/// The master's show replaced one with another id: the seat it gives this PC is applied afresh,
/// even when the same value was taken before (it was taken in another show).
pub fn apply_assign_again(open: &serde_json::Value, arrived: &serde_json::Value) -> bool { open["id"] != arrived["id"] }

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
        ok: if ja { "消す".into() } else { "Delete".into() }, then: Action::Edit(Change::RemoveSeat { seat: id.into() }), never_again: false, cancel_first: false }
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
    #[test]
    fn a_seat_in_a_menu_names_its_machines_or_says_free() {
        let row = |name: &str, who: &[&str]| SeatRow { id: name.into(), name: name.into(), summary: String::new(), who: who.iter().map(|w| w.to_string()).collect() };
        assert_eq!(menu_title(&row("A", &[]), Some("NAKA-MOUSE"), true), "Seat「A」 — NAKA-MOUSE");
        assert_eq!(menu_title(&row("B", &["box-1", "iPad mini"]), None, true), "Seat「B」 — box-1, iPad mini");
        assert_eq!(menu_title(&row("A", &["NAKA-MOUSE", "Pro"]), Some("NAKA-MOUSE"), false), "Seat「A」 — NAKA-MOUSE, Pro");
        assert_eq!(menu_title(&row("C", &[]), None, true), "Seat「C」（空き）");
        assert_eq!(menu_title(&row("C", &[]), None, false), "Seat「C」 (free)");
    }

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

    fn names(a: &[&str]) -> Vec<String> { a.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn a_seat_asked_while_something_is_read_waits_and_is_not_lost() {
        let (mut s, seats) = (Switch::default(), names(&["A", "B", "C"]));
        s.ask("B".into());
        // a file dialog is up: nothing happens, however often it is looked at
        assert_eq!(s.next(true, "A", &seats), Next::Nothing);
        s.ask("C".into());
        assert_eq!(s.next(false, "A", &seats), Next::Load("C".into()));
        assert_eq!(s.next(false, "A", &seats), Next::Nothing);
        assert!(s.finished(), "nothing changed: shown");
        // already there: only remembered; a seat the show lost is said so
        s.ask("C".into());
        assert_eq!(s.next(false, "C", &seats), Next::Stay("C".into()));
        s.ask("Z".into());
        assert_eq!(s.next(false, "C", &seats), Next::Gone("Z".into()));
    }

    #[test]
    fn a_show_that_arrived_during_the_read_is_not_overwritten() {
        let (mut s, seats) = (Switch::default(), names(&["A", "B"]));
        s.ask("B".into());
        assert_eq!(s.next(false, "A", &seats), Next::Load("B".into()));
        s.shows += 1; // the master's show was put up
        assert!(!s.finished(), "what was read is old");
        // asked again, of the show that is open now
        assert_eq!(s.next(false, "A", &seats), Next::Load("B".into()));
        assert!(s.finished());
        // another seat asked during the read: that one wins
        s.ask("B".into());
        s.next(false, "A", &seats);
        (s.shows, _) = (s.shows + 1, s.ask("A".into()));
        assert!(!s.finished());
        assert_eq!(s.next(false, "B", &seats), Next::Load("A".into()));
    }

    #[test]
    fn the_masters_seat_counts_again_in_another_show() {
        let show = |id: &str| serde_json::json!({ "id": id });
        assert!(apply_assign_again(&show("mine"), &show("theirs")));
        assert!(!apply_assign_again(&show("theirs"), &show("theirs")), "a seat chosen by hand stays while the show is the same");
        // given again in the new show, though the value was taken in the old one
        let sa: std::collections::BTreeMap<String, String> = [("pc".to_string(), "B".to_string())].into();
        assert_eq!(assigned(&sa, "pc", Some("B"), &names(&["A", "B"])), None);
        assert_eq!(assigned(&sa, "pc", None, &names(&["A", "B"])), Some("B".into()));
    }

    #[test]
    fn the_masters_edited_screen_is_chosen_here_once_per_new_value() {
        let beacon: syncplayer_proto::Message = serde_json::from_str(r#"{"k":"b","se":["B","o2"]}"#).unwrap();
        let se = beacon.se.clone().unwrap();
        let doc = |screens: &[&str]| serde_json::json!({ "seats": [{ "name": "B", "outputs": screens.iter().map(|id| serde_json::json!({ "id": id, "layers": [{ "id": format!("{id}-l") }] })).collect::<Vec<_>>() }] });
        let both = doc(&["o1", "o2"]);
        assert_eq!(edited_screen(Some(se.as_slice()), "B", None, &both), Some(("o2".into(), None)));
        // taken once: a Screen chosen by hand afterwards stays
        assert_eq!(edited_screen(Some(se.as_slice()), "B", Some(se.as_slice()), &both), None);
        // another seat's, a Screen this seat does not have (yet), or nothing said
        assert_eq!(edited_screen(Some(se.as_slice()), "A", None, &both), None);
        assert_eq!(edited_screen(Some(se.as_slice()), "B", None, &doc(&["o1"])), None);
        assert_eq!(edited_screen(None, "B", None, &both), None);
        // the master picks another: chosen again
        let next = vec!["B".to_string(), "o1".to_string()];
        assert_eq!(edited_screen(Some(next.as_slice()), "B", Some(se.as_slice()), &both), Some(("o1".into(), None)));
        // Mac #197: and its layer, when that Screen has it (another id is left alone)
        let with = vec!["B".to_string(), "o2".to_string(), "o2-l".to_string()];
        assert_eq!(edited_screen(Some(with.as_slice()), "B", Some(se.as_slice()), &both), Some(("o2".into(), Some("o2-l".into()))));
        let gone = vec!["B".to_string(), "o2".to_string(), "o1-l".to_string()];
        assert_eq!(edited_screen(Some(gone.as_slice()), "B", Some(with.as_slice()), &both), Some(("o2".into(), None)));
        // sent only when there is one
        assert!(!String::from_utf8(syncplayer_proto::Message::new("b").encode()).unwrap().contains("\"se\""));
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
