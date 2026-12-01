//! Collect Files (素材をまとめる): the show and every movie and mask it uses, copied into one folder
//! or zip with paths relative to the show, to be carried to any machine (Show.swift `Collect` :409;
//! the window is SeatsView.swift `CollectView` :100; AppModel.swift `collect` :726, `relink` :711).
use crate::show::ShowFile;
use crate::{edit, theme, ui, App};
use egui::{RichText, Ui};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;

/// A file the show uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub mask: bool,
    /// As the show writes it.
    pub path: String,
    /// Where it is on this PC; None: not found.
    pub file: Option<PathBuf>,
    /// The seats that use it (empty: a clip no seat uses).
    pub seats: Vec<String>,
    pub size: Option<u64>,
}

impl Item {
    pub fn name(&self) -> &str { name_of(&self.path) }
}

fn name_of(path: &str) -> &str { path.rsplit(['/', '\\']).next().unwrap_or(path) }

fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }

fn layers_of(seat: &Value) -> impl Iterator<Item = &Value> { list(&seat["outputs"]).flat_map(|o| list(&o["layers"])) }

/// The show to write: every seat, or only the named one and the clips it uses.
pub fn scoped(doc: &Value, seat: Option<&str>) -> Value {
    let mut d = doc.clone();
    let Some(name) = seat else { return d };
    let Some(one) = list(&doc["seats"]).find(|s| s["name"] == name).cloned() else { return d };
    let mut used: HashSet<String> = layers_of(&one).filter_map(|l| l["clipID"].as_str().map(String::from)).collect();
    if let Some(a) = one["audioClip"].as_str() { used.insert(a.to_string()); }
    d["seats"] = json!([one]);
    d["clips"] = Value::Array(list(&doc["clips"]).filter(|c| used.contains(c["id"].as_str().unwrap_or(""))).cloned().collect());
    if !used.contains(d["loopClip"].as_str().unwrap_or("")) { if let Some(o) = d.as_object_mut() { o.remove("loopClip"); } }
    d
}

/// Every file `doc` uses, movies first. `show`: where the show is, to find them from.
pub fn items(doc: &Value, show: &Path) -> Vec<Item> {
    let found = ShowFile::parse(&doc.to_string(), show).ok();
    let item = |mask: bool, path: &str, seats: Vec<String>| {
        let file = found.as_ref().and_then(|s| s.find(path));
        let size = file.as_ref().and_then(|f| std::fs::metadata(f).ok()).map(|m| m.len());
        Item { mask, path: path.to_string(), file, seats, size }
    };
    let seat_name = |s: &Value| s["name"].as_str().unwrap_or("?").to_string();
    let mut out: Vec<Item> = list(&doc["clips"]).map(|c| {
        let id = c["id"].as_str().unwrap_or("");
        let seats = list(&doc["seats"]).filter(|s| s["audioClip"] == id || layers_of(s).any(|l| l["clipID"] == id)).map(seat_name).collect();
        item(false, c["path"].as_str().unwrap_or(""), seats)
    }).collect();
    let mut masks: Vec<(String, Vec<String>)> = vec![];
    for s in list(&doc["seats"]) {
        for m in layers_of(s).filter_map(|l| l["mask"].as_str()) {
            let k = masks.iter().position(|x| x.0 == m).unwrap_or_else(|| { masks.push((m.to_string(), vec![])); masks.len() - 1 });
            if !masks[k].1.contains(&seat_name(s)) { masks[k].1.push(seat_name(s)); }
        }
    }
    out.extend(masks.into_iter().map(|(m, seats)| item(true, &m, seats)));
    out
}

#[derive(Debug, PartialEq)]
pub struct Done {
    /// The folder, or the zip.
    pub made: PathBuf,
    pub copied: usize,
    pub missing: Vec<String>,
}

/// What is written: the show with its paths inside the folder, which file goes where, the report.
struct Plan { doc: Value, copies: Vec<(PathBuf, String)>, missing: Vec<String> }

fn plan(doc: &Value, show: &Path) -> Plan {
    let mut places: HashMap<PathBuf, String> = HashMap::new();
    let mut taken: HashSet<String> = HashSet::new();
    let (mut copies, mut missing) = (vec![], vec![]);
    let mut new_path: HashMap<(bool, String), String> = HashMap::new();
    for it in items(doc, show) {
        let Some(file) = it.file.clone() else { missing.push(it.path.clone()); continue };
        let sub = if it.mask { "masks" } else { "movies" };
        let rel = match places.get(&file) {
            Some(r) => r.clone(),
            None => {
                // two files of one name: name-2.ext, name-3.ext (case does not tell names apart)
                let n = name_of(&it.path);
                let (base, ext) = n.rsplit_once('.').map(|(b, e)| (b, format!(".{e}"))).unwrap_or((n, String::new()));
                let mut name = n.to_string();
                let mut k = 2;
                while !taken.insert(format!("{sub}/{}", name.to_lowercase())) { name = format!("{base}-{k}{ext}"); k += 1; }
                let rel = format!("{sub}/{name}");
                places.insert(file.clone(), rel.clone());
                copies.push((file, rel.clone()));
                rel
            }
        };
        new_path.insert((it.mask, it.path.clone()), rel);
    }
    let mut d = doc.clone();
    let swap = |v: &mut Value, mask: bool| { if let Some(r) = v.as_str().and_then(|p| new_path.get(&(mask, p.to_string()))) { *v = json!(r); } };
    if let Some(clips) = d["clips"].as_array_mut() { for c in clips { if c.get("path").is_some() { swap(&mut c["path"], false); } } }
    for s in d["seats"].as_array_mut().into_iter().flatten() {
        for o in s.get_mut("outputs").and_then(|o| o.as_array_mut()).into_iter().flatten() {
            for l in o.get_mut("layers").and_then(|l| l.as_array_mut()).into_iter().flatten() {
                if l.get("mask").map(|m| m.is_string()).unwrap_or(false) { swap(&mut l["mask"], true); }
            }
        }
    }
    Plan { doc: d, copies, missing }
}

fn report(name: &str, p: &Plan) -> String {
    let seats = list(&p.doc["seats"]).filter_map(|s| s["name"].as_str()).collect::<Vec<_>>().join(", ");
    let mut r = format!("SyncPlayer {}  {}\n{name}.syncshow  seats: {seats}\n\ncopied ({}):\n", crate::VERSION, crate::wall_iso(), p.copies.len());
    let mut files: Vec<&str> = p.copies.iter().map(|c| c.1.as_str()).collect();
    files.sort();
    for f in files { r += &format!("  {f}\n"); }
    if !p.missing.is_empty() {
        r += &format!("\nnot found ({}):\n", p.missing.len());
        for m in &p.missing { r += &format!("  {m}\n"); }
    }
    r
}

/// Makes the folder `dest` (which must not be there yet), or `dest`.zip. `seat`: this PC's seat
/// when only that one is taken. A failure part way leaves nothing behind.
pub fn run(doc: &Value, show: &Path, seat: Option<&str>, here: &str, dest: &Path, zip: bool) -> Result<Done, String> {
    let name = dest.file_name().map(|n| n.to_string_lossy().to_string()).ok_or("no name")?;
    let name = if zip && name.to_lowercase().ends_with(".zip") { name[..name.len() - 4].to_string() } else { name };
    let p = plan(&scoped(doc, seat), show);
    let shown = serde_json::to_string_pretty(&edit::for_file(&p.doc, seat.unwrap_or(here))).map_err(|e| e.to_string())?;
    let text = report(&name, &p);
    let made = if zip { dest.with_file_name(format!("{name}.zip")) } else { dest.to_path_buf() };
    if zip {
        // written beside it first: an older zip of this name stays until the new one is whole
        let part = made.with_file_name(format!("{name}.zip.part"));
        let result = write_zip(&part, &name, &p, &shown, &text).and_then(|_| std::fs::rename(&part, &made).map_err(|e| e.to_string()));
        if result.is_err() { let _ = std::fs::remove_file(&part); }
        result?;
    } else {
        // only a folder made here is ever removed
        std::fs::create_dir(&made).map_err(|e| if made.exists() { format!("“{name}” already exists") } else { e.to_string() })?;
        let result = write_folder(&made, &name, &p, &shown, &text);
        if result.is_err() { let _ = std::fs::remove_dir_all(&made); }
        result?;
    }
    Ok(Done { made, copied: p.copies.len(), missing: p.missing })
}

fn write_folder(to: &Path, name: &str, p: &Plan, show: &str, report: &str) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(to.join("movies")).map_err(e)?;
    for (from, rel) in &p.copies {
        let target = to.join(rel);
        if let Some(dir) = target.parent() { std::fs::create_dir_all(dir).map_err(e)?; }
        std::fs::copy(from, &target).map_err(|x| format!("{}: {x}", from.display()))?;
    }
    std::fs::write(to.join(format!("{name}.syncshow")), show).map_err(e)?;
    std::fs::write(to.join("report.txt"), report).map_err(e)
}

/// Movies are compressed already: they are stored as they are.
fn write_zip(to: &Path, name: &str, p: &Plan, show: &str, report: &str) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    let z = |e: zip::result::ZipError| e.to_string();
    let mut out = zip::ZipWriter::new(std::fs::File::create(to).map_err(e)?);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
    for (from, rel) in &p.copies {
        out.start_file(format!("{name}/{rel}"), options).map_err(z)?;
        std::io::copy(&mut std::fs::File::open(from).map_err(|x| format!("{}: {x}", from.display()))?, &mut out).map_err(e)?;
    }
    for (file, text) in [(format!("{name}.syncshow"), show), ("report.txt".to_string(), report)] {
        out.start_file(format!("{name}/{file}"), options).map_err(z)?;
        out.write_all(text.as_bytes()).map_err(e)?;
    }
    out.finish().map_err(z)?;
    Ok(())
}

/// "12.3 MB", in thousands as Finder and the Mac's window count.
pub fn size_text(bytes: u64) -> String {
    let b = bytes as f64;
    if b < 1e3 { format!("{bytes} B") } else if b < 1e6 { format!("{:.0} KB", b / 1e3) }
    else if b < 1e9 { format!("{:.1} MB", b / 1e6) } else { format!("{:.2} GB", b / 1e9) }
}

// ---- the window

/// What the window is set to, and a copy that is running.
pub struct State {
    pub zip: bool,
    pub seat_only: bool,
    pub reveal: bool,
    pub running: Option<std::sync::mpsc::Receiver<Result<Done, String>>>,
}

impl Default for State { fn default() -> State { State { zip: false, seat_only: false, reveal: true, running: None } } }

#[derive(Debug, Clone, PartialEq)]
pub enum Ask { Locate(Item), Go, Close }

pub struct Shown { pub items: Vec<Item>, pub seats: usize, pub seat: String, pub busy: bool, pub japanese: bool }

pub fn draw(root: &mut Ui, v: &Shown, s: &mut State, out: &mut Vec<Ask>) {
    let t = theme::theme(root.visuals().dark_mode);
    let l = |ja: &'static str, en: &'static str| if v.japanese { ja } else { en };
    root.painter().rect_filled(root.max_rect(), 0.0, t.panel);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(t.panel).inner_margin(egui::Margin::same(14))).show(root, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(l("形", "Format")).color(t.weak));
            if ui.selectable_label(!s.zip, l("フォルダ", "Folder")).clicked() { s.zip = false; }
            if ui.selectable_label(s.zip, "zip").clicked() { s.zip = true; }
        });
        if v.seats > 1 {
            ui.horizontal(|ui| {
                ui.label(RichText::new(l("含める Seat", "Seats")).color(t.weak));
                if ui.selectable_label(!s.seat_only, l("すべての Seat", "All seats")).clicked() { s.seat_only = false; }
                let one = if v.japanese { format!("この PC の Seat だけ（{}）", v.seat) } else { format!("This PC's seat only ({})", v.seat) };
                if ui.selectable_label(s.seat_only, one).clicked() { s.seat_only = true; }
            });
        }
        ui.add_space(6.0);
        let height = (ui.available_height() - 110.0).max(80.0);
        egui::Frame::new().fill(t.well).corner_radius(t.radius).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::both().max_height(height).auto_shrink(false).show(ui, |ui| {
                egui::Grid::new("collect").num_columns(4).spacing([12.0, 6.0]).striped(true).show(ui, |ui| {
                    ui.label("");
                    for title in [l("ファイル", "File"), l("使う Seat", "Seats"), l("大きさ", "Size")] { ui.label(RichText::new(title).color(t.weak)); }
                    ui.end_row();
                    for it in &v.items {
                        let (mark, color) = if it.size.is_some() { ("\u{e182}", t.good) } else { ("\u{e4e0}", t.warn) };
                        ui.label(RichText::new(mark).family(egui::FontFamily::Name(crate::fonts::ICONS.into())).size(14.0).color(color));
                        let kind = if it.mask { l("（マスク）", " (mask)") } else { "" };
                        let missing = if it.size.is_none() { l("  見つからない", "  Missing") } else { "" };
                        ui.add(egui::Label::new(format!("{}{kind}{missing}", it.name())).extend()).on_hover_text(&it.path);
                        ui.label(RichText::new(if it.seats.is_empty() { "—".into() } else { it.seats.join(" · ") }).color(t.weak));
                        match it.size {
                            Some(b) => { ui.label(RichText::new(size_text(b)).monospace()); }
                            None => if ui.button(l("探す…", "Locate…")).clicked() { out.push(Ask::Locate(it.clone())); },
                        }
                        ui.end_row();
                    }
                });
            });
        });
        let found = v.items.iter().filter(|i| i.size.is_some()).count();
        let total: u64 = v.items.iter().filter_map(|i| i.size).sum();
        ui.label(RichText::new(if v.japanese { format!("合計 {}（{} 件中 {found} 件）", size_text(total), v.items.len()) }
            else { format!("Total {} ({found} of {})", size_text(total), v.items.len()) }).strong());
        let missing = v.items.len() - found;
        let note = if missing > 0 {
            RichText::new(if v.japanese { format!("{missing} 件見つかりません。このまま書き出すと、その映像・マスクは空になります。") }
                else { format!("{missing} not found. If you collect now, they will be empty.") }).color(t.warn)
        } else {
            RichText::new(l("中身: ショー（.syncshow）、movies、masks、report.txt。運んだ先では .syncshow を開いて Seat を選ぶだけです。",
                "Inside: the show (.syncshow), movies, masks, report.txt. On the other machine, open the .syncshow and choose the seat.")).color(t.weak)
        };
        ui.label(note.small());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.reveal, l("書き出したあとエクスプローラーで表示", "Show in Explorer afterwards"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let go = if v.busy { l("まとめています…", "Collecting…") } else { l("書き出す…", "Collect…") };
                if ui.add_enabled(!v.busy && found > 0, egui::Button::new(go)).clicked() { out.push(Ask::Go); }
                if ui.button(l("閉じる", "Close")).clicked() { out.push(Ask::Close); }
            });
        });
    });
}

impl App {
    /// Ctrl+Shift+E and the box button.
    pub fn show_collect(&mut self, el: &ActiveEventLoop) {
        self.want_collect = false;
        self.save_now();
        let Some(g) = &self.gpu else { return };
        if self.collect_window.is_none() {
            let title = format!("SyncPlayer — {}", self.tr("素材をまとめる", "Collect Files"));
            match ui::Control::new_window(el, g, &title, (760.0, 520.0), (600.0, 400.0)) {
                Ok(c) => self.collect_window = Some(c),
                Err(e) => return self.notify(e),
            }
        }
        let over = self.any_full();
        if let Some(c) = &mut self.collect_window { c.set_visible(true, over); }
    }

    fn collect_shown(&self) -> Shown {
        let doc = scoped(&self.doc, self.collecting.seat_only.then_some(self.seat_name.as_str()));
        Shown { items: items(&doc, &self.path), seats: self.seats.len(), seat: self.seat_name.clone(), busy: self.collecting.running.is_some(), japanese: self.prefs.japanese }
    }

    pub fn collect_event(&mut self, el: &ActiveEventLoop, ev: WindowEvent) {
        let (Some(c), Some(g)) = (&mut self.collect_window, &self.gpu) else { return };
        c.on_event(g, &ev);
        match ev {
            WindowEvent::CloseRequested => c.set_visible(false, false),
            WindowEvent::RedrawRequested => {
                let view = self.collect_shown();
                let mut state = std::mem::take(&mut self.collecting);
                let mut asked = vec![];
                if let (Some(c), Some(g)) = (&mut self.collect_window, &self.gpu) {
                    c.set_pace(false, false);
                    c.paint_ui(g, self.prefs.theme, |ui| { asked.clear(); draw(ui, &view, &mut state, &mut asked) });
                }
                self.collecting = state;
                for a in asked {
                    match a {
                        Ask::Close => if let Some(c) = &mut self.collect_window { c.set_visible(false, false) },
                        Ask::Locate(item) => self.locate_dialog(item),
                        Ask::Go => self.collect_dialog(),
                    }
                }
            }
            WindowEvent::ModifiersChanged(m) => (self.shift, self.ctrl) = (m.state().shift_key(), m.state().control_key()),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => self.key(el, &event.logical_key, event.repeat),
            _ => {}
        }
    }

    /// Called from the loop: a copy that has finished.
    pub fn poll_collect(&mut self) {
        let Some(rx) = &self.collecting.running else { return };
        use std::sync::mpsc::TryRecvError;
        let got = match rx.try_recv() { Ok(g) => g, Err(TryRecvError::Empty) => return, Err(TryRecvError::Disconnected) => Err("stopped".into()) };
        self.collecting.running = None;
        match got {
            Ok(d) => {
                let name = d.made.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let mut t = if self.prefs.japanese { format!("まとめました: {name}、{} 件", d.copied) } else { format!("Collected: {name}, {} files", d.copied) };
                if !d.missing.is_empty() {
                    t += &if self.prefs.japanese { format!("（見つからない {} 件は report.txt に）", d.missing.len()) } else { format!(" ({} not found: see report.txt)", d.missing.len()) };
                }
                self.notify(t);
                if let Some(c) = &mut self.collect_window { c.set_visible(false, false); }
                if self.collecting.reveal { show_in_explorer(&d.made); }
            }
            Err(e) => { let t = format!("{}: {e}", self.tr("まとめられませんでした", "Could not collect")); self.notify(t); }
        }
        self.next_status = 0.0;
    }

    /// The copy, off this thread, to the place chosen in the file dialog.
    pub fn start_collect(&mut self, to: PathBuf) {
        self.save_now();
        let (doc, show, here, zip) = (self.doc.clone(), self.path.clone(), self.seat_name.clone(), self.collecting.zip);
        let seat = self.collecting.seat_only.then(|| here.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        self.collecting.running = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(run(&doc, &show, seat.as_deref(), &here, &to, zip)); });
        let t = self.tr("素材をまとめています…", "Collecting files…");
        self.notify(t);
    }
}

fn show_in_explorer(path: &Path) {
    use std::os::windows::process::CommandExt;
    // explorer wants the path quoted inside the argument
    let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("win-player-collect-{tag}-{}", edit::new_id()));
        std::fs::create_dir_all(d.join("show")).unwrap();
        std::fs::create_dir_all(d.join("elsewhere")).unwrap();
        d
    }

    /// Two movies of one name from two places, a mask, a movie that is not there; two seats.
    fn sample(d: &Path) -> (Value, PathBuf) {
        std::fs::write(d.join("show/a.mp4"), b"one").unwrap();
        std::fs::write(d.join("elsewhere/A.mp4"), b"two!").unwrap();
        std::fs::write(d.join("show/m.png"), b"mask").unwrap();
        let other = d.join("elsewhere/A.mp4").to_string_lossy().replace('\\', "/");
        let doc = json!({ "version": 3, "id": "S", "loopClip": "c2", "future": 1, "clips": [ { "id": "c1", "path": "a.mp4" }, { "id": "c2", "path": other }, { "id": "c3", "path": "gone.mp4" } ],
            "seats": [ { "id": "x", "name": "A", "outputs": [ { "id": "o", "name": "Screen 1", "layers": [ { "id": "l", "clipID": "c1", "mask": "m.png" }, { "id": "g", "clipID": "c3" } ] } ] },
                       { "id": "y", "name": "B", "audioClip": "c2", "outputs": [ { "id": "p", "name": "Screen 1", "layers": [] } ] } ] });
        (doc, d.join("show/x.syncshow"))
    }

    #[test]
    fn a_folder_holds_the_show_and_its_files_with_paths_inside_it() {
        let d = folder("dir");
        let (doc, show) = sample(&d);
        let list = items(&doc, &show);
        assert_eq!(list.iter().map(|i| (i.name().to_string(), i.size, i.seats.join(""))).collect::<Vec<_>>(),
            [("a.mp4".to_string(), Some(3), "A".to_string()), ("A.mp4".into(), Some(4), "B".into()), ("gone.mp4".into(), None, "A".into()), ("m.png".into(), Some(4), "A".into())]);
        let to = d.join("まとめ");
        let done = run(&doc, &show, None, "A", &to, false).unwrap();
        assert_eq!((done.copied, done.missing.clone()), (3, vec!["gone.mp4".to_string()]));
        let written = edit::read(&to.join("まとめ.syncshow")).unwrap();
        assert_eq!(written["clips"][0]["path"], "movies/a.mp4");
        assert_eq!(written["clips"][1]["path"], "movies/A-2.mp4");
        assert_eq!(written["clips"][2]["path"], "gone.mp4");
        assert_eq!(written["seats"][0]["outputs"][0]["layers"][0]["mask"], "masks/m.png");
        assert_eq!(written["future"], 1);
        assert_eq!(std::fs::read(to.join("movies/A-2.mp4")).unwrap(), b"two!");
        assert!(std::fs::read_to_string(to.join("report.txt")).unwrap().contains("not found (1):\n  gone.mp4"));
        // a folder that is there is neither written into nor removed
        std::fs::write(to.join("keep.txt"), "mine").unwrap();
        assert!(run(&doc, &show, None, "A", &to, false).is_err());
        assert!(to.join("keep.txt").is_file());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn one_seat_only_takes_what_it_uses_and_a_zip_reads_back() {
        let d = folder("zip");
        let (doc, show) = sample(&d);
        let one = scoped(&doc, Some("B"));
        assert_eq!((one["seats"].as_array().unwrap().len(), one["clips"].as_array().unwrap().len(), one["loopClip"].as_str()), (1, 1, Some("c2")));
        assert!(scoped(&doc, Some("A")).get("loopClip").is_none());
        std::fs::write(d.join("out.zip"), "an older one").unwrap();
        let done = run(&doc, &show, Some("B"), "A", &d.join("out.zip"), true).unwrap();
        assert_eq!((done.made.clone(), done.copied), (d.join("out.zip"), 1));
        let mut z = zip::ZipArchive::new(std::fs::File::open(&done.made).unwrap()).unwrap();
        let mut names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
        names.sort();
        assert_eq!(names, ["out/movies/A.mp4", "out/out.syncshow", "out/report.txt"]);
        let mut text = String::new();
        std::io::Read::read_to_string(&mut z.by_name("out/out.syncshow").unwrap(), &mut text).unwrap();
        let written: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((written["clips"][0]["path"].as_str(), written["audioClip"].as_str()), (Some("movies/A.mp4"), Some("c2")));
        assert!(!d.join("out.zip.part").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
