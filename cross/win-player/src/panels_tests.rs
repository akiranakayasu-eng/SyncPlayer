//! The control window worked without a window: pointer and key events go straight to egui, the
//! widgets are found by the words they show, and what comes back is the list of actions
//! (回帰項目.md, item 3). Included by panels.rs as its test module.
use super::*;
use egui::{pos2, Event, Modifiers, PointerButton, Pos2, Rect, Shape};

pub struct Ui2 {
    ctx: egui::Context,
    pub view: View,
    pub prefs: Prefs,
    pub edit: Edit,
    time: f64,
    /// Held while the events are given.
    pub modifiers: Modifiers,
    /// The window's height (the right column scrolls: what is below it is not drawn).
    pub height: f32,
    pub width: f32,
    /// Everything asked for since `take`.
    asked: Vec<Action>,
    shapes: Vec<egui::epaint::ClippedShape>,
}

pub fn sample_view() -> View {
    let layer = |number, name: &str, length| LayerView { locked: false, folder: None, number, name: name.into(), clip: name.into(), named: false, visible: true, opacity: 1.0, length,
        pos: [0.0, 0.0], scale: 1.0, rotation: 0.0, crop: [0.0; 4], feather: 0.0, mask: None, mask_invert: false, mesh_points: 4, pinned: false, curved: false, mesh_fit_on: false, mesh_fit_trouble: false, mask_ok: true, cut: None, id: format!("l{number}"), clip_id: format!("c{number}") };
    let clip = |id: &str, name: &str, length| ClipView { folder: None, id: id.into(), name: name.into(), path: name.into(), length, broken: false, info: Some((640, 360, 30.0, false)), cuts: vec![], cut_uses: vec![] };
    View {
        seats: vec!["A".into(), "B".into()], seat_index: 1, headline: "headline".into(), tone: 0, is_master: true, can_switch_role: true, sync_live: false, others_seen: 0, seat_color: None,
        playing: false, position: 12.0, duration: 60.0, loop_together: true, loop_clip: None, loop_auto: true, preview: None, resting: false,
        outputs: vec![OutputView { folders: vec![], id: "o1".into(), name: "Screen 1".into(), layers: vec![layer(1, "bravo.mp4", 4.0), layer(2, "alpha.mp4", 10.0), layer(3, "charlie.mp4", 7.0)], blend: [0.0, 0.0, 0.0, 0.0, 2.2], display: 0, full: false, hidden: false }], screen: 0, displays: vec!["Display 1 (1920×1080)".into(), "Display 2 (1280×720)".into()],
        footage_folders: vec![], clips: vec![clip("c2", "alpha.mp4", 10.0), clip("c1", "bravo.mp4", 4.0), clip("c3", "charlie.mp4", 7.0)],
        status: vec![], busy: false, serial: 0, still: None, thumbs: Default::default(), cut_still: None, clip_live: None, replace_still: None, view_seat: None, editing: None, boxes: vec![], guides: (vec![], vec![]), cut_overlay: None, cut_path_on: false, audio_on: false, sounds: vec![sound("c1", "bravo.mp4", true), sound("c2", "alpha.mp4", false), sound("c3", "charlie.mp4", false)],
        pc_name: "PC".into(), version: "0".into(), show_name: "x.syncshow".into(), opens_at_login: false, recent: Default::default(), show_info: true, show_ident: false, hand: false, crop_on: false, crop_frame: None, pivot: None, labels: vec![], map: None, peers: vec![], chosen_box: Some([0.5, 0.5, 1.0, 1.0]), grid: false, show_labels: false, screen_px: 1920.0, checks: None, choose_seat: false,
        seat_rows: ["A", "B"].iter().enumerate().map(|(k, n)| crate::seats::SeatRow { id: format!("s{k}"), name: n.to_string(), summary: "1 screen".into(), who: vec![] }).collect(),
    }
}

impl Ui2 {
    pub fn new() -> Ui2 {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::fonts::definitions(crate::fonts::OFFSETS, crate::fonts::japanese_font()));
        crate::theme::apply(&ctx);
        let prefs = Prefs { japanese: false, preview_bg: 0, theme: 2, hide_left: false, hide_status: false, hide_right: false, left_tab: 0, right_tab: 0, prop_tab: 0, clip_height: 100.0, footage_icons: false, icon_size: 96.0, layer_thumbs: false, layer_thumb_size: 24.0, preview_grid: false, grid_percent: 10.0, snap_grid: true, snap_objects: true, guide_centre: false, guide_thirds: false, guide_safe: false, rulers: false, unit: 0, guides: Default::default(), bottom_tab: 0, seat_map_shown: false, clip_tab: 0, tab_order: String::new(), debug_wrap: true, seat_list: false, seat_tab: 0, seat_cols: [0.0; 7], duration_col: 0.0, peer_cols: [0.0; 4], rest_after: 10, skips: 0, exhibit_master: false, sync: false, hide_control: false, show_selection: true, learned: 0, info_hidden: false, info_on_full: false, folded: vec![], left_width: 250, status_height: 170, layout: String::new(), workspaces: String::new() };
        let mut u = Ui2 { ctx, view: sample_view(), prefs, edit: Edit::default(), time: 0.0, height: 720.0, width: 1360.0, modifiers: Modifiers::NONE, asked: vec![], shapes: vec![] };
        u.frame(vec![]);
        u.frame(vec![]);
        u
    }

    pub fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(self.width, self.height))), time: Some(self.time), events: [Event::ModifiersChanged(self.modifiers)].into_iter().chain(events).collect(), focused: true, ..Default::default() };
        let (view, prefs, edit) = (&self.view, &mut self.prefs, &mut self.edit);
        let mut out = vec![];
        let full = self.ctx.run_ui(raw, |ui| { out.clear(); draw(ui, view, prefs, edit, &mut out) });
        self.asked.extend(out);
        self.shapes = full.shapes;
    }

    /// The middles of the drawn circles with a radius in lo..=hi.
    pub fn circles(&self, lo: f32, hi: f32) -> Vec<Pos2> {
        fn walk(s: &Shape, lo: f32, hi: f32, out: &mut Vec<Pos2>) {
            match s {
                Shape::Circle(c) if c.radius >= lo && c.radius <= hi && c.stroke.color == egui::Color32::BLACK => out.push(c.center),
                Shape::Vec(v) => for s in v { walk(s, lo, hi, out) },
                _ => {}
            }
        }
        let mut out = vec![];
        for c in &self.shapes { walk(&c.shape, lo, hi, &mut out); }
        out
    }

    /// The middles of the drawn squares of this side.
    pub fn squares(&self, side: f32) -> Vec<Pos2> { self.squares_edged(side, egui::Color32::BLACK) }

    /// The centres of the squares `side` wide drawn with an edge of `edge`.
    pub fn squares_edged(&self, side: f32, edge: egui::Color32) -> Vec<Pos2> {
        fn walk(s: &Shape, side: f32, edge: egui::Color32, out: &mut Vec<Pos2>) {
            match s {
                Shape::Rect(r) if (r.rect.width() - side).abs() < 0.1 && (r.rect.height() - side).abs() < 0.1 && r.stroke.color == edge => out.push(r.rect.center()),
                Shape::Vec(v) => for s in v { walk(s, side, edge, out) },
                _ => {}
            }
        }
        let mut out = vec![];
        for c in &self.shapes { walk(&c.shape, side, edge, &mut out); }
        out
    }

    /// The first piece of text reading `word` is inside what is drawn (not cut off).
    pub fn uncut(&self, word: &str) -> bool {
        self.shapes.iter().any(|c| matches!(&c.shape, Shape::Text(t) if t.galley.text() == word && c.clip_rect.contains_rect(t.galley.rect.translate(t.pos.to_vec2()).shrink(1.0))))
    }

    /// The left edge of the first piece of text reading `word`.
    pub fn left_of(&self, word: &str) -> f32 {
        self.shapes.iter().find_map(|c| match &c.shape { Shape::Text(t) if t.galley.text() == word => Some(t.pos.x + t.galley.rect.left()), _ => None }).unwrap_or_else(|| panic!("'{word}' is not shown"))
    }

    pub fn take(&mut self) -> Vec<Action> { std::mem::take(&mut self.asked) }

    /// So that the next click is not taken as part of a double click.
    pub fn time_passes(&mut self) { self.time += 2.0; self.frame(vec![]); }

    /// The middles of every piece of text that reads exactly `word`, top to bottom.
    pub fn find_all(&self, word: &str) -> Vec<Pos2> {
        fn walk(s: &Shape, word: &str, out: &mut Vec<Pos2>) {
            match s {
                // a turned text (side tabs, Mac #452) has its middle turned about its corner too
                Shape::Text(t) if t.galley.text() == word => out.push(t.pos + egui::emath::Rot2::from_angle(t.angle) * t.galley.rect.center().to_vec2()),
                Shape::Vec(v) => for s in v { walk(s, word, out) },
                _ => {}
            }
        }
        let mut out = vec![];
        for c in &self.shapes { walk(&c.shape, word, &mut out); }
        out.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        out
    }

    /// The loop's menu caret: the one beside the time, under the sound source's.
    /// The loop menu's ▾: the one on the row of "Loop Together" nearest to it (Open Recent Show has one too).
    pub fn loop_menu(&self) -> Pos2 {
        let toggle = self.find("Loop Together");
        self.find_all(I_CARET_DOWN).into_iter().filter(|c| (c.y - toggle.y).abs() < 12.0)
            .min_by(|a, b| (a.x - toggle.x).abs().total_cmp(&(b.x - toggle.x).abs())).expect("the loop menu")
    }

    /// Every text drawn right of `x` (for a failing look-up's message).
    pub fn texts_right_of(&self, x: f32) -> Vec<String> {
        fn walk(s: &Shape, x: f32, out: &mut Vec<String>) {
            match s {
                Shape::Text(t) if t.pos.x + t.galley.rect.center().x > x => out.push(t.galley.text().to_string()),
                Shape::Vec(v) => for s in v { walk(s, x, out) },
                _ => {}
            }
        }
        let mut out = vec![];
        for c in &self.shapes { walk(&c.shape, x, &mut out); }
        out
    }

    pub fn find(&self, word: &str) -> Pos2 {
        *self.find_all(word).first().unwrap_or_else(|| panic!("'{word}' is not shown"))
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    pub fn right_click(&mut self, at: Pos2) {
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frame(vec![]);
        self.frame(vec![]);
    }

    pub fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Self::button(at, true)]);
        self.frame(vec![Self::button(at, false)]);
        self.frame(vec![]);
    }

    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![Self::button(from, true)]);
        for k in 1..=10 { self.frame(vec![Event::PointerMoved(from + (to - from) * (k as f32 / 10.0))]); }
        self.frame(vec![Self::button(to, false)]);
        self.frame(vec![]);
    }

    pub fn leave(&mut self) { self.frame(vec![Event::PointerGone]); self.frame(vec![]); }

    pub fn type_and_enter(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())]);
        let key = |pressed| Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        self.frame(vec![key(true)]);
        self.frame(vec![key(false)]);
    }
}

fn jumps(a: &[Action]) -> Vec<f64> { a.iter().filter_map(|a| if let Action::JumpTo(t) = a { Some(*t) } else { None }).collect() }
fn loops(a: &[Action]) -> Vec<f64> { a.iter().filter_map(|a| if let Action::SetLoop(t) = a { Some(*t) } else { None }).collect() }

#[test]
fn transport_buttons_ask_for_their_moves() {
    let mut u = Ui2::new();
    for (glyph, want) in [(I_SKIP_BACK, Action::Home), (I_BACK, Action::JumpBy(-5.0)), (I_PLAY, Action::TogglePlay), (I_FORWARD, Action::JumpBy(5.0))] {
        let at = u.find(glyph);
        u.click(at);
        assert_eq!(u.take(), vec![want.clone()], "{want:?}");
        // pressing the same one again works too
        u.click(at);
        assert_eq!(u.take(), vec![want]);
    }
}

#[test]
fn the_numbers_can_be_dragged_again_and_again() {
    let mut u = Ui2::new();
    for round in 0..3 {
        let at = u.find("0:12.0");
        u.drag(at, at + egui::vec2(60.0, 0.0));
        let j = jumps(&u.take());
        assert_eq!(j.len(), 1, "round {round}: one jump on release, got {j:?}");
        // 0.1 s a point; the first few points are slack
        assert!(j[0] > 16.0 && j[0] <= 18.05, "round {round}: {}", j[0]);
    }
    let at = u.find("1:00.0");
    u.drag(at, at - egui::vec2(200.0, 0.0));
    let l = loops(&u.take());
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0] > 39.0 && l[0] < 43.0, "{}", l[0]);
}

#[test]
fn a_number_drag_works_after_the_slider_a_click_and_the_pointer_leaving() {
    let mut u = Ui2::new();
    // the slider: from near its start to its middle
    let toggle = u.find("Loop Together");
    let menu = u.loop_menu();
    let (from, to) = (pos2(menu.x + 30.0, menu.y), pos2((menu.x + toggle.x) / 2.0, menu.y));
    u.drag(from, to);
    let first = u.take();
    assert!(!jumps(&first).is_empty(), "the slider jumps: {first:?}");
    let home = u.find(I_SKIP_BACK);
    u.click(home);
    assert_eq!(u.take(), vec![Action::Home]);
    u.leave();
    let at = u.find("0:12.0");
    u.drag(at, at + egui::vec2(60.0, 0.0));
    assert_eq!(jumps(&u.take()).len(), 1);
}

#[test]
fn typing_replaces_the_time_shown() {
    let mut u = Ui2::new();
    let at = u.find("0:12.0");
    u.click(at);
    u.take();
    u.frame(vec![]);
    u.type_and_enter("3000");
    assert_eq!(jumps(&u.take()), vec![30.0]);
    let at = u.find("1:00.0");
    u.click(at);
    u.take();
    u.frame(vec![]);
    u.type_and_enter("4500");
    assert_eq!(loops(&u.take()), vec![45.0]);
}

#[test]
fn loop_together_and_the_loop_menu() {
    let mut u = Ui2::new();
    let at = u.find("Loop Together");
    u.click(at);
    assert_eq!(u.take(), vec![Action::SetLoopTogether(false)]);
    let menu = u.loop_menu();
    u.click(menu);
    u.frame(vec![]);
    let item = u.find("charlie.mp4  0:07.0");
    u.click(item);
    assert_eq!(u.take(), vec![Action::LoopToClip(Some("c3".into()))]);
}

#[test]
fn screens_are_chosen_added_placed_and_deleted_with_two_presses() {
    let mut u = Ui2::new();
    (u.height, u.prefs.status_height) = (900.0, 420);
    u.ctx.memory_mut(|m| *m = Default::default());   // the panel takes the new height
    let mut two = u.view.outputs[0].clone();
    (two.id, two.name, two.display, two.full) = ("o2".into(), "Wall".into(), 1, true);
    two.layers.truncate(1);
    u.view.outputs.push(two);
    u.view.displays.truncate(2);
    u.time_passes();
    let wall = below(&u, "2  Wall");
    u.click(wall);
    assert!(u.take().contains(&Action::SelectScreen("o2".into())));
    // + under the Screens: both displays are taken, so the main one
    u.time_passes();
    let plus = screens_bar(&u, I_PLUS);
    u.click(plus);
    match u.take().as_slice() {
        [Action::Edit(Change::AddScreen { seat, id, name, display }), Action::SelectScreen(chosen)] => {
            assert_eq!((seat.as_str(), name.as_str(), *display, chosen == id), ("B", "Screen 3", 0, true));
        }
        other => panic!("{other:?}"),
    }
    u.time_passes();
    let minus = screens_bar(&u, I_MINUS);
    u.click(minus);
    assert!(edits(&u.take()).is_empty(), "it asks first");
    assert_eq!(answer(&mut u, "Delete"), vec![Change::RemoveScreen { screen: "o1".into() }]);
    u.time_passes();
    // no details pane under the list any more (Mac #412): the row's own mark and Display pulldown
    assert!(u.find_all("Fullscreen").is_empty(), "no Name/Display/Fullscreen pane (\"Name\" is also a list column)");
    // the rows' marks come after the heading band's (Mac #446): the first row's is o1's
    let marks = full_marks(&u);
    let full = marks[marks.len() - u.view.outputs.len()];
    u.click(full);
    assert_eq!(u.take(), vec![Action::ScreenFull("o1".into(), true)]);
    u.time_passes();
    // the rows' pulldowns sit at their right end, past where below() looks
    let chooser = u.find_all(&format!("Display 2 (1280×720)  {I_CARET_DOWN}")).into_iter().find(|p| p.y > 450.0).expect("Wall's Display pulldown");
    u.click(chooser);
    assert!(u.take().is_empty(), "the pulldown opens; the row is not chosen by it");
    u.frame(vec![]);
    let first = u.find_all("Display 1 (1920×1080)").into_iter().find(|p| p.y > chooser.y + 4.0).expect("the menu under the pulldown");
    u.click(first);
    assert_eq!(edits(&u.take()), vec![Change::ScreenDisplay { screen: "o2".into(), display: 0 }]);
}

/// Mac #209/#222: New Show (leftmost) and Clear Properties (eraser, after Collect) are in the top row only, each
/// asks first; Clear says it is every seat and screen, and Enter answers Cancel in both.
#[test]
fn new_show_and_clear_show_ask_first() {
    let mut u = Ui2::new();
    u.frame(vec![]);
    u.frame(vec![]);
    let new = u.find_all(I_NEW_SHOW);
    let open = u.find(I_OPEN);
    let clear = u.find_all(I_CLEAR_SHOW);
    let collect = u.find(I_PACKAGE);
    assert_eq!((new.len(), clear.len()), (1, 1), "only in the top row: {new:?} {clear:?}");
    assert!(new[0].x < open.x && clear[0].x > collect.x, "New Show leftmost, Clear right of Collect");
    for (at, then) in [(clear[0], Action::ClearShow), (new[0], Action::NewShow)] {
        u.edit.question = None;
        u.click(at);
        assert!(u.take().is_empty(), "nothing before the answer");
        let q = u.edit.question.as_ref().unwrap();
        assert_eq!(q.then, then);
        assert!(q.cancel_first, "Enter is Cancel");
    }
    let q = crate::settings::clear_show(&u.prefs);
    assert_eq!((q.title.as_str(), q.ok.as_str()), ("Clear every seat and screen?", "Clear All"));
    // Enter on the open question cancels it
    u.edit.question = Some(q);
    u.frame(vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    assert!(u.edit.question.is_none() && !u.take().contains(&Action::ClearShow), "Enter answered Cancel");
}

#[test]
fn the_box_button_asks_for_collect_files() {
    let mut u = Ui2::new();
    let at = u.find(I_PACKAGE);
    u.click(at);
    assert_eq!(u.take(), vec![Action::Collect]);
}

#[test]
fn the_seat_map_is_asked_for_in_setup() {
    let mut u = Ui2::new();
    u.prefs.right_tab = 1;
    u.time_passes();
    let at = u.find("Seat Map");
    u.click(at);
    assert_eq!(u.take(), vec![Action::SeatMap]);
}

fn sound(clip: &str, name: &str, on: bool) -> SoundView { SoundView { clip: clip.into(), name: name.into(), on, volume: 1.0, device: None, volume_r: None, device_r: None } }

/// The icons `glyph` under the preview, top first.
fn below_all(u: &Ui2, glyph: &str) -> Vec<Pos2> {
    let mut v: Vec<Pos2> = u.find_all(glyph).into_iter().filter(|p| p.x > 250.0 && p.x < 900.0 && p.y > 450.0).collect();
    v.sort_by(|a, b| a.y.total_cmp(&b.y));
    v
}

/// Akira 2026-12-07: sound comes only from Layers. The Audio tab lists each movie on the layers with its own
/// switch, volume and output; nothing is added, removed or chosen there.
#[test]
fn the_speaker_and_the_sounds_of_the_layers() {
    let mut u = Ui2::new();
    // the Audio tab under the preview, before Debug (Mac: Screens / Seat Map / Audio / Debug)
    let names: Vec<f32> = ["Screens", "Seat Map", "Audio", "Debug"].iter().map(|n| below(&u, n).x).collect();
    assert!(names.windows(2).all(|w| w[0] < w[1]), "{names:?}");
    u.prefs.bottom_tab = 3;
    u.time_passes();
    for n in ["bravo.mp4", "alpha.mp4", "charlie.mp4"] { below(&u, n); }
    // this PC's switch: the first speaker under the preview
    let mutes = below_all(&u, I_MUTE);
    u.click(mutes[0]);
    assert_eq!(u.take(), vec![Action::SetAudio(true)]);
    // a movie's own switch, on its row
    let alpha = below(&u, "alpha.mp4");
    let m = mutes.iter().copied().find(|p| (p.y - alpha.y).abs() < 8.0).expect("alpha's switch");
    u.click(m);
    assert_eq!(u.take(), vec![Action::Sound { clip: "c2".into(), on: Some(true), volume: None, device: None }]);
    u.view.audio_on = true;
    u.time_passes();
    let on = below_all(&u, I_SPEAKER);
    u.click(on[0]);
    assert_eq!(u.take(), vec![Action::SetAudio(false)]);
}

/// Mac #483 #484: beside a movie's volume, the link opens L and R as two sliders; beside its output, the speakers
/// send L and R to two outputs (the right starts on the left's device, or the system's output).
#[test]
fn a_sound_can_have_left_and_right_apart() {
    let mut u = Ui2::new();
    u.prefs.bottom_tab = 3;
    u.view.audio_on = true;
    u.time_passes();
    let bravo = below(&u, "bravo.mp4");
    let on_row = |u: &Ui2, glyph: &str| u.find_all(glyph).into_iter().find(|p| (p.y - bravo.y).abs() < 14.0).unwrap_or_else(|| panic!("no {glyph} on bravo's row"));
    let link = on_row(&u, I_LINK);
    u.click(link);
    assert_eq!(u.take(), vec![Action::SoundSides { clip: "c1".into(), volume_r: Some(Some(1.0)), device_r: None }]);
    let speakers = on_row(&u, I_SPEAKERS);
    u.click(speakers);
    assert_eq!(u.take(), vec![Action::SoundSides { clip: "c1".into(), volume_r: None, device_r: Some(Some("system-default".into())) }]);
    // apart: L and R twice (volume and output), the broken link joins them again
    u.view.sounds[0].volume_r = Some(0.5);
    u.view.sounds[0].device_r = Some("system-default".into());
    u.time_passes();
    let bravo = below(&u, "bravo.mp4");
    let count = |u: &Ui2, w: &str| u.find_all(w).into_iter().filter(|p| (p.y - bravo.y).abs() < 14.0).count();
    assert_eq!((count(&u, "L"), count(&u, "R")), (2, 2));
    let joined = u.find_all(I_LINK_BREAK).into_iter().find(|p| (p.y - bravo.y).abs() < 14.0).expect("the broken link");
    u.click(joined);
    assert_eq!(u.take(), vec![Action::SoundSides { clip: "c1".into(), volume_r: Some(None), device_r: None }]);
}

/// Mac #402: each Layers row has a speaker next to its eye, the same state as its movie's row in Audio.
#[test]
fn a_layer_speaker_is_its_movie_sound() {
    let mut u = Ui2::new();
    u.time_passes();
    // the Layers row: the one with an eye on it (Footage lists the movies too)
    let left = |u: &Ui2, word: &str| u.find_all(word).into_iter().find(|w| u.find_all(I_EYE).iter().any(|e| (e.y - w.y).abs() < 6.0 && e.x < w.x)).expect("a Layers row");
    let near = |u: &Ui2, glyph: &str, row: Pos2| u.find_all(glyph).into_iter().find(|p| (p.y - row.y).abs() < 6.0 && p.x < row.x).unwrap_or_else(|| panic!("no {glyph} on the row"));
    let alpha = left(&u, "alpha.mp4");
    let m = near(&u, I_MUTE, alpha);
    u.click(m);
    assert_eq!(u.take(), vec![Action::Sound { clip: "c2".into(), on: Some(true), volume: None, device: None }]);
    let bravo = left(&u, "bravo.mp4");
    let s = near(&u, I_SPEAKER, bravo);
    u.click(s);
    assert_eq!(u.take(), vec![Action::Sound { clip: "c1".into(), on: Some(false), volume: None, device: None }]);
    // the eye is still the eye
    let eye = near(&u, I_EYE, bravo);
    u.click(eye);
    assert!(matches!(u.take().as_slice(), [Action::Edit(Change::Visible { on: false, .. })]));
}

#[test]
fn a_follower_cannot_move_the_time() {
    let mut u = Ui2::new();
    u.view.is_master = false;
    u.frame(vec![]);
    let at = u.find("0:12.0");
    u.drag(at, at + egui::vec2(60.0, 0.0));
    let play = u.find(I_PLAY);
    u.click(play);
    assert!(u.take().is_empty());
}

/// Mac #210: Ctrl+C then Ctrl+V duplicates the layers picked in Layers (one step, the copies picked);
/// only after Layers was pressed last.
#[test]
fn ctrl_c_and_ctrl_v_duplicate_the_picked_layers() {
    let mut u = Ui2::new();
    u.frame(vec![]);
    u.frame(vec![]);
    // nothing pressed in Layers yet: nothing
    (u.edit.copy_wanted, u.edit.paste_wanted) = (true, true);
    u.frame(vec![]);
    assert!(edits(&u.take()).is_empty());
    let a = in_list(&u, "alpha.mp4");
    u.click(a);
    u.take();
    u.edit.copy_wanted = true;
    u.frame(vec![]);
    u.edit.paste_wanted = true;
    u.frame(vec![]);
    assert!(matches!(edits(&u.take()).as_slice(), [Change::DuplicateLayer { .. }]));
    // two picked: both, as one step (a fresh window: the copy above is not in this test's view)
    let mut u = Ui2::new();
    u.frame(vec![]);
    u.frame(vec![]);
    let a = in_list(&u, "alpha.mp4");
    u.click(a);
    let b = in_list(&u, "bravo.mp4");
    u.modifiers = Modifiers::COMMAND;
    u.click(b);
    u.modifiers = Modifiers::NONE;
    u.take();
    u.edit.copy_wanted = true;
    u.frame(vec![]);
    u.edit.paste_wanted = true;
    u.frame(vec![]);
    let done = edits(&u.take());
    assert!(matches!(done.as_slice(), [Change::DuplicateLayers { pairs }] if pairs.len() == 2), "{done:?}");
}

/// The names in the Layers list, top to bottom (the rows left of the preview).
fn layer_names(u: &Ui2) -> Vec<&'static str> {
    let mut found: Vec<(f32, &'static str)> = ["alpha.mp4", "bravo.mp4", "charlie.mp4"].into_iter()
        .map(|n| (u.find_all(n).into_iter().filter(|p| p.x < 250.0).map(|p| p.y).next().unwrap_or_else(|| panic!("{n} is not in the list")), n)).collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|x| x.1).collect()
}

#[test]
fn a_column_header_sorts_only_what_the_list_shows() {
    // Footage: its headings sort the view, and nothing is asked of the player
    let mut u = Ui2::new();
    u.prefs.left_tab = 1;
    u.frame(vec![]);
    u.frame(vec![]);
    assert_eq!(layer_names(&u), ["alpha.mp4", "bravo.mp4", "charlie.mp4"]);
    let name = u.find("Name");
    u.click(name);
    let up = u.find(&format!("Name {I_CARET_UP}"));
    u.click(up);
    assert_eq!(layer_names(&u), ["charlie.mp4", "bravo.mp4", "alpha.mp4"]);
    let length = u.find("Duration");
    u.click(length);
    assert_eq!(layer_names(&u), ["bravo.mp4", "charlie.mp4", "alpha.mp4"]);
    assert!(u.take().is_empty());
    // another show: its own order again
    u.view.serial = 1;
    u.frame(vec![]);
    u.frame(vec![]);
    assert_eq!(layer_names(&u), ["alpha.mp4", "bravo.mp4", "charlie.mp4"]);
    // Layers: front first, whatever heading is pressed
    let mut u = Ui2::new();
    for head in ["Name", "Duration"] {
        let at = u.find(head);
        u.click(at);
        u.frame(vec![]);
        assert_eq!(layer_names(&u), ["bravo.mp4", "alpha.mp4", "charlie.mp4"], "{head}");
    }
}
#[test]
fn choosing_a_row_opens_its_details_with_the_preview_player() {
    let mut u = Ui2::new();
    // the front layer is chosen at first
    assert_eq!(u.edit.details_of(&u.view, &u.prefs).map(|c| c.name.clone()).as_deref(), Some("bravo.mp4"));
    let row = u.find_all("alpha.mp4").into_iter().find(|p| p.x < 250.0).unwrap();
    u.click(row);
    assert_eq!(u.edit.chosen_layer(&u.view).map(|l| l.name.clone()).as_deref(), Some("alpha.mp4"));
    u.frame(vec![]);
    // Mac #380: no size slider; play, seek, "now / length", sound and folder in one row
    assert!(u.find_all("Size").is_empty(), "the size slider is gone");
    let clock = u.find("0:00.0 / 0:10.0");
    let play = u.find_all(I_PLAY).into_iter().find(|p| p.x < 250.0 && (p.y - clock.y).abs() < 6.0).expect("a play button beside the clock");
    let folder = u.find_all(I_FOLDER).into_iter().find(|p| (p.y - clock.y).abs() < 6.0).expect("the folder in the same row");
    let mute = u.find_all(I_MUTE).into_iter().find(|p| (p.y - clock.y).abs() < 6.0).expect("the sound switch in the same row, off at first");
    assert!(play.x < clock.x && clock.x < mute.x && mute.x < folder.x, "play, seek, clock, sound, folder");
    u.take();
    u.click(play);
    assert!(u.edit.clip_play.playing, "the preview plays");
    for _ in 0..20 { u.frame(vec![]); }
    assert!(u.edit.clip_play.at > 0.5, "its own time moves on: {}", u.edit.clip_play.at);
    assert!(!u.take().iter().any(|a| matches!(a, Action::PreviewSound(_) | Action::TogglePlay)), "silent, and the show's time does not move");
    // the sound switched on follows the player
    u.click(mute);
    assert!(u.edit.clip_play.sound);
    assert!(u.take().iter().any(|a| matches!(a, Action::PreviewSound(Some((c, at, true))) if c == "c2" && *at > 0.5)), "the sound is told where the player is");
    // the folder reveals the source
    u.click(folder);
    assert!(u.take().iter().any(|a| matches!(a, Action::Reveal(c) if c == "c2")));
}

#[test]
fn the_line_under_the_preview_sets_its_height() {
    let mut u = Ui2::new();
    u.frame(vec![]);
    let clock = u.find("0:00.0 / 0:04.0");
    // the line is just under the controls row
    let line = egui::pos2(120.0, clock.y + 13.0);
    u.drag(line, line + egui::vec2(0.0, 60.0));
    assert!((u.prefs.clip_height - 160.0).abs() < 2.0, "dragged 60 down: {}", u.prefs.clip_height);
    u.time_passes();
    let clock = u.find("0:00.0 / 0:04.0");
    let line = egui::pos2(120.0, clock.y + 13.0);
    u.frame(vec![Event::PointerMoved(line)]);
    u.frame(vec![Ui2::button(line, true)]);
    u.frame(vec![Ui2::button(line, false)]);
    u.frame(vec![Ui2::button(line, true)]);
    u.frame(vec![Ui2::button(line, false)]);
    assert_eq!(u.prefs.clip_height, CLIP_H_AUTO, "a double-click: back to 100");
}

#[test]
fn the_preview_player_pauses_at_the_end_and_starts_again() {
    let mut cp = ClipPlay::default();
    assert_eq!(ClipPlay::clock(0.0), "0:00.0");
    assert_eq!(ClipPlay::clock(75.25), "1:15.2");
    cp.toggle(4.0);
    cp.step(10.0, 4.0);
    cp.step(13.0, 4.0);
    assert!(cp.playing && (cp.at - 3.0).abs() < 1e-9);
    cp.step(15.0, 4.0);
    assert!(!cp.playing && cp.at == 4.0, "paused at the end");
    cp.toggle(4.0);
    assert!(cp.playing && cp.at == 0.0, "from the end it starts again");
}
/// Presses the question's button (in the middle of the window) and gives the changes asked for.
fn answer(u: &mut Ui2, button: &str) -> Vec<Change> {
    u.time_passes();
    let at = u.find_all(button).into_iter().find(|p| p.x > 300.0 && p.x < 960.0).unwrap_or_else(|| panic!("no '{button}' in a question"));
    u.click(at);
    edits(&u.take())
}

#[test]
fn a_question_can_be_cancelled_or_turned_off() {
    let mut u = Ui2::new();
    let minus = layers_bar(&u, I_MINUS);
    u.click(minus);
    u.take();
    assert!(answer(&mut u, "Cancel").is_empty());
    assert!(u.edit.question.is_none());
    u.time_passes();
    let minus = layers_bar(&u, I_MINUS);
    u.click(minus);
    u.time_passes();
    let never = u.find("Don't ask again");
    u.click(never);
    u.time_passes();
    let ok = u.find_all("Delete").into_iter().find(|p| p.x > 300.0 && p.x < 960.0).unwrap();
    u.click(ok);
    let asked = u.take();
    assert!(asked.contains(&Action::DontAsk(ConfirmKind::Layer)), "{asked:?}");
    assert_eq!(edits(&asked).len(), 1);
    // turned off: no question
    ConfirmKind::Layer.set_asked(&mut u.prefs, false);
    u.time_passes();
    let minus = layers_bar(&u, I_MINUS);
    u.click(minus);
    assert_eq!(edits(&u.take()).len(), 1);
}

#[test]
fn the_guide_and_the_check_ask_for_their_things() {
    let mut u = Ui2::new();
    u.height = 1600.0;
    u.prefs.right_tab = 2;
    u.time_passes();
    for (words, want) in [("Open the Practice Show", Action::OpenPractice), ("Clear ✓ Marks", Action::ForgetDone)] {
        u.time_passes();
        let at = u.find(words);
        u.click(at);
        assert_eq!(u.take(), vec![want]);
    }
    u.prefs.right_tab = 1;
    u.time_passes();
    let at = u.find("Check");
    u.click(at);
    assert_eq!(u.take(), vec![Action::Check]);
    u.view.checks = Some(crate::guide::check(&Default::default(), false));
    u.time_passes();
    assert!(!u.find_all("The show is saved").is_empty());
}

fn double(u: &mut Ui2, at: Pos2) {
    u.frame(vec![Event::PointerMoved(at)]);
    for _ in 0..2 { u.frame(vec![Ui2::button(at, true)]); u.frame(vec![Ui2::button(at, false)]); }
    u.frame(vec![]);
    u.frame(vec![]);
}

/// The Seat Map as the tab under the preview, this PC in seat B, listed (A and B).
fn open_seats(master: bool) -> Ui2 {
    use crate::seatmap::{MapView, SeatInfo};
    let mut u = Ui2::new();
    u.height = 900.0;
    (u.prefs.bottom_tab, u.prefs.status_height, u.prefs.seat_list) = (1, 480, true);
    let seats: Vec<SeatInfo> = ["A", "B"].iter().enumerate().map(|(k, n)| SeatInfo { id: format!("s{k}"), name: n.to_string(), screens: vec!["Screen 1".into()], layers: 1, color: None }).collect();
    u.view.map = Some(MapView { seats, machines: vec![], is_master: master, own: "B".into(), shown: "B".into(), listed: false, japanese: false, status: vec![] });
    u.time_passes();
    u.time_passes();
    u
}

/// Seat A's row in the list: its name, in the middle column of the window.
fn seat_a(u: &Ui2) -> Pos2 {
    *u.find_all("A").iter().filter(|p| p.y > 300.0 && p.x > 250.0 && p.x < 980.0).next().expect("seat A's row")
}

#[test]
fn seats_are_added_renamed_switched_and_deleted_in_the_seat_map() {
    let mut u = open_seats(true);
    let add = *u.find_all(&format!("{} Seat", "\u{e3d4}")).first().expect("the + Seat button");
    u.click(add);
    assert!(matches!(edits(&u.take()).as_slice(), [Change::AddSeat { .. }]));
    // the right-click menu of seat A: switching asks first
    u.time_passes();
    let a = seat_a(&u);
    u.frame(vec![Event::PointerMoved(a)]);
    u.frame(vec![Event::PointerButton { pos: a, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE }]);
    u.frame(vec![Event::PointerButton { pos: a, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE }]);
    u.time_passes();
    let switch = u.find("Make This PC This Seat");
    u.click(switch);
    assert!(u.take().is_empty(), "it asks first");
    u.time_passes();
    let ok = u.find("Switch");
    u.click(ok);
    assert_eq!(u.take(), vec![Action::SwitchSeat("A".into())]);
    // double click renames
    u.time_passes();
    let a = seat_a(&u);
    double(&mut u, a);
    u.take();
    u.frame(vec![]);
    u.type_and_enter("Wall");
    u.frame(vec![]);
    assert_eq!(edits(&u.take()), vec![Change::RenameSeat { seat: "s0".into(), name: "Wall".into() }]);
}

#[test]
fn a_follower_sees_why_it_cannot_edit_seats_and_can_become_master() {
    let mut u = open_seats(false);
    let add = *u.find_all(&format!("{} Seat", "\u{e3d4}")).first().expect("the button stays, to be found");
    u.click(add);
    assert!(u.take().is_empty(), "it does nothing on a follower");
    u.time_passes();
    let become_master = u.find(&format!("{} Make master", "\u{e614}"));
    u.click(become_master);
    assert_eq!(u.take(), vec![Action::SetMaster(true)]);
}


#[test]
fn rows_are_picked_with_ctrl_and_shift_and_go_together() {
    let mut u = Ui2::new();
    // the list, front first: bravo (l1), alpha (l2), charlie (l3)
    let first = in_list(&u, "bravo.mp4");
    u.click(first);
    u.take();
    u.modifiers = Modifiers::SHIFT;
    u.time_passes();
    let third = in_list(&u, "charlie.mp4");
    u.click(third);
    u.modifiers = Modifiers::COMMAND;
    u.time_passes();
    let second = in_list(&u, "alpha.mp4");
    u.click(second);
    u.modifiers = Modifiers::NONE;
    u.take();
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert_eq!(answer(&mut u, "Delete"), vec![Change::RemoveLayers { layers: vec!["l1".into(), "l3".into()] }]);
}

#[test]
fn arrows_walk_the_list_pressed_last_until_a_press_elsewhere() {
    let mut u = Ui2::new();
    assert!(!u.edit.list_takes_arrows());
    let first = in_list(&u, "bravo.mp4");
    u.click(first);
    assert!(u.edit.list_takes_arrows());
    u.edit.arrow_step = 1;
    u.frame(vec![]);
    assert_eq!(u.edit.chosen_layer(&u.view).map(|l| l.id.clone()).as_deref(), Some("l2"));
    u.edit.arrow_step = 5;
    u.frame(vec![]);
    assert_eq!(u.edit.chosen_layer(&u.view).map(|l| l.id.clone()).as_deref(), Some("l3"));
    u.time_passes();
    u.click(pos2(640.0, 300.0));
    assert!(!u.edit.list_takes_arrows(), "a press on the preview takes them back");
}

#[test]
fn the_preview_zooms_pans_picks_and_has_its_bar() {
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::User(1), [960.0, 540.0]));
    u.time_passes();
    assert!(!u.find_all(&format!("Fit  {I_CARET_DOWN}")).is_empty());
    // a press on the picture picks (the middle of the preview area)
    let middle = pos2(640.0, 300.0);
    u.click(middle);
    match u.take().as_slice() { [Action::PickLayer(x, y)] => assert!((*x - 0.5).abs() < 0.1 && (*y - 0.5).abs() < 0.25, "{x} {y}"), other => panic!("{other:?}") }
    // the wheel zooms, a drag moves and picks nothing
    u.time_passes();
    u.frame(vec![Event::PointerMoved(middle)]);
    u.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, 1.0), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }]);
    u.frame(vec![]);
    let zoomed = u.edit.zoom.level.expect("zoomed in");
    assert!(zoomed > 0.2, "{zoomed}");
    // without the hand tool a plain drag does not move the picture; with it, it does
    u.drag(middle, middle + egui::vec2(60.0, 20.0));
    // (it drags the layer instead: PR #34)
    assert!(u.take().iter().all(|a| matches!(a, Action::PressLayer(..) | Action::DragLayer(..) | Action::ReleaseLayer)));
    assert!(u.edit.zoom.pan.x < 1.0, "{:?}", u.edit.zoom.pan);
    u.view.hand = true;
    u.frame(vec![]);
    u.drag(middle, middle + egui::vec2(60.0, 20.0));
    assert!(u.take().is_empty());
    assert!(u.edit.zoom.pan.x > 40.0, "{:?}", u.edit.zoom.pan);
    // Shift+Z fits the chosen layer; the fit button goes back
    u.edit.fit_layer = true;
    u.frame(vec![]);
    assert!(u.edit.zoom.level.unwrap() > zoomed);
    let fit = u.find("\u{e0a2}");
    u.click(fit);
    assert_eq!(u.edit.zoom, Zoom::default());
    for (glyph, want) in [("\u{e296}", Action::ToggleGrid), ("\u{e478}", Action::ShowLabels(true))] {
        u.time_passes();
        let at = u.find(glyph);
        u.click(at);
        assert_eq!(u.take(), vec![want]);
    }
}

#[test]
fn a_heading_has_a_help_mark_under_the_pointer_and_folding_is_kept() {
    let mut u = Ui2::new();
    assert!(u.find_all("\u{e3e8}").is_empty(), "only under the pointer");
    let layers = u.find_all("Layers").into_iter().filter(|p| p.x < 250.0).nth(1).expect("the Layers heading");
    u.frame(vec![Event::PointerMoved(layers)]);
    u.frame(vec![]);
    let mark = u.find("\u{e3e8}");
    u.click(mark);
    assert_eq!(u.take(), vec![Action::OpenUrl("https://lecture.nakayasu.com/syncplayer/#layers")]);
    assert!(u.prefs.folded.is_empty(), "the mark does not fold the section");
    u.time_passes();
    u.click(layers);
    assert_eq!(u.prefs.folded, vec!["layers".to_string()]);
    // a window opened later starts as it was left
    let mut again = Ui2::new();
    again.prefs.folded = u.prefs.folded.clone();
    again.edit = Edit::default();
    again.frame(vec![]);
    again.frame(vec![]);
    assert!(again.find_all(I_COPY).into_iter().all(|p| p.x > 250.0), "the Layers buttons are folded away");
}

#[test]
fn setup_shows_the_machines_a_master_hears() {
    let mut u = Ui2::new();
    u.height = 1600.0;
    u.prefs.right_tab = 1;
    u.time_passes();
    assert!(u.find_all("MacBook Air").is_empty());
    u.view.peers = vec![crate::seatmap::PeerRow { name: "MacBook Air".into(), seat: Some("B".into()), clash: true, err: Some(0.4), note: "OK".into(), bad: false }];
    u.time_passes();
    for words in ["MacBook Air", "⚠ B", "0.4 ms", "OK"] { assert!(!u.find_all(words).is_empty(), "{words}"); }
}

/// A kept size must come back as it was, or the column would creep with every start.
#[test]
fn kept_sizes_do_not_creep() {
    let mut u = Ui2::new();
    for (wide, high) in [(250u16, 170u16), (320, 240)] {
        u.ctx = egui::Context::default();
        u.ctx.set_fonts(crate::fonts::definitions(crate::fonts::OFFSETS, crate::fonts::japanese_font()));
        crate::theme::apply(&u.ctx);
        (u.prefs.left_width, u.prefs.status_height) = (wide, high);
        for _ in 0..8 { u.frame(vec![]); }
        assert_eq!((u.prefs.left_width, u.prefs.status_height), (wide, high));
    }
}

/// The places of a property row's ↺ marks in the right column, top to bottom.
fn resets(u: &Ui2) -> Vec<Pos2> { u.find_all(I_RESET).into_iter().filter(|p| p.x > 900.0).collect() }

#[test]
fn a_property_goes_back_by_its_mark_or_a_double_click_on_its_name() {
    let mut u = Ui2::new();
    u.height = 2000.0;
    {
        let l = &mut u.view.outputs[0].layers[0];
        (l.scale, l.rotation, l.opacity) = (1.5, 30.0, 0.4);
    }
    u.time_passes();
    // marks of rows at their first value do nothing; scale's goes back to 100 %
    let marks = resets(&u);
    // opacity, position x and y, then scale
    u.click(marks[3]);
    assert_eq!(edits(&u.take()), vec![Change::Number { layer: "l1".into(), field: Field::Scale, value: 1.0 }]);
    u.time_passes();
    u.click(marks[1]);
    assert!(edits(&u.take()).is_empty(), "already at its first value");
    u.time_passes();
    let name = *u.find_all("Rotation").iter().find(|p| p.x > 900.0).expect("the rotation's name");
    double(&mut u, name);
    assert_eq!(edits(&u.take()), vec![Change::Number { layer: "l1".into(), field: Field::Rotation, value: 0.0 }]);
    u.time_passes();
    let all = u.find("Reset Transform (0)");
    u.click(all);
    assert_eq!(edits(&u.take()), vec![Change::ResetTransform { layer: "l1".into() }]);
    u.time_passes();
    let grid = u.find("Grid (G)");
    u.click(grid);
    assert_eq!(u.take(), vec![Action::ToggleGrid]);
}

#[test]
fn a_value_beyond_a_slider_is_left_alone_and_a_broken_mask_is_said() {
    let mut u = Ui2::new();
    u.height = 2000.0;
    {
        let l = &mut u.view.outputs[0].layers[0];
        (l.scale, l.rotation, l.mask, l.mask_ok) = (9.0, 400.0, Some("gone.png".into()), false);
    }
    for _ in 0..5 { u.frame(vec![]); }
    assert!(edits(&u.take()).is_empty(), "showing it changes nothing");
    assert!(!u.find_all("gone.png (missing or unreadable)").is_empty());
    assert!(!u.find_all("Mask ⚠").is_empty());
    u.view.outputs[0].layers.clear();
    u.time_passes();
    assert!(!u.find_all("Select a layer at the left to adjust its transform, crop, mask and corner pin here").is_empty());
}

#[test]
fn which_seat_is_asked_when_the_show_has_several_and_none_is_chosen() {
    let mut u = Ui2::new();
    u.view.choose_seat = true;
    u.time_passes();
    u.frame(vec![]);
    let use_b = u.find("Use B");
    u.click(use_b);
    assert_eq!(u.take(), vec![Action::ChoseSeat(Some("B".into()))]);
    u.time_passes();
    let later = u.find("Later (use the first seat)");
    u.click(later);
    assert_eq!(u.take(), vec![Action::ChoseSeat(None)]);
}

#[test]
fn delete_takes_the_row_pressed_last() {
    let mut u = Ui2::new();
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert!(u.take().is_empty() && u.edit.question.is_none(), "nothing pressed yet");
    let row = in_list(&u, "alpha.mp4");
    u.click(row);
    u.take();
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert_eq!(answer(&mut u, "Delete"), vec![Change::RemoveLayer { layer: "l2".into() }]);
}

/// The show as it is after that layer is gone.
fn gone(u: &mut Ui2, id: &str) {
    u.view.outputs[0].layers.retain(|l| l.id != id);
    for (k, l) in u.view.outputs[0].layers.iter_mut().enumerate() { l.number = k + 1; }
    u.time_passes();
}

/// Mac #119: the row chosen by itself after a delete takes the next Delete and ↑ ↓ without a press.
#[test]
fn delete_goes_on_with_the_row_chosen_after_a_delete() {
    let mut u = Ui2::new();
    let row = in_list(&u, "alpha.mp4");
    u.click(row);
    u.take();
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert_eq!(answer(&mut u, "Delete"), vec![Change::RemoveLayer { layer: "l2".into() }]);
    gone(&mut u, "l2");
    assert!(u.edit.list_takes_arrows(), "↑ ↓ are still the list's");
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert_eq!(answer(&mut u, "Delete"), vec![Change::RemoveLayer { layer: "l1".into() }]);
    gone(&mut u, "l1");
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert_eq!(answer(&mut u, "Delete"), vec![Change::RemoveLayer { layer: "l3".into() }]);
    // none left: Delete asks nothing
    gone(&mut u, "l3");
    u.take();
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert!(u.take().is_empty() && u.edit.question.is_none());
}

#[test]
fn a_cancelled_delete_keeps_the_row_and_a_delete_by_button_arms_the_list() {
    let mut u = Ui2::new();
    let row = in_list(&u, "alpha.mp4");
    u.click(row);
    u.take();
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert!(answer(&mut u, "Cancel").is_empty());
    assert_eq!(u.edit.chosen_layer(&u.view).map(|l| l.id.clone()).as_deref(), Some("l2"), "still chosen");
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert_eq!(answer(&mut u, "Delete"), vec![Change::RemoveLayer { layer: "l2".into() }]);
    // the − button, with the preview pressed last: the list takes Delete afterwards
    gone(&mut u, "l2");
    u.click(pos2(640.0, 300.0));
    assert!(!u.edit.list_takes_arrows());
    u.time_passes();
    let minus = layers_bar(&u, I_MINUS);
    u.click(minus);
    u.take();
    assert_eq!(answer(&mut u, "Delete").len(), 1);
    assert!(u.edit.list_takes_arrows());
    // not asked: the same
    ConfirmKind::Layer.set_asked(&mut u.prefs, false);
    gone(&mut u, "l1");
    u.click(pos2(640.0, 300.0));
    u.take();
    u.time_passes();
    let minus = layers_bar(&u, I_MINUS);
    u.click(minus);
    assert_eq!(edits(&u.take()), vec![Change::RemoveLayer { layer: "l3".into() }]);
    assert!(u.edit.list_takes_arrows());
}

#[test]
fn the_footage_list_keeps_the_keys_after_a_delete() {
    let mut u = Ui2::new();
    u.prefs.left_tab = 1;
    u.time_passes();
    let row = in_list(&u, "alpha.mp4");
    u.click(row);
    u.take();
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert_eq!(answer(&mut u, "Remove"), vec![Change::RemoveClip { clip: "c2".into() }]);
    u.view.clips.retain(|c| c.id != "c2");
    u.time_passes();
    assert!(u.edit.list_takes_arrows());
    // no footage row is chosen by itself (as on the Mac): Delete takes nothing
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert!(u.take().is_empty() && u.edit.question.is_none());
}

/// Mac #146: every eye of Layers stands in one column, in a folder or not, the folder's own too.
#[test]
fn the_eyes_stand_in_one_column() {
    let u = with_a_folder();
    let eyes: Vec<_> = u.find_all(I_EYE).into_iter().chain(u.find_all(I_EYE_OFF)).filter(|p| p.x < 250.0).collect();
    assert!(eyes.len() >= 4, "{eyes:?}");
    for p in &eyes { assert!((p.x - eyes[0].x).abs() < 1.0, "{eyes:?}"); }
    // and the eye comes before the name: a layer in the folder has its name further right than one outside
    let (inner, outer) = (in_list(&u, "alpha.mp4"), in_list(&u, "bravo.mp4"));
    assert!(inner.x > outer.x + 8.0, "{inner:?} {outer:?}");
}

/// Mac #140: Layers shows no # column and no numbers; the rows stay front first.
#[test]
fn layers_show_no_number_column() {
    let mut u = Ui2::new();
    assert!(u.find_all("#").is_empty(), "no # heading");
    for name in ["bravo.mp4", "alpha.mp4", "charlie.mp4"] {
        let y = in_list(&u, name).y;
        for n in ["1", "2", "3"] { assert!(!u.find_all(n).into_iter().any(|p| p.x < 60.0 && (p.y - y).abs() < 6.0), "{n} beside {name}"); }
    }
    assert_eq!(layer_names(&u), ["bravo.mp4", "alpha.mp4", "charlie.mp4"]);
    // the whole row chooses, the place where the number was too (between the eye and the name)
    u.time_passes();
    let row = in_list(&u, "alpha.mp4");
    // past the eye, the speaker (Mac #402) and the lock (Mac #389), which have presses of their own
    let lock = u.find_all(I_LOCK_OPEN).into_iter().find(|p| p.x < 250.0 && (p.y - row.y).abs() < 6.0).expect("the lock");
    u.click(pos2(lock.x + 12.0, row.y));
    u.time_passes();
    assert_eq!(u.edit.chosen_layer(&u.view).map(|l| l.id.clone()).as_deref(), Some("l2"));
}

/// The clips of the layers asked for, and whether the last one is the chosen layer.
fn added(u: &Ui2, asked: &[Change]) -> (Vec<String>, bool) {
    match asked {
        [Change::AddLayers { screen, layers, at: None }] => {
            assert_eq!(screen, "o1");
            (layers.iter().map(|l| l.0.clone()).collect(), layers.last().is_some_and(|l| u.edit.chosen_id() == Some(l.1.as_str())))
        }
        other => panic!("{other:?}"),
    }
}

/// Mac #122: a clip, or every picked one, as new layers from the Footage menu; + takes the chosen clip.
#[test]
fn footage_becomes_new_layers() {
    let mut u = Ui2::new();
    u.prefs.left_tab = 1;
    u.time_passes();
    let at = in_list(&u, "bravo.mp4");
    u.right_click(at);
    u.take();
    let item = u.find("Add as New Layer");
    u.click(item);
    let asked = u.take();
    assert_eq!(added(&u, &edits(&asked)), (vec!["c1".into()], true));
    assert!(!asked.iter().any(|a| matches!(a, Action::Notice(_))), "one layer says nothing");
    // two picked: made in the list's order, so the last of the list is in front and chosen
    u.time_passes();
    let first = in_list(&u, "charlie.mp4");
    u.click(first);
    u.modifiers = Modifiers::COMMAND;
    u.time_passes();
    let second = in_list(&u, "alpha.mp4");
    u.click(second);
    u.modifiers = Modifiers::NONE;
    u.time_passes();
    u.take();
    u.right_click(second);
    u.take();
    assert!(u.find_all("Add as New Layer").is_empty());
    let item = u.find("Add 2 Clips as New Layers");
    u.click(item);
    let asked = u.take();
    assert_eq!(added(&u, &edits(&asked)), (vec!["c2".into(), "c3".into()], true), "{asked:?}");
    assert!(asked.contains(&Action::Notice("Added 2 layers".into())), "{asked:?}");
    // the + of Layers takes the clip chosen in Footage
    u.time_passes();
    let row = in_list(&u, "charlie.mp4");
    u.click(row);
    u.prefs.left_tab = 0;
    u.time_passes();
    u.take();
    let plus = layers_bar(&u, I_PLUS);
    u.click(plus);
    match edits(&u.take()).as_slice() {
        [Change::AddLayer { clip, .. }] => assert_eq!(clip, "c3"),
        other => panic!("{other:?}"),
    }
}

/// Mac #128 / #140: no numbers beside the folders either, and the followed Duration has the loop mark.
#[test]
fn the_number_column_follows_the_folders_and_the_loop_is_marked() {
    let mut u = with_a_folder();
    let beside = |u: &Ui2, n: &str, name: &str| u.find_all(n).into_iter().any(|p| p.x < 50.0 + 20.0 && (p.y - in_list(u, name).y).abs() < 6.0);
    for (n, name) in [("1", "bravo.mp4"), ("2", "Group"), ("2.1", "alpha.mp4"), ("2.2", "charlie.mp4")] { assert!(!beside(&u, n, name), "{n} {name}"); }
    // the loop mark stands in the row of the clip the loop follows, the chosen row too
    assert!(u.find_all(I_REPEAT).iter().all(|p| p.x > 250.0));
    u.view.loop_clip = Some("c1".into());
    u.time_passes();
    assert!(u.find_all(I_REPEAT).iter().any(|p| p.x < 250.0 && (p.y - in_list(&u, "bravo.mp4").y).abs() < 6.0));
}

#[test]
fn setup_has_the_exhibition_switches() {
    let mut u = Ui2::new();
    u.height = 1600.0;
    u.prefs.right_tab = 1;
    u.time_passes();
    for (words, want) in [("Open SyncPlayer at Login", Action::SetOpenAtLogin(true)), ("Start Without the Control Window", Action::SetHideControl(true)),
        ("Make This PC the Exhibition Master", Action::SetExhibitMaster(true))] {
        u.time_passes();
        let at = u.find(words);
        u.click(at);
        assert_eq!(u.take(), vec![want]);
    }
}

fn edits(a: &[Action]) -> Vec<Change> { a.iter().filter_map(|a| if let Action::Edit(c) = a { Some(c.clone()) } else { None }).collect() }

#[test]
fn the_eye_and_the_layer_buttons_ask_for_their_changes() {
    let mut u = Ui2::new();
    // the eye of the second row (alpha, id l2)
    let eye = u.find_all(I_EYE).into_iter().filter(|p| p.x < 250.0).nth(1).unwrap();
    u.click(eye);
    assert_eq!(edits(&u.take()), vec![Change::Visible { layer: "l2".into(), on: false }]);
    // the front layer: it can go back, not forward
    let first = u.find_all("bravo.mp4").into_iter().find(|p| p.x < 250.0).unwrap();
    u.click(first);
    u.take();
    let up = u.find(I_UP);
    u.click(up);
    assert!(u.take().is_empty(), "already in front");
    let down = u.find(I_DOWN);
    u.click(down);
    assert_eq!(edits(&u.take()), vec![Change::MoveLayer { layer: "l1".into(), by: -1 }]);
    let minus = layers_bar(&u, I_MINUS);
    u.click(minus);
    assert!(edits(&u.take()).is_empty(), "it asks first");
    assert_eq!(answer(&mut u, "Delete"), vec![Change::RemoveLayer { layer: "l1".into() }]);
    u.time_passes();
    let plus = layers_bar(&u, I_PLUS);
    u.click(plus);
    match edits(&u.take()).as_slice() {
        // nothing is chosen in Footage: the show's first clip
        [Change::AddLayer { screen, clip, id }] => assert_eq!((screen.as_str(), clip.as_str(), id.is_empty()), ("o1", "c2", false)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn dragging_a_property_changes_the_chosen_layer() {
    let mut u = Ui2::new();
    for round in 0..2 {
        // the upper "100" of the right column is the opacity (under it, the scale)
        let at = *u.find_all("100").iter().find(|p| p.x > 900.0).expect("the opacity field");
        u.drag(at, at - egui::vec2(60.0, 0.0));
        let c = edits(&u.take());
        assert!(!c.is_empty(), "round {round}");
        for c in &c { assert!(matches!(c, Change::Number { layer, field: Field::Opacity, value } if layer == "l1" && *value < 1.0), "{c:?}"); }
    }
}

#[test]
fn removing_a_clip_is_asked_first() {
    let mut u = Ui2::new();
    u.prefs.left_tab = 1;
    u.frame(vec![]);
    u.frame(vec![]);
    let row = u.find_all("charlie.mp4").into_iter().find(|p| p.x < 250.0).unwrap();
    u.click(row);
    u.take();
    u.frame(vec![]);
    let minus = u.find(I_MINUS);
    u.click(minus);
    assert!(edits(&u.take()).is_empty(), "it asks first");
    assert_eq!(answer(&mut u, "Remove"), vec![Change::RemoveClip { clip: "c3".into() }]);
    u.time_passes();
    let plus = u.find(I_PLUS);
    u.click(plus);
    assert_eq!(u.take(), vec![Action::AddClips]);
}
/// The list bars: the Layers' is in the left column, the Screens' in the tab under the preview.
fn screens_bar(u: &Ui2, glyph: &str) -> Pos2 { u.find_all(glyph).into_iter().find(|p| p.x > 250.0 && p.x < 900.0 && p.y > 450.0).unwrap_or_else(|| panic!("no Screens bar")) }
fn layers_bar(u: &Ui2, glyph: &str) -> Pos2 { u.find_all(glyph).into_iter().find(|p| p.x < 250.0).unwrap_or_else(|| panic!("no Layers bar")) }
fn in_list(u: &Ui2, name: &str) -> Pos2 { u.find_all(name).into_iter().find(|p| p.x < 250.0).unwrap_or_else(|| panic!("{name} is not in the list")) }
/// In the Screens tab under the preview.
fn below(u: &Ui2, name: &str) -> Pos2 { u.find_all(name).into_iter().find(|p| p.x > 250.0 && p.x < 900.0 && p.y > 450.0).unwrap_or_else(|| panic!("{name} is not under the preview")) }

#[test]
fn a_screens_menu_moves_it_to_another_seat() {
    let mut u = Ui2::new();
    let mut two = u.view.outputs[0].clone();
    (two.id, two.name) = ("o2".into(), "Wall".into());
    u.view.outputs.push(two);
    u.time_passes();
    let wall = below(&u, "2  Wall");
    right_click(&mut u, wall);
    let menu = u.find("Move to Seat (leaves here)");
    u.click(menu);
    u.time_passes();
    let other = u.find("Seat「A」 (free)");
    assert!(u.find_all("Seat「B」 (free)").is_empty(), "not the seat it is in");
    u.take();
    u.click(other);
    assert_eq!(edits(&u.take()), vec![Change::MoveScreen { screen: "o2".into(), seat: "s0".into() }]);
    // a follower sees the item greyed and it does nothing (Mac #444: shown, not gone)
    u.view.is_master = false;
    u.time_passes();
    let wall = below(&u, "2  Wall");
    right_click(&mut u, wall);
    assert!(!u.find_all("Delete Screen").is_empty());
    let item = u.find("Move to Seat (leaves here)");
    u.click(item);
    let asked = u.take();
    assert!(edits(&asked).is_empty(), "greyed: no move ({asked:?})");
}

#[test]
fn a_layer_dragged_in_the_list_asks_for_its_new_place() {
    let mut u = Ui2::new();
    // rows: bravo (l1), alpha (l2), charlie (l3)
    let (from, below) = (in_list(&u, "bravo.mp4"), in_list(&u, "charlie.mp4"));
    u.drag(from, below + egui::vec2(0.0, 12.0));
    assert_eq!(edits(&u.take()), vec![Change::DropLayer { layer: "l1".into(), target: "l3".into(), below: true }]);
    let (from, top) = (in_list(&u, "charlie.mp4"), in_list(&u, "bravo.mp4"));
    u.drag(from, top - egui::vec2(0.0, 6.0));
    assert_eq!(edits(&u.take()), vec![Change::DropLayer { layer: "l3".into(), target: "l1".into(), below: false }]);
    // dropped where it was: nothing
    let at = in_list(&u, "alpha.mp4");
    u.drag(at, at + egui::vec2(40.0, 0.0));
    assert!(edits(&u.take()).is_empty());
    // the headings do not sort the Layers (and there is no grip: the row itself is grabbed)
    let name = u.find("Name");
    u.click(name);
    u.frame(vec![]);
    assert!(in_list(&u, "bravo.mp4").y < in_list(&u, "alpha.mp4").y && in_list(&u, "alpha.mp4").y < in_list(&u, "charlie.mp4").y);
    assert!(u.find_all("\u{e2f0}").is_empty(), "no grip in the rows");
}

#[test]
fn a_double_click_renames_a_layer_and_a_screen() {
    let key = |k, pressed| Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    let mut u = Ui2::new();
    let at = in_list(&u, "alpha.mp4");
    double(&mut u, at);
    u.take();
    u.type_and_enter("Sky");
    u.frame(vec![]);
    assert_eq!(edits(&u.take()), vec![Change::RenameLayer { layer: "l2".into(), name: "Sky".into() }]);
    // Esc leaves the name as it was
    u.time_passes();
    let at = in_list(&u, "charlie.mp4");
    double(&mut u, at);
    u.take();
    u.frame(vec![Event::Text("zzz".into())]);
    u.frame(vec![key(egui::Key::Escape, true)]);
    u.frame(vec![key(egui::Key::Escape, false)]);
    assert!(edits(&u.take()).is_empty());
    u.time_passes();
    let screen = below(&u, "1  Screen 1");
    double(&mut u, screen);
    u.take();
    u.type_and_enter("Wall");
    u.frame(vec![]);
    assert_eq!(edits(&u.take()), vec![Change::RenameScreen { screen: "o1".into(), name: "Wall".into() }]);
}
#[test]
fn the_points_in_the_preview_are_taken_and_moved() {
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::default(), [960.0, 540.0]));
    u.view.editing = Some(crate::editing::Drawing { mode: crate::handles::Mode::Corners, lines: vec![],
        points: vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], chosen: 0, knobs_from: None, always: false });
    u.frame(vec![]);
    u.frame(vec![]);
    // the picture's corners: find them from what is drawn (the circles, in order)
    let corners = u.circles(4.0, 6.0);
    assert_eq!(corners.len(), 4, "{corners:?}");
    let top_right = *corners.iter().max_by(|a, b| (a.x - a.y).total_cmp(&(b.x - b.y))).unwrap();
    u.drag(top_right, top_right + egui::vec2(-50.0, 30.0));
    let asked = u.take();
    assert!(asked.contains(&Action::ChoosePoint(2)), "{asked:?}");
    let moved = asked.iter().filter_map(|a| if let Action::MovePoint(2, d) = a { Some(*d) } else { None }).fold((0.0, 0.0), |s, d| (s.0 + d.0, s.1 + d.1));
    assert!(moved.0 < -0.02 && moved.1 < -0.02, "left and down: {moved:?}");
    // with ⇧ or ⌥ held the same drag scales the whole layer instead of moving the point
    for held in [Modifiers::SHIFT, Modifiers::ALT] {
        u.time_passes();
        u.modifiers = held;
        u.take();
        u.drag(top_right, top_right + egui::vec2(-50.0, 30.0));
        let asked = u.take();
        assert!(asked.iter().any(|a| matches!(a, Action::PressLayer(_, _, _, true))), "{asked:?}");
        assert!(asked.iter().any(|a| matches!(a, Action::DragLayer(..))), "{asked:?}");
        assert!(asked.contains(&Action::ReleaseLayer));
        assert!(!asked.iter().any(|a| matches!(a, Action::MovePoint(..) | Action::PickLayer(..))), "{asked:?}");
        // a press without a drag changes nothing and picks nothing
        u.time_passes();
        u.take();
        u.click(top_right);
        let asked = u.take();
        assert!(!asked.iter().any(|a| matches!(a, Action::MovePoint(..) | Action::DragLayer(..) | Action::PickLayer(..))), "{asked:?}");
    }
}
#[test]
fn choosing_nothing_does_not_fall_back_to_the_front_layer() {
    let v = sample_view();
    let mut e = Edit::default();
    assert!(e.chosen_layer(&v).is_some(), "the front layer by default");
    e.deselect();
    assert!(e.chosen_layer(&v).is_none());
    let id = v.shown().unwrap().layers[0].id.clone();
    e.choose(id.clone());
    assert_eq!(e.chosen_layer(&v).map(|l| l.id.clone()), Some(id));
}

#[test]
fn the_debug_text_is_copied_whole_with_what_to_do() {
    let lines = vec![StatusLine { text: "pos 1.0 s".into(), level: 0, fix: None }, StatusLine { text: "missing movie a.mp4".into(), level: 3, fix: Some("put it next to the show".into()) }];
    assert_eq!(status_text("Playing", &lines), "Playing\npos 1.0 s\nmissing movie a.mp4\n  → put it next to the show");
    assert_eq!(status_text("", &lines[..1]), "pos 1.0 s");
}

/// A press on a tab's name opens it, and a drag along the bar reorders (it once did neither the first).
#[test]
fn a_press_on_a_tab_opens_it() {
    let mut u = Ui2::new();
    u.height = 900.0;
    u.frame(vec![]);
    u.frame(vec![]);
    let at = u.find("Footage"); u.click(at);
    assert_eq!(u.prefs.left_tab, 1);
    let at = u.find("Debug"); u.click(at);
    assert_eq!(u.prefs.bottom_tab, 2);
    let at = u.find("Setup"); u.click(at);
    assert_eq!(u.prefs.right_tab, 1);
}
/// With little room between the columns the preview's bar takes a second row that is still shown, and the Seat
/// Map's counts do not run under its buttons.
#[test]
fn narrow_bars_wrap_and_stay_on_screen() {
    let mut u = open_seats(true);
    (u.width, u.height) = (740.0, 900.0);
    u.prefs.right_tab = 0;
    for _ in 0..3 { u.frame(vec![]); }
    // the bar's last button is the mesh (no full-screen button there any more, Mac #412)
    let (fit, full, tab) = (u.find("\u{e0a2}"), u.find("\u{ec8c}"), u.find("Seat Map"));
    assert!(full.y > fit.y + 10.0, "the bar did not wrap: {fit:?} {full:?}");
    assert!(full.y < tab.y - 20.0 && u.uncut("\u{ec8c}"), "the second row is under the panel below: {full:?} {tab:?}");
    // one line: the numbers without their names, and "+" at its end
    // (the Layers list has a "+" too)
    let online = u.find("0/2");
    let adds = u.find_all(I_PLUS);
    assert!(adds.iter().any(|add| (add.y - online.y).abs() < 8.0 && add.x > online.x + 30.0), "{adds:?} {online:?}");
    assert!(u.find_all("Max error").is_empty());
}
/// The line at the right of a column name drags the column; a double press makes it automatic again.
#[test]
fn the_seat_list_columns_are_dragged_and_reset() {
    let mut u = open_seats(true);
    (u.prefs.seat_list, u.prefs.right_tab, u.height) = (true, 0, 900.0);
    for _ in 0..3 { u.frame(vec![]); }
    assert_eq!(u.prefs.seat_cols, [0.0; 7]);
    // the handle of "Machine" ends one grid gap before "Kind"
    let (kind, y) = (u.left_of("Kind"), u.find("Kind").y);
    let from = Pos2::new(kind - 14.0 - 4.0, y);
    u.drag(from, from + egui::vec2(60.0, 0.0));
    for _ in 0..3 { u.frame(vec![]); }
    let wide = u.prefs.seat_cols[1];
    assert!(wide > 40.0 && u.left_of("Kind") > kind + 40.0, "not widened: {wide} {} {kind}", u.left_of("Kind"));
    let at = Pos2::new(u.left_of("Kind") - 18.0, y);
    u.time_passes();
    u.click(at);
    u.click(at);
    for _ in 0..3 { u.frame(vec![]); }
    assert_eq!(u.prefs.seat_cols[1], 0.0);
    assert!((u.left_of("Kind") - kind).abs() < 2.0);
}

/// The Layers rows' menu item for the loop: a switch with a check mark (toggleLoopToClip).
#[test]
fn a_rows_loop_item_is_a_switch() {
    // the last one: not the master, and it can still be turned off
    for (followed, master) in [(None, true), (Some("c2"), true), (Some("c2"), false)] {
        let mut u = Ui2::new();
        u.view.is_master = master;
        u.view.loop_clip = followed.map(String::from);
        u.frame(vec![]);
        let at = u.find("alpha.mp4"); // layer 2 (clip c2)
        u.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] { u.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]); }
        u.frame(vec![]);
        u.frame(vec![]);
        let words = if followed.is_some() { format!("{I_CHECK} Loop to This Clip's Length") } else { "Loop to This Clip's Length".to_string() };
        u.take();
        let item = u.find(&words);
        u.click(item);
        assert_eq!(u.take(), vec![Action::ToggleLoopToClip("c2".into())]);
    }
}

/// A movie's details have Preview and Info; its Cut is a section of the layer's Properties, between
/// Opacity and the transform, closed at first (Mac #123). A drag changes the tabs' order.
#[test]
fn the_cut_of_a_layer_is_in_its_properties() {
    let mut u = Ui2::new();
    u.height = 1400.0;
    u.prefs.clip_tab = 2; // kept from the version with a Cuts tab
    for _ in 0..3 { u.frame(vec![]); }
    assert!(u.find_all("Cuts").is_empty() && u.find_all("Preview").len() == 1);
    assert_eq!(u.prefs.clip_tab, 0, "falls back to Preview");
    let right = |u: &Ui2, word: &str| *u.find_all(word).iter().find(|p| p.x > 900.0).unwrap_or_else(|| panic!("{word} is not at the right"));
    let (opacity, cut, transform) = (right(&u, "Opacity"), right(&u, "Slice"), right(&u, "Transform"));
    assert!(opacity.y < cut.y && cut.y < transform.y);
    assert!(off_the_bar(&u, I_SCISSORS).is_empty(), "closed at first");
    u.click(cut);
    u.frame(vec![]);
    assert!(!off_the_bar(&u, I_SCISSORS).is_empty(), "the Cut's own row is there");
    assert!(u.prefs.folded.iter().any(|f| f == "cut:open"), "{:?}", u.prefs.folded);
    // + makes the Cut of the layer's movie
    u.take();
    let plus = *u.find_all(I_PLUS).iter().find(|p| p.x > 900.0).expect("+");
    u.click(plus);
    assert!(matches!(edits(&u.take()).as_slice(), [Change::AddCut { layer, .. }] if layer == "l1"));
    let (info, preview) = (u.find("Info"), u.find("Preview"));
    u.time_passes();
    u.drag(info, preview - egui::vec2(20.0, 0.0));
    assert!(u.find("Info").x < u.find("Preview").x, "{}", u.prefs.tab_order);
    assert_eq!((u.prefs.clip_tab, u.prefs.tab_order.as_str()), (0, "clipdetail:1,0"));
}

/// The Cut editor's buttons for playing and for the view, and zoom and pan over the picture (Mac #121).
#[test]
fn the_cut_editor_plays_zooms_and_pans() {
    use crate::show::{Cut, CutPoint};
    let mut u = Ui2::new();
    let p = |x, y| CutPoint { x, y, out: None, inn: None };
    u.height = 1400.0;
    u.view.clips[0].cuts = vec![Cut { id: "k1".into(), name: "face".into(), x: 0.0, y: 0.0, w: 1.0, h: 1.0, invert: false, open: false, more: vec![], shape: vec![p(0.3, 0.3), p(0.7, 0.3), p(0.7, 0.7), p(0.3, 0.7)] }];
    u.view.outputs[0].layers[0].clip_id = u.view.clips[0].id.clone();
    u.view.outputs[0].layers[0].cut = Some("k1".into());  // the layer owns the Slice (Mac #196)
    u.edit.folded.remove("cut");
    for _ in 0..3 { u.frame(vec![]); }
    let right = |u: &Ui2, word: &str| *u.find_all(word).iter().find(|q| q.x > 900.0).unwrap_or_else(|| panic!("{word} is not at the right"));
    // Mac #149: the window plays by itself; nothing is sent, the show does not play
    let play = right(&u, I_PLAY);
    u.take();
    u.view.position = 3.0;
    u.click(play);
    assert!(u.take().is_empty());
    assert!(u.edit.cuts.own_playing && u.edit.cuts.own_at == Some(3.0));
    // stopped: it stays where it stopped, while the show goes on
    u.time_passes();
    let pause = right(&u, I_PAUSE);
    u.click(pause);
    assert!(!u.edit.cuts.own_playing);
    let stopped = u.edit.cuts.shown_position(9.0);
    assert!(stopped >= 3.0 && stopped < 9.0, "{stopped}");
    // back to the start of the window's own playback (no button follows the show any more)
    u.time_passes();
    let back = u.find_all(I_SKIP_BACK).into_iter().filter(|q| q.x > 900.0 && q.y > 100.0).next().expect("back to the start");
    u.click(back);
    assert!(u.edit.cuts.own_at.is_some_and(|t| t < 0.1) && !u.edit.cuts.own_playing);
    assert!(u.find_all("\u{e2e2}").is_empty(), "no link button");
    assert!(u.take().is_empty());
    // Mac #185: the window's position is typed (Return sets) or dragged on its bar; nothing is sent
    u.time_passes();
    // (the row starts at the panel's left edge, so it is not looked for by x)
    // (the number and its " s" are drawn as two texts)
    let seconds = *u.find_all("0.02").last().unwrap_or_else(|| panic!("the window's position in seconds; shown: {:?}", u.texts_right_of(900.0)));
    u.click(seconds);
    u.frame(vec![]);
    u.type_and_enter("4");
    assert!(u.edit.cuts.own_at.is_some_and(|t| (t - 4.0).abs() < 1e-6), "{:?}", u.edit.cuts.own_at);
    assert!(u.take().is_empty(), "the show is not moved");
    assert!(!u.find_all(&crate::timefmt::time_string(10.0)).is_empty(), "the movie's length beside the bar");
    let points = |u: &Ui2| { let mut m = u.squares(8.0); m.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap()); m };
    let before = points(&u);
    let wide = before[1].x - before[0].x;
    u.time_passes();
    // no magnifier buttons now (Mac): the zoom is shown as in the preview
    u.edit.cuts.zoom = 1.5;
    u.frame(vec![]);
    u.frame(vec![]);
    assert!(!u.find_all("View 150 %").is_empty(), "the view zoom is shown");
    let after = points(&u);
    assert!((after[1].x - after[0].x - wide * 1.5).abs() < 0.5, "{after:?}");
    // Ctrl and a drag move the view: the points go with it, the Cut is not changed
    u.modifiers = Modifiers::COMMAND;
    u.time_passes();
    u.take();
    let from = after[0] + egui::vec2(20.0, 20.0);
    // (zoomed with no pan the picture's top left sits at the window's: it can only go left and up)
    u.drag(from, from + egui::vec2(-15.0, -10.0));
    let moved = points(&u);
    assert!((moved[0].x - after[0].x + 15.0).abs() < 0.5 && (moved[0].y - after[0].y + 10.0).abs() < 0.5, "{moved:?} {after:?}");
    assert!(edits(&u.take()).is_empty());
    // Mac #144: a mouse wheel zooms about the pointer, with no key held
    let wheel = |unit, y: f32, modifiers| Event::MouseWheel { unit, delta: egui::vec2(0.0, y), modifiers, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel };
    u.time_passes();
    let level = u.edit.cuts.zoomed();
    u.frame(vec![Event::PointerMoved(from)]);
    u.frame(vec![wheel(egui::MouseWheelUnit::Line, 1.0, Modifiers::NONE)]);
    for _ in 0..5 { u.frame(vec![]); }
    assert!(u.edit.cuts.zoomed() > level, "{} {level}", u.edit.cuts.zoomed());
    // a touchpad's two-finger scroll moves the zoomed view, and does not zoom
    let (level, pan) = (u.edit.cuts.zoomed(), u.edit.cuts.pan);
    u.frame(vec![wheel(egui::MouseWheelUnit::Point, -30.0, Modifiers::NONE)]);
    for _ in 0..5 { u.frame(vec![]); }
    assert!(u.edit.cuts.pan.y < pan.y && u.edit.cuts.zoomed() == level, "{:?} {pan:?}", u.edit.cuts.pan);
    // with Ctrl the touchpad zooms
    u.modifiers = Modifiers::COMMAND;
    u.frame(vec![wheel(egui::MouseWheelUnit::Point, 60.0, Modifiers::COMMAND)]);
    for _ in 0..5 { u.frame(vec![]); }
    assert!(u.edit.cuts.zoomed() > level, "{} {level}", u.edit.cuts.zoomed());
    u.modifiers = Modifiers::NONE;
    // the wheel pressed in and dragged moves the view; the Cut is not changed
    u.time_passes();
    u.take();
    let pan = u.edit.cuts.pan;
    let middle = |at, pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Middle, pressed, modifiers: Modifiers::NONE };
    u.frame(vec![Event::PointerMoved(from)]);
    u.frame(vec![middle(from, true)]);
    for k in 1..=10 { u.frame(vec![Event::PointerMoved(from + egui::vec2(-2.0, -1.0) * k as f32)]); }
    u.frame(vec![middle(from + egui::vec2(-20.0, -10.0), false)]);
    u.frame(vec![]);
    assert!(u.edit.cuts.pan.x < pan.x && u.edit.cuts.pan.y < pan.y, "{:?} {pan:?}", u.edit.cuts.pan);
    assert!(edits(&u.take()).is_empty());
    // reset shows all of it again
    u.time_passes();
    let reset = u.find_all(I_RESET).into_iter().filter(|q| q.x > 900.0 && (q.y - right(&u, cuts::I_HAND).y).abs() < 30.0).next().expect("reset the view");
    u.click(reset);
    assert!(u.edit.cuts.zoomed() == 1.0 && u.edit.cuts.pan == egui::Vec2::ZERO);
    // the hand: a left drag moves the view and changes nothing; a double press shows all again
    u.edit.cuts.zoom = 2.0;
    u.time_passes();
    let hand = right(&u, cuts::I_HAND);
    u.click(hand);
    assert!(u.edit.cuts.hand);
    u.time_passes();
    u.take();
    let pan = u.edit.cuts.pan;
    let on = points(&u)[0] + egui::vec2(5.0, 5.0);
    u.drag(on, on + egui::vec2(-12.0, -6.0));
    assert!(u.edit.cuts.pan.x < pan.x && u.edit.cuts.pan.y < pan.y, "{:?} {pan:?}", u.edit.cuts.pan);
    assert!(edits(&u.take()).is_empty());
    u.time_passes();
    let hand = right(&u, cuts::I_HAND);
    double(&mut u, hand);
    assert!(u.edit.cuts.zoomed() == 1.0 && u.edit.cuts.pan == egui::Vec2::ZERO && u.edit.cuts.hand, "{} {:?}", u.edit.cuts.zoomed(), u.edit.cuts.pan);
    u.edit.cuts.hand = false;
    // the background switch is the preview's setting
    let bg = u.prefs.preview_bg;
    u.edit.cuts.next_background = true;
    u.frame(vec![]);
    assert_eq!(u.prefs.preview_bg, (bg + 1) % 3);
    // a follower plays the window too, and sends nothing
    u.view.is_master = false;
    u.time_passes();
    u.take();
    let play = right(&u, I_PLAY);
    u.click(play);
    assert!(u.take().is_empty() && u.edit.cuts.own_playing);
}

/// The layer menu (fit / release, Mac #227) and Corner Pin and Mesh (a switch) make the mesh follow the Slice's shape.
#[test]
fn the_mesh_follows_the_cut_from_the_menu_and_the_properties() {
    use crate::show::{Cut, CutPoint};
    let mut u = Ui2::new();
    u.height = 2000.0;
    u.time_passes();
    let words = "Mesh Follows the Slice's Shape";
    // the menu: "Fit Mesh to the Slice" while not fitted, "Release the Fit" while fitted (Mac #227)
    let ask = |u: &mut Ui2| {
        u.time_passes();
        let row = in_list(u, "bravo.mp4");
        u.right_click(row);
        u.take();
        let on = u.view.outputs[0].layers[0].mesh_fit_on;
        let label = if on { "Release the Fit (back to the points before it)" } else { "Fit Mesh to the Slice" };
        let item = *u.find_all(label).iter().find(|q| q.x < 700.0).expect("the menu's item");
        assert!(item.y > u.find("Duplicate").y && item.y < u.find("Bring Forward").y);
        u.click(item);
        let got = edits(&u.take());
        for pressed in [true, false] { u.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }]); }
        got
    };
    let on = vec![Change::MeshFit { layer: "l1".into(), on: true }];
    let p = |x, y| CutPoint { x, y, out: None, inn: None };
    let mut cut = Cut { id: "k1".into(), name: "face".into(), x: 0.0, y: 0.0, w: 1.0, h: 1.0, invert: false, open: false, more: vec![], shape: vec![] };
    // no Cut, no outline, swapped inside out: nothing to follow
    assert!(ask(&mut u).is_empty());
    u.view.outputs[0].layers[0].cut = Some("k1".into());
    u.view.clips.iter_mut().find(|c| c.id == "c1").unwrap().cuts = vec![cut.clone()];
    assert!(ask(&mut u).is_empty());
    cut.shape = vec![p(0.1, 0.1), p(0.9, 0.1), p(0.5, 0.9)];
    cut.invert = true;
    u.view.clips.iter_mut().find(|c| c.id == "c1").unwrap().cuts = vec![cut.clone()];
    assert!(ask(&mut u).is_empty());
    cut.invert = false;
    u.view.clips.iter_mut().find(|c| c.id == "c1").unwrap().cuts = vec![cut.clone()];
    assert_eq!(ask(&mut u), on);
    // on: ticked, and can be turned off even with nothing left to follow
    u.view.outputs[0].layers[0].mesh_fit_on = true;
    u.view.outputs[0].layers[0].cut = None;
    assert_eq!(ask(&mut u), vec![Change::MeshFit { layer: "l1".into(), on: false }]);
    // the same switch in Properties
    u.time_passes();
    let switch = *u.find_all(words).iter().find(|q| q.x > 900.0).expect("the switch");
    u.click(switch);
    assert_eq!(edits(&u.take()), vec![Change::MeshFit { layer: "l1".into(), on: false }]);
    assert!(u.find_all("notch is too deep").is_empty());
}
/// Where `word` is drawn, leaving out the preview's tool bar (its "Cut paths" button is scissors too):
/// the bar is the row of the grid button.
fn off_the_bar(u: &Ui2, word: &str) -> Vec<Pos2> {
    let bar = u.find_all("\u{e296}");
    u.find_all(word).into_iter().filter(|q| !bar.iter().any(|b| (b.y - q.y).abs() < 4.0)).collect()
}

/// A layer with a Cut is marked with the scissors only: its row and its header have one name.
#[test]
fn a_layer_with_a_cut_is_only_marked() {
    let mut u = Ui2::new();
    u.view.clips.iter_mut().find(|c| c.id == "c1").unwrap().cuts = vec![crate::show::Cut { id: "k1".into(), name: "face".into(), x: 0.0, y: 0.0, w: 0.5, h: 1.0, invert: false, open: false, more: vec![], shape: vec![] }];
    u.view.outputs[0].layers[0].cut = Some("k1".into());
    u.height = 900.0;
    (u.edit.layer, u.prefs.right_tab) = (Some("l1".into()), 0);
    for _ in 0..3 { u.frame(vec![]); }
    assert_eq!(off_the_bar(&u, I_SCISSORS).len(), 1, "the mark in the row, and no name beside it");
    assert!(u.find_all(&format!("{I_SCISSORS} face")).is_empty() && u.find_all("face").is_empty());
    assert!(!u.find_all(&format!("·  {I_SCISSORS}")).is_empty(), "the header of the chosen layer");
    // the pointer on the row's mark says what it is
    let mark = u.find(I_SCISSORS);
    u.frame(vec![Event::PointerMoved(mark)]);
    for _ in 0..3 { u.time_passes(); }
    assert!(!u.find_all("This layer shows a Slice (a part of the movie)").is_empty(), "no words on hover");
}

/// The line between Name and Duration (Layers and Footage, each its own width) and the lines of
/// Setup's table of machines are dragged; a double press makes the column automatic again.
#[test]
fn the_list_and_table_columns_are_dragged() {
    let mut u = Ui2::new();
    u.height = 1600.0;
    u.frame(vec![]);
    u.frame(vec![]);
    // the column's line: the short upright line nearest left of the (right-aligned) "Duration" heading
    let grip = |u: &Ui2| {
        let head = u.find("Duration");
        fn walk(s: &Shape, out: &mut Vec<Pos2>) {
            match s {
                Shape::LineSegment { points: [a, b], .. } if (a.x - b.x).abs() < 0.1 && (a.y - b.y).abs() > 6.0 => out.push(pos2(a.x, (a.y + b.y) / 2.0)),
                Shape::Vec(v) => for s in v { walk(s, out) },
                _ => {}
            }
        }
        let mut lines = vec![];
        for c in &u.shapes { walk(&c.shape, &mut lines); }
        lines.into_iter().filter(|p| (p.y - head.y).abs() < 8.0 && p.x < head.x).max_by(|a, b| a.x.total_cmp(&b.x)).expect("the Duration column's line")
    };
    let from = grip(&u);
    u.drag(from, from - egui::vec2(30.0, 0.0));
    let wide = u.prefs.duration_col;
    assert!(wide > 70.0, "{wide}");
    u.frame(vec![]);
    assert!((grip(&u).x - (from.x - 30.0)).abs() < 8.0, "the line goes with the pointer: {:?} from {from:?}", grip(&u));
    u.time_passes();
    let at = grip(&u);
    u.click(at);
    u.click(at);
    assert_eq!(u.prefs.duration_col, 0.0);

    u.prefs.right_tab = 1;
    u.view.peers = vec![crate::seatmap::PeerRow { name: "MacBook Air".into(), seat: Some("B".into()), clash: false, err: Some(0.4), note: "OK".into(), bad: false }];
    for _ in 0..3 { u.time_passes(); }
    // the line at the right of "Seat": just before the next column's name
    let from = egui::pos2(u.left_of("Error") - 8.0 - 4.0, u.find("Version / Notes").y);
    u.drag(from, from + egui::vec2(30.0, 0.0));
    assert!(u.prefs.peer_cols[1] > 50.0 && u.prefs.peer_cols[0] == 0.0, "{:?}", u.prefs.peer_cols);
}

/// alpha (l2) and charlie (l3) sit in the Layers folder "Group"; bravo (l1) is in front of it.
fn with_a_folder() -> Ui2 {
    let mut u = Ui2::new();
    let o = &mut u.view.outputs[0];
    o.folders = vec![crate::folders::FolderView { id: "f".into(), name: "Group".into(), open: true }];
    (o.layers[1].folder, o.layers[2].folder) = (Some("f".into()), Some("f".into()));
    u.frame(vec![]);
    u.frame(vec![]);
    u
}
fn right_click(u: &mut Ui2, at: Pos2) {
    let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
    u.frame(vec![Event::PointerMoved(at)]);
    u.frame(vec![button(true)]);
    u.frame(vec![button(false)]);
    u.frame(vec![]);
}

#[test]
fn only_the_arrow_opens_a_layers_folder_and_a_press_picks_it() {
    let mut u = with_a_folder();
    // after the eye and the gap under the layers' speakers
    let arrow = u.find_all(I_CARET_DOWN).into_iter().find(|p| p.x < 90.0 && (p.y - in_list(&u, "Group").y).abs() < 6.0).expect("the folder's arrow");
    u.click(arrow);
    assert_eq!(edits(&u.take()), vec![Change::FolderToggle { screen: Some("o1".into()), folder: "f".into() }]);
    u.time_passes();
    let name = in_list(&u, "Group");
    u.click(name);
    assert!(edits(&u.take()).is_empty(), "a press on the row does not open or close it");
    assert_eq!(u.edit.folder_chosen(), Some("f"));
    assert!(u.edit.chosen_layer(&u.view).is_none(), "no layer stays chosen");
    assert!(!u.edit.list_takes_arrows());
    // Delete takes the folder alone, without asking
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert!(u.edit.question.is_none());
    assert_eq!(edits(&u.take()), vec![Change::FolderDelete { screen: Some("o1".into()), folder: "f".into() }]);
    // a layer chosen after the folder takes Delete back
    u.time_passes();
    let name = in_list(&u, "Group");
    u.click(name);
    u.time_passes();
    let row = in_list(&u, "bravo.mp4");
    u.click(row);
    assert_eq!(u.edit.folder_chosen(), None);
    u.take();
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert!(edits(&u.take()).is_empty() && u.edit.question.is_some(), "the layer is asked about");
}

#[test]
fn a_layers_folder_is_dragged_with_its_layers() {
    let mut u = with_a_folder();
    let (from, top) = (in_list(&u, "Group"), in_list(&u, "bravo.mp4"));
    u.drag(from, top - egui::vec2(0.0, 6.0));
    assert_eq!(edits(&u.take()), vec![Change::DropFolder { folder: "f".into(), target: "l1".into(), below: false }]);
    // onto its own layers: nothing
    u.time_passes();
    let (from, own) = (in_list(&u, "Group"), in_list(&u, "charlie.mp4"));
    u.drag(from, own);
    assert!(edits(&u.take()).is_empty());
    // a layer dragged onto a layer of the folder goes there; onto the folder's row, into it
    u.time_passes();
    let (from, to) = (in_list(&u, "bravo.mp4"), in_list(&u, "alpha.mp4"));
    u.drag(from, to + egui::vec2(0.0, 6.0));
    assert_eq!(edits(&u.take()), vec![Change::DropLayer { layer: "l1".into(), target: "l2".into(), below: true }]);
    u.time_passes();
    let (from, to) = (in_list(&u, "bravo.mp4"), in_list(&u, "Group"));
    u.drag(from, to);
    assert_eq!(edits(&u.take()), vec![Change::FolderMove { screen: Some("o1".into()), items: vec!["l1".into()], folder: Some("f".into()) }]);
    // let go outside the left column: nothing moves
    u.time_passes();
    let from = in_list(&u, "bravo.mp4");
    u.drag(from, from + egui::vec2(500.0, 60.0));
    assert!(edits(&u.take()).is_empty());
}

#[test]
fn a_row_in_a_folder_is_dragged_out_of_it() {
    let mut u = with_a_folder();
    let out = |layers: &str, above: Option<&str>| vec![Change::DropOut { screen: "o1".into(), layers: vec![layers.into()], above: above.map(String::from) }];
    // the top of the folder's row: just above the folder; the rest of the row: into it (nothing, being in it)
    let (from, folder) = (in_list(&u, "charlie.mp4"), in_list(&u, "Group"));
    u.drag(from, folder - egui::vec2(0.0, 7.0));
    assert_eq!(edits(&u.take()), out("l3", Some("f")));
    // the strip under the last row: to the back
    u.time_passes();
    let (from, last) = (in_list(&u, "alpha.mp4"), in_list(&u, "charlie.mp4"));
    u.drag(from, last + egui::vec2(0.0, 17.0));
    assert_eq!(edits(&u.take()), out("l2", None));
    // a folder dragged there goes to the back with its layers (already there: nothing)
    u.time_passes();
    let (from, last) = (in_list(&u, "Group"), in_list(&u, "charlie.mp4"));
    u.drag(from, last + egui::vec2(0.0, 17.0));
    assert!(edits(&u.take()).is_empty());
}

#[test]
fn taking_a_layer_out_of_its_folder_is_first_in_its_menu() {
    let mut u = with_a_folder();
    let row = in_list(&u, "alpha.mp4");
    right_click(&mut u, row);
    let out_of = u.find("Take Out of Folder");
    assert!(out_of.y < u.find("Rename").y);
    u.click(out_of);
    assert_eq!(edits(&u.take()), vec![Change::FolderMove { screen: Some("o1".into()), items: vec!["l2".into()], folder: None }]);
    // a layer in no folder has no such item on top
    u.time_passes();
    let row = in_list(&u, "bravo.mp4");
    right_click(&mut u, row);
    assert!(u.find_all("Take Out of Folder").is_empty());
}

/// The Cut's outline editor: inside drags the shape, a box and Shift pick points, Delete and
/// Ctrl+A act on them (not on the footage row behind).
#[test]
fn the_cut_outline_is_edited_with_several_points() {
    use crate::show::{Cut, CutPoint};
    let mut u = Ui2::new();
    let p = |x, y| CutPoint { x, y, out: None, inn: None };
    let cut = Cut { id: "k1".into(), name: "Cut".into(), x: 0.0, y: 0.0, w: 1.0, h: 1.0, invert: false, open: false, more: vec![], shape: vec![p(0.2, 0.2), p(0.8, 0.2), p(0.8, 0.8), p(0.2, 0.8)] };
    u.height = 1400.0;
    u.view.clips[0].cuts = vec![cut.clone()];
    u.view.clips[0].cut_uses = vec![0];
    u.view.outputs[0].layers[0].clip_id = u.view.clips[0].id.clone();
    u.view.outputs[0].layers[0].cut = Some("k1".into());  // the layer owns the Slice (Mac #196)
    u.edit.clip = Some(u.view.clips[0].id.clone());
    u.edit.folded.remove("cut");
    u.prefs.left_tab = 1;
    u.frame(vec![]);
    u.frame(vec![]);
    // the point markers, top left first
    let points = |u: &Ui2| {
        let mut m = u.squares(8.0);
        m.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
        m
    };
    let m = points(&u);
    assert_eq!(m.len(), 4, "{m:?}");
    let (tl, tr, bl) = (m[0], m[1], m[2]);
    let middle = tl + (m[3] - tl) * 0.5;
    let shape = |u: &mut Ui2| u.take().into_iter().filter_map(|a| if let Action::Edit(Change::SetCut { cut, .. }) = a { Some(cut.shape) } else { None }).last();
    u.take();
    // a plain click inside does nothing; a drag moves every point alike
    u.click(middle);
    assert!(shape(&mut u).is_none());
    u.time_passes();
    u.drag(middle, middle + egui::vec2((tr.x - tl.x) / 6.0, 0.0));
    let moved = shape(&mut u).expect("the shape moved");
    assert!(moved.iter().zip(&cut.shape).all(|(a, b)| (a.x - b.x - 0.1).abs() < 0.01 && (a.y - b.y).abs() < 0.01), "{moved:?}");
    // a box with the arrow (the tool for an outline that is there) picks the two top points
    u.time_passes();
    u.drag(tl + egui::vec2(-12.0, -12.0), tr + egui::vec2(12.0, 12.0));
    assert!(shape(&mut u).is_none());
    assert_eq!(u.edit.cuts.picks.iter().copied().collect::<Vec<_>>(), [0, 1]);
    // Shift-click adds one and takes it away again
    u.modifiers = Modifiers::SHIFT;
    u.time_passes();
    u.click(bl);
    assert_eq!(u.edit.cuts.picks.len(), 3);
    u.time_passes();
    u.click(bl);
    assert_eq!(u.edit.cuts.picks.len(), 2);
    u.modifiers = Modifiers::NONE;
    // one of them dragged takes both
    u.time_passes();
    u.take();
    u.drag(tl, tl + egui::vec2(0.0, (bl.y - tl.y) / 6.0));
    let moved = shape(&mut u).expect("both moved");
    assert!(moved[0].y > 0.25 && moved[1].y > 0.25 && moved[2].y == 0.8 && moved[3].y == 0.8, "{moved:?}");
    // Delete takes the picked points; the footage is not asked about
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    assert_eq!(shape(&mut u).map(|s| s.len()), Some(0), "two of four: no outline left");
    assert!(u.edit.question.is_none());
    // Ctrl+A picks every point
    u.time_passes();
    u.click(tl);
    u.edit.select_all_wanted = true;
    u.frame(vec![]);
    assert_eq!(u.edit.cuts.picks.len(), 4);
    // a click on the line adds a point there (away from the handles of the picked points' box)
    u.time_passes();
    u.take();
    u.click(tl + (tr - tl) * 0.3);
    assert_eq!(shape(&mut u).map(|s| s.len()), Some(5));
    // with the pen a click on a point deletes it
    u.edit.cuts.tool = cuts::Tool::Pen;
    u.time_passes();
    u.take();
    u.click(tr);
    assert_eq!(shape(&mut u).map(|s| s.len()), Some(3));
}

/// Mac #129: two or more picked points get a box; its handles scale them and the corners turn them.
#[test]
fn the_picked_points_of_a_cut_are_scaled_and_turned_by_their_box() {
    use crate::show::{Cut, CutPoint};
    let mut u = Ui2::new();
    let p = |x, y| CutPoint { x, y, out: None, inn: None };
    let cut = Cut { id: "k1".into(), name: "Cut".into(), x: 0.0, y: 0.0, w: 1.0, h: 1.0, invert: false, open: false, more: vec![], shape: vec![p(0.2, 0.2), p(0.8, 0.2), p(0.8, 0.8), p(0.2, 0.8)] };
    u.height = 1400.0;
    u.view.clips[0].cuts = vec![cut.clone()];
    u.view.clips[0].cut_uses = vec![0];
    u.view.outputs[0].layers[0].clip_id = u.view.clips[0].id.clone();
    u.view.outputs[0].layers[0].cut = Some("k1".into());  // the layer owns the Slice (Mac #196)
    u.edit.folded.remove("cut");
    u.frame(vec![]);
    u.frame(vec![]);
    let mut m = u.squares(8.0);
    m.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
    assert_eq!(m.len(), 4, "no box before points are picked: {m:?}");
    let (tl, br) = (m[0], m[3]);
    let shape = |u: &mut Ui2| u.take().into_iter().filter_map(|a| if let Action::Edit(Change::SetCut { cut, .. }) = a { Some(cut.shape) } else { None }).last();
    u.edit.cuts.tool = cuts::Tool::Move;
    u.edit.cuts.select_all(4);
    u.time_passes();
    assert_eq!(u.squares_edged(8.0, egui::Color32::from_rgb(0, 220, 230)).len(), 8, "the box's handles");
    // the bottom right handle: half way to the top left
    u.take();
    u.drag(br, tl + (br - tl) * 0.5);
    let s = shape(&mut u).expect("scaled");
    assert!((s[0].x - 0.2).abs() < 0.01 && (s[2].x - 0.5).abs() < 0.01 && (s[2].y - 0.5).abs() < 0.01, "{s:?}");
    assert_eq!(u.edit.cuts.picks.len(), 4);
    // just outside that corner: a turn
    u.time_passes();
    u.take();
    let middle = tl + (br - tl) * 0.5;
    let from = br + egui::vec2(10.0, 10.0);
    u.drag(from, middle + egui::vec2(-(from.y - middle.y), from.x - middle.x));
    let r = shape(&mut u).expect("turned");
    // a quarter turn on screen: the top left goes to the top right; the wide picture's height ends at its edge
    let tall = (br.x - tl.x) / (br.y - tl.y);
    assert!((r[0].x - (0.5 + 0.3 / tall as f64)).abs() < 0.02 && r[0].y == 0.0 && (r[1].x - r[0].x).abs() < 0.01 && r[1].y == 1.0, "{r:?} {tall}");
}

/// The outline's right-click menu and the add-a-point button (CutsView.swift).
#[test]
fn the_cut_outline_has_the_menu_and_the_add_point_button() {
    use crate::show::{Cut, CutPoint};
    let mut u = Ui2::new();
    let p = |x, y| CutPoint { x, y, out: None, inn: None };
    let cut = Cut { id: "k1".into(), name: "Cut".into(), x: 0.0, y: 0.0, w: 1.0, h: 1.0, invert: false, open: false, more: vec![], shape: vec![p(0.2, 0.2), p(0.8, 0.2), p(0.8, 0.8), p(0.2, 0.8)] };
    u.height = 1400.0;
    u.view.clips[0].cuts = vec![cut.clone()];
    u.view.clips[0].cut_uses = vec![0];
    u.view.outputs[0].layers[0].clip_id = u.view.clips[0].id.clone();
    u.view.outputs[0].layers[0].cut = Some("k1".into());  // the layer owns the Slice (Mac #196)
    u.edit.clip = Some(u.view.clips[0].id.clone());
    u.edit.folded.remove("cut");
    u.prefs.left_tab = 1;
    u.frame(vec![]);
    u.frame(vec![]);
    let mut m = u.squares(8.0);
    m.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
    let (tl, tr) = (m[0], m[1]);
    let shape = |asked: &[Action]| asked.iter().filter_map(|a| if let Action::Edit(Change::SetCut { cut, .. }) = a { Some(cut.clone()) } else { None }).last();
    // opens the menu at the spot and presses the item reading these words
    let pick = |u: &mut Ui2, at: Pos2, words: &str| {
        u.time_passes();
        u.right_click(at);
        u.take();
        let item = u.find(words);
        u.click(item);
        u.take()
    };
    let middle_of_top = tl + (tr - tl) * 0.5;
    assert_eq!(shape(&pick(&mut u, middle_of_top, "Add a Point Here")).map(|c| c.shape.len()), Some(5));
    // not on a line: the item does nothing
    assert!(shape(&pick(&mut u, tl + egui::vec2(-12.0, -12.0), "Add a Point Here")).is_none());
    for pressed in [true, false] { u.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }]); }
    assert_eq!(shape(&pick(&mut u, tr, "Delete This Point")).map(|c| c.shape.len()), Some(3));
    let curved = shape(&pick(&mut u, tr, "Switch This Point Between Corner and Curve")).expect("switched");
    assert!(curved.shape[1].out.is_some() && curved.shape[0].out.is_none());
    pick(&mut u, middle_of_top, "Select All Points");
    assert_eq!(u.edit.cuts.picks.len(), 4);
    assert_eq!(shape(&pick(&mut u, middle_of_top, "Swap Inside and Outside")).map(|c| c.invert), Some(true));
    let asked = pick(&mut u, middle_of_top, "Delete Every Path");
    assert_eq!(shape(&asked).map(|c| c.shape.len()), Some(0));
    assert!(asked.iter().any(|a| matches!(a, Action::Notify(_))));
    // the button: after the picked point, in the middle of the next line
    u.time_passes();
    u.click(tl);
    u.take();
    let button = u.find("\u{e3d6}");
    u.click(button);
    let added = shape(&u.take()).expect("added");
    assert_eq!(added.shape.len(), 5);
    assert!((added.shape[1].x - 0.5).abs() < 1e-6 && (added.shape[1].y - 0.2).abs() < 1e-6, "{added:?}");
}

/// Mac #150: Footage is the show's store of movies: a heading and a line say so, and its rows' menu
/// has no sound or loop items (those are the Layers rows').
#[test]
fn footage_is_the_store_and_its_menu_has_no_sound_or_loop() {
    let mut u = Ui2::new();
    u.prefs.left_tab = 1;
    for _ in 0..3 { u.frame(vec![]); }
    assert!(!u.find_all("Footage (every movie)").is_empty());
    assert!(!u.find_all("Every movie of the show: import, info, distribution. What plays, and editing, is in Layers.").is_empty());
    let at = in_list(&u, "alpha.mp4");
    u.frame(vec![Event::PointerMoved(at)]);
    for pressed in [true, false] { u.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]); }
    u.frame(vec![]);
    u.frame(vec![]);
    assert!(!u.find_all("Reveal Source in Explorer").is_empty(), "the menu is open");
    assert!(u.find_all("Play This Clip's Sound").is_empty());
    assert!(u.find_all("Loop to This Clip's Length").is_empty());
    // no loop mark in its rows, whichever movie the loop follows (Mac #161): the Layers rows have it
    for id in u.view.clips.iter().map(|c| c.id.clone()).collect::<Vec<_>>() {
        u.view.loop_clip = Some(id);
        u.time_passes();
        assert!(u.find_all(I_REPEAT).iter().all(|q| q.x > 250.0), "{:?}", u.view.loop_clip);
    }
}

/// Mac #152: a right click on the preview chooses the layer under it and opens the layer's menu:
/// clear properties, hide, duplicate, forward / backward, delete (the movie stays in Footage).
#[test]
fn a_right_click_on_the_preview_has_the_layers_menu() {
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::User(1), [960.0, 540.0]));
    u.time_passes();
    u.take();
    let middle = pos2(640.0, 300.0);
    u.frame(vec![Event::PointerMoved(middle)]);
    for pressed in [true, false] { u.frame(vec![Event::PointerButton { pos: middle, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]); }
    u.frame(vec![]);
    u.frame(vec![]);
    assert!(u.take().iter().any(|a| matches!(a, Action::PickLayer(..))), "the layer under the pointer is chosen");
    for words in ["Clear Properties", "Hide", "Duplicate", "Bring Forward", "Send Backward", "Delete Layer… (the movie stays in Footage)"] {
        assert!(!u.find_all(words).is_empty(), "{words}");
    }
    let chosen = u.edit.chosen_layer(&u.view).map(|l| l.id.clone()).expect("a chosen layer");
    let clear = u.find("Clear Properties");
    u.frame(vec![Event::PointerMoved(clear)]);
    for _ in 0..3 { u.frame(vec![]); }
    let all = u.find("All Transforms");
    u.click(all);
    let asked = edits(&u.take());
    assert_eq!(asked, vec![Change::ResetTransform { layer: chosen.clone() }, Change::Corners { layer: chosen.clone(), corners: None }, Change::Mesh { layer: chosen, mesh: vec![] }]);
}

/// Mac #154: the right column is at least as wide as its rows of tools, so Properties is not cut at
/// the left, and the left of its words is inside the column.
#[test]
fn the_right_column_is_wide_enough_for_properties() {
    let mut u = Ui2::new();
    for _ in 0..3 { u.frame(vec![]); }
    let start = u.width - RIGHT_START;
    for word in ["Properties", "Setup", "Guide"] {
        let at = u.find(word);
        assert!(at.x > start, "{word} at {at:?}, the column starts at {start}");
    }
    assert!(!u.find_all("Scale").is_empty() || !u.find_all("Transform").is_empty(), "Properties shows the layer");
}
/// Closed paths (Mac #158): the pen draws an open path, its first point closes it, a click
/// elsewhere then starts another path; a point of another path makes that one edited.
#[test]
fn the_pen_closes_a_path_on_its_first_point_and_draws_another() {
    use crate::show::{Cut, CutPoint};
    let mut u = Ui2::new();
    let p = |x, y| CutPoint { x, y, out: None, inn: None };
    let cut = Cut { id: "k1".into(), name: "Cut".into(), x: 0.0, y: 0.0, w: 1.0, h: 1.0, invert: false, open: false, more: vec![], shape: vec![p(0.2, 0.2), p(0.8, 0.2), p(0.8, 0.8), p(0.2, 0.8)] };
    u.height = 1400.0;
    u.view.clips[0].cuts = vec![cut.clone()];
    u.view.clips[0].cut_uses = vec![0];
    u.view.outputs[0].layers[0].clip_id = u.view.clips[0].id.clone();
    u.view.outputs[0].layers[0].cut = Some("k1".into());  // the layer owns the Slice (Mac #196)
    u.edit.clip = Some(u.view.clips[0].id.clone());
    u.edit.folded.remove("cut");
    u.prefs.left_tab = 1;
    u.frame(vec![]);
    u.frame(vec![]);
    let mut m = u.squares(8.0);
    m.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
    assert_eq!(m.len(), 4, "{m:?}");
    // the picture's place: the square's corners are at 0.2 and 0.8
    let (tl, br) = (m[0], m[3]);
    let size = (br - tl) / 0.6;
    let origin = tl - size * 0.2;
    let at = |x: f32, y: f32| origin + egui::vec2(x * size.x, y * size.y);
    // what the editor asked for becomes the show (as the player does)
    let keep = |u: &mut Ui2| -> Cut {
        let c = u.take().into_iter().filter_map(|a| if let Action::Edit(Change::SetCut { cut, .. }) = a { Some(*cut) } else { None }).last().expect("the Cut changed");
        u.view.clips[0].cuts = vec![c.clone()];
        u.time_passes();
        c
    };
    u.edit.cuts.tool = cuts::Tool::Pen;
    u.take();
    // the square is closed: the pen starts another path, open
    u.click(at(0.05, 0.05));
    let c = keep(&mut u);
    assert_eq!((c.shape.len(), c.more.len(), c.more[0].open), (4, 1, true), "{c:?}");
    assert_eq!(u.edit.cuts.ap, 1);
    u.click(at(0.15, 0.05));
    keep(&mut u);
    u.click(at(0.05, 0.15));
    let c = keep(&mut u);
    assert_eq!((c.more[0].points.len(), c.more[0].open, c.closed_paths().len()), (3, true, 1), "the open path does not cut");
    // its first point closes it
    u.click(at(0.05, 0.05));
    let c = keep(&mut u);
    assert_eq!((c.more[0].points.len(), c.more[0].open, c.closed_paths().len()), (3, false, 2), "{c:?}");
    // a click elsewhere with the pen: a third path
    u.click(at(0.93, 0.93));
    let c = keep(&mut u);
    assert_eq!((c.path_count(), u.edit.cuts.ap), (3, 2));
    // a point of the square (another path) with the arrow: the square is edited, the others stay
    u.edit.cuts.tool = cuts::Tool::Move;
    u.drag(at(0.2, 0.2), at(0.25, 0.25));
    let c = keep(&mut u);
    assert_eq!(u.edit.cuts.ap, 0);
    assert!((c.shape[0].x - 0.25).abs() < 0.02, "{c:?}");
    assert_eq!(c.more.len(), 2);
    assert_eq!(c.more[0].points.len(), 3);
}
/// Mac #167: the Cut's paths on the preview. A press on a point takes it (Shift adds), a drag
/// sends where it goes, a press on the line adds a point there, Delete takes the picked ones;
/// presses elsewhere are the preview's own (choosing a layer).
#[test]
fn the_cut_paths_on_the_preview_take_their_points_and_lines() {
    use crate::editing::{CutOverlay, CutTarget};
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::User(1), [960.0, 540.0]));
    let square = [(0.3f32, 0.3f32), (0.7, 0.3), (0.7, 0.7), (0.3, 0.7)];
    let mut line: Vec<(f32, f32)> = square.to_vec();
    line.push(square[0]);
    let sides = (0..4).flat_map(|s| (1..24).map(move |k| {
        let t = k as f32 / 24.0;
        let (a, b) = (square[s], square[(s + 1) % 4]);
        (0usize, s, t as f64, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
    })).collect();
    u.view.cut_overlay = Some(CutOverlay { paths: vec![(line, false)], points: square.iter().enumerate().map(|(i, q)| (0, i, *q, false)).collect(), handles: vec![], sides });
    u.view.cut_path_on = true;
    u.time_passes();
    u.take();
    let mut m = u.squares(7.0);
    assert_eq!(m.len(), 4, "{m:?}");
    // y up: the first point (0.3, 0.3) is the bottom left one on the screen
    m.sort_by(|a, b| (b.y, a.x).partial_cmp(&(a.y, b.x)).unwrap());
    let first = m[0];
    u.drag(first, first + egui::vec2(20.0, -10.0));
    let asked = u.take();
    assert_eq!(asked.first(), Some(&Action::CutGrab(CutTarget::Point(0, 0), false)), "{asked:?}");
    assert!(asked.iter().any(|a| matches!(a, Action::CutDragTo(..))));
    assert_eq!(asked.last(), Some(&Action::CutRelease));
    assert!(!asked.iter().any(|a| matches!(a, Action::PressLayer(..) | Action::PickLayer(..))), "the layer is not moved too");
    // Shift adds a point
    u.modifiers = Modifiers::SHIFT;
    u.time_passes();
    u.click(m[1]);
    assert!(u.take().iter().any(|a| matches!(a, Action::CutGrab(CutTarget::Point(0, _), true))));
    u.modifiers = Modifiers::NONE;
    // on the line between two points: a point is added there
    u.time_passes();
    u.click(m[0] + (m[1] - m[0]) * 0.5);
    assert!(u.take().iter().any(|a| matches!(a, Action::CutGrab(CutTarget::Side(0, _, _), false))));
    // Delete takes the picked points
    u.edit.delete_wanted = true;
    u.time_passes();
    assert!(u.take().contains(&Action::CutDelete));
    // elsewhere the preview is as always
    u.time_passes();
    let inside = m[0] + (m[3] - m[0]) * 0.5;
    u.click(inside);
    assert!(u.take().iter().any(|a| matches!(a, Action::PickLayer(..))));
}

/// Which seat is being edited, plainly (Mac #188, Akira chose plan 2 on 2026-12-05): a badge in the top
/// row, an orange band with the way back, "Seat B" tags on the panels, and nothing with one seat.
#[test]
fn the_seat_being_edited_is_shown_with_a_way_back() {
    let mut u = Ui2::new();
    u.frame(vec![]);
    assert!(!u.find_all("This PC: Seat B").is_empty(), "this PC's own seat, in grey");
    assert!(u.find_all("Editing Seat A").is_empty());
    u.view.view_seat = Some(("s0".into(), "A".into()));
    u.frame(vec![]);
    u.frame(vec![]);
    assert!(!u.find_all("\u{e3b4} Editing: Seat A").is_empty(), "the badge");
    assert!(!u.find_all("Editing Seat A").is_empty(), "the band");
    assert!(u.find_all("Seat A").len() >= 2, "the tags on the Preview and Layers titles");
    u.take();
    // one way back, the same button on the band and on the Screens row; no other wording (Mac #219)
    assert_eq!(u.find_all("\u{e08a}  Back to Seat B").len(), 2, "the band and the Screens row");
    assert!(u.find_all("Back to this PC's seat").is_empty());
    let back = u.find("\u{e08a}  Back to Seat B");
    u.click(back);
    assert!(u.take().iter().any(|a| matches!(a, Action::ViewSeat(None))), "back to this PC's seat");
    // one seat: nothing
    u.view.view_seat = None;
    u.view.seat_rows.truncate(1);
    u.frame(vec![]);
    assert!(u.find_all("This PC: Seat B").is_empty() && u.find_all("Editing Seat A").is_empty());
}

/// A drag from the empty part under the Layers rows draws a box that picks the rows it touches; Ctrl (or
/// Shift) adds to what was picked (Mac #192).
#[test]
fn a_box_from_under_the_rows_picks_the_layers_it_touches() {
    let mut u = Ui2::new();
    u.frame(vec![]);
    let at = |u: &Ui2, w: &str| *u.find_all(w).iter().find(|q| q.x < 400.0).unwrap_or_else(|| panic!("{w} in Layers"));
    let rows: Vec<Pos2> = ["bravo.mp4", "alpha.mp4", "charlie.mp4"].iter().map(|w| at(&u, w)).collect();
    let (top, low) = (rows.iter().map(|q| q.y).fold(f32::MAX, f32::min), rows.iter().map(|q| q.y).fold(f32::MIN, f32::max));
    let x = rows[0].x;
    // from under the last row up to the first: all three
    u.drag(pos2(x, low + 20.0), pos2(x + 5.0, top));
    assert_eq!(u.edit.layer_picks.picks.len(), 3, "{:?}", u.edit.layer_picks);
    // only the last row: that one alone
    u.time_passes();
    u.drag(pos2(x, low + 20.0), pos2(x + 5.0, low));
    assert!(u.edit.layer_picks.picks.is_empty() && u.edit.layer.is_some(), "{:?}", u.edit.layer_picks);
    let last = u.edit.layer.clone();
    // with Ctrl the box adds the rows it touches to what was picked
    u.time_passes();
    u.modifiers = Modifiers::COMMAND;
    u.drag(pos2(x, low + 20.0), pos2(x + 5.0, (top + low) / 2.0));
    u.modifiers = Modifiers::NONE;
    assert_eq!(u.edit.layer_picks.picks.len(), 2, "{:?}", u.edit.layer_picks);
    assert!(last.is_some_and(|l| u.edit.layer_picks.picks.contains(&l)));
}

/// Mac #221/#223: a box keeps every row it touches picked; with two or more layers picked nothing is chosen for
/// one-layer work (Properties says how many, the preview's frame and switches wait), and two or more movies picked
/// in Footage show no details. One picked again: all back.
#[test]
fn several_picks_mean_nothing_to_adjust() {
    let mut u = Ui2::new();
    u.prefs.right_tab = 0;
    u.frame(vec![]);
    let at = |u: &Ui2, w: &str| *u.find_all(w).iter().find(|q| q.x < 400.0).unwrap_or_else(|| panic!("{w} in Layers"));
    let rows: Vec<Pos2> = ["bravo.mp4", "alpha.mp4", "charlie.mp4"].iter().map(|w| at(&u, w)).collect();
    let (top, low) = (rows.iter().map(|q| q.y).fold(f32::MAX, f32::min), rows.iter().map(|q| q.y).fold(f32::MIN, f32::max));
    let mid = rows.iter().map(|q| q.y).find(|y| *y > top && *y < low).unwrap();
    // a box over the lower two of three: both stay picked, frames later too
    u.drag(pos2(rows[0].x, low + 20.0), pos2(rows[0].x + 5.0, mid));
    u.time_passes();
    u.frame(vec![]);
    assert_eq!(u.edit.layer_picks.picks.len(), 2, "{:?}", u.edit.layer_picks);
    assert!(u.edit.many_layers() && u.edit.one_layer(&u.view).is_none());
    assert!(!u.find_all("2 layers are selected. Select just one to adjust it").is_empty(), "Properties says how many");
    assert!(u.find_all("Opacity").is_empty(), "no properties of one layer");
    // one picked again: the properties are back
    let first = u.edit.layer.clone().unwrap();
    u.edit.choose(first);
    u.frame(vec![]);
    u.frame(vec![]);
    assert!(!u.find_all("Opacity").is_empty());
    // Footage: two movies picked, no details; one, details
    u.prefs.left_tab = 1;
    u.prefs.clip_tab = 1; // the Info tab of the details
    u.edit.clip = Some("c1".into());
    u.edit.clip_picks = Picked { focus: Some("c1".into()), picks: ["c1".to_string(), "c2".to_string()].into_iter().collect() };
    u.frame(vec![]);
    u.frame(vec![]);
    assert!(u.find_all("Frame rate").is_empty(), "no details with two movies picked");
    u.edit.clip_picks = Picked::default();
    u.frame(vec![]);
    u.frame(vec![]);
    assert!(!u.find_all("Frame rate").is_empty(), "details with one");
}
/// Properties has a Layer and a Screen tab (Mac #307): the Screen's card and Edge Blend are on the Screen
/// tab, the tab is kept, and Transform (E) goes back to the Layer tab.
#[test]
fn properties_has_layer_and_screen_tabs() {
    let mut u = Ui2::new();
    (u.prefs.right_tab, u.height) = (0, 1000.0);
    for _ in 0..2 { u.frame(vec![]); }
    assert!(u.find_all("Gamma").is_empty(), "Edge Blend is on the Screen tab");
    // the tabs stand one over the other at the left of what they show (vertical tabs, Mac 2026-12-08)
    let (layer_tab, tab) = (u.find("Layer"), *u.find_all("Screen").first().expect("the Screen tab"));
    assert!(tab.y > layer_tab.y + 10.0 && (tab.x - layer_tab.x).abs() < 4.0, "stacked: {layer_tab:?} {tab:?}");
    u.click(tab);
    assert_eq!(u.prefs.prop_tab, 1);
    u.find("Screen · Display 1");
    u.find("Gamma");
    let at = u.find("Layer"); u.click(at);
    assert_eq!(u.prefs.prop_tab, 0);
    assert!(u.find_all("Gamma").is_empty());
    // Transform (E) on the preview's bar shows where it is controlled
    u.prefs.prop_tab = 1;
    u.edit.layer = Some("l1".into());
    for _ in 0..2 { u.frame(vec![]); }
    let e = u.find("\u{ebe6}"); u.click(e);
    assert_eq!(u.prefs.prop_tab, 0);
}
/// The menu bar is Windows' own menu with the Mac's menus (Akira 2026-12-06): the menus and their access keys, each
/// item does what its key or button does, and Sync ▸ Sync Settings… opens the one window that changes Sync / No-Sync.
#[test]
fn the_menu_bar_has_the_macs_menus() {
    use crate::menu::{self, Cmd, Item};
    let mut u = Ui2::new();
    u.frame(vec![]);
    let m = menu::shown();
    let tops: Vec<String> = m.iter().map(|t| t.text.clone()).collect();
    assert_eq!(tops, ["&File", "&Edit", "&View", "&Screens", "S&ync", "&Help"]);
    let cmd_of = |words: &str| match menu::find(&m, words) { Some(Item::Cmd { cmd, enabled: true, .. }) => cmd.clone(), other => panic!("{words}: {other:?}") };
    for (words, want) in [("Save As…", Action::SaveAs), ("Undo", Action::Undo(false)), ("Keyboard Shortcuts", Action::KeyList), ("Open…", Action::OpenShow), ("Exit", Action::Quit)] {
        menu::choose(cmd_of(words));
        u.frame(vec![]);
        assert_eq!(u.take(), vec![want], "{words}");
    }
    assert!(matches!(menu::find(&m, "Left Column"), Some(Item::Cmd { checked: true, .. })));
    menu::choose(cmd_of("Left Column"));
    u.frame(vec![]);
    assert!(u.prefs.hide_left);
    assert!(matches!(menu::find(&menu::shown(), "Left Column"), Some(Item::Cmd { checked: false, .. })));
    for sub in ["Open Recent Show", "Storage Location", "Send Selected Screen to Display", "Gather All Screens on Display"] {
        assert!(matches!(menu::find(&m, sub), Some(Item::Sub { .. })), "{sub}");
    }
    // in Japanese the access key is in brackets, as Windows apps in Japanese write it
    u.prefs.japanese = true;
    u.frame(vec![]);
    assert_eq!(menu::shown()[0].text, "ファイル(&F)");
    u.prefs.japanese = false;
    assert_eq!(cmd_of("Sync Settings…"), Cmd::SyncWindow);
    menu::choose(Cmd::SyncWindow);
    // a window is measured on its first frame and drawn from the next (egui)
    u.frame(vec![]);
    u.frame(vec![]);
    u.frame(vec![]);
    u.find("Current state");
    u.find("No-Sync (plays on this PC only; nothing goes on the network)");
    // the passphrase part (protocol 2): none on this PC yet, so a new room is made at once and shown
    u.find("Not set. Sync needs a passphrase");
    u.find("Enter a passphrase…");
    let at = u.find("Create a room…"); u.click(at);
    u.frame(vec![]);
    let got = u.take();
    let Some(Action::SavePassphrase(pass)) = got.last() else { panic!("no passphrase saved: {got:?}") };
    assert!(crate::passphrase::is_valid(pass));
    u.find(pass);
    u.find("Copy and close");
}

/// 回帰項目 112 (Mac #344): No-Sync has no roles, so the top bar says No-Sync instead of the switch, also on a follower.
#[test]
fn no_sync_shows_the_word_instead_of_the_role_switch() {
    let mut u = Ui2::new();
    for master in [true, false] {
        u.view.is_master = master;
        u.view.sync_live = false;
        u.frame(vec![]);
        u.find("No-Sync");
        assert!(u.find_all("Master").is_empty(), "no role switch in No-Sync (master {master})");
    }
    u.view.sync_live = true;
    u.view.is_master = true; // (the loop above ended on a follower)
    u.width = 1900.0; // room for the whole top bar (the version label and the pull-down)
    u.frame(vec![]);
    // Sync: the role as a pull-down (Akira 2026-12-07)
    u.frame(vec![]);
    let all = u.texts_right_of(f32::MIN);
    let word = all.iter().find(|w| w.starts_with("Master")).unwrap_or_else(|| panic!("no Master pull-down; texts: {all:?}")).clone();
    let at = u.find(&word);
    u.click(at);
    let f = u.find("Follower");
    u.click(f);
    assert_eq!(u.take(), vec![Action::SetMaster(false)]);
}

/// Sync says how many machines are seen, never "connected" alone, and what goes on the network (Akira 2026-12-07).
#[test]
fn sync_state_counts_the_machines_seen() {
    let mut v = sample_view();
    let p = Ui2::new().prefs;
    v.sync_live = true;
    assert!(sync_state(&v, &p, true).contains("no other device seen yet"));
    v.others_seen = 2;
    assert_eq!(sync_state(&v, &p, true), "Sync (connected to 2 other devices)");
    assert!(sync_network_note(&p).contains("multicast"));
}

/// The Duration heading and the durations below it end at the same place, right-aligned (Mac #355, #363).
#[test]
fn the_duration_heading_lines_up_with_its_values() {
    let mut u = Ui2::new();
    u.frame(vec![]);
    let right = |u: &Ui2, word: &str| u.shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.text() == word => Some(t.pos.x + t.galley.rect.right()), _ => None }).unwrap_or_else(|| panic!("'{word}' is not shown"));
    let head = right(&u, "Duration");
    for value in ["0:04.0", "0:10.0", "0:07.0"] {
        let at = right(&u, value);
        assert!((head - at).abs() <= 1.5, "Layers: heading ends at {head}, {value} at {at}");
    }
}

/// Every icon drawn on a framed button sits in the button's middle: the middle of its drawn pixels
/// (ink) is within 1 px of the frame's middle, both ways (Akira 2026-12-07, as Mac #359's IconCentreTests).
/// The play triangle is measured from halfway between its box and its weight.
#[test]
fn icons_sit_in_the_middle_of_their_buttons() {
    let mut u = Ui2::new();
    u.view.sync_live = true;
    u.width = 1900.0;
    u.frame(vec![]);
    u.frame(vec![]);
    let (mut rects, mut glyphs) = (vec![], vec![]);
    fn walk(s: &Shape, rects: &mut Vec<Rect>, glyphs: &mut Vec<(String, Rect)>) {
        match s {
            Shape::Rect(r) if r.fill.a() > 0 && (16.0..=70.0).contains(&r.rect.width()) && (16.0..=50.0).contains(&r.rect.height()) => rects.push(r.rect),
            Shape::Text(t) => {
                let text = t.galley.text();
                let mut c = text.chars();
                if let (Some(ch), None) = (c.next(), c.next()) {
                    if ('\u{e000}'..='\u{f8ff}').contains(&ch) && t.galley.mesh_bounds.is_positive() {
                        glyphs.push((text.to_string(), t.galley.mesh_bounds.translate(t.pos.to_vec2())));
                    }
                }
            }
            Shape::Vec(v) => for s in v { walk(s, rects, glyphs) },
            _ => {}
        }
    }
    for c in &u.shapes { walk(&c.shape, &mut rects, &mut glyphs); }
    let mut report = vec![];
    let mut bad = 0;
    for (g, ink) in &glyphs {
        let Some(frame) = rects.iter().filter(|r| r.contains(ink.center())).min_by(|a, b| a.area().total_cmp(&b.area())) else { continue };
        let want_x = if g == I_PLAY { frame.center().x + ink.width() / 12.0 } else { frame.center().x };
        let (dx, dy) = (ink.center().x - want_x, ink.center().y - frame.center().y);
        if dx.abs() > 1.0 || dy.abs() > 1.0 { bad += 1; }
        report.push(format!("U+{:04X} in {:.0}x{:.0} at ({:.0},{:.0}): dx {dx:+.2} dy {dy:+.2}", g.chars().next().unwrap() as u32, frame.width(), frame.height(), frame.min.x, frame.min.y));
    }
    assert!(!report.is_empty(), "no icon on a framed button was found");
    assert!(bad == 0, "{bad} icons are off by more than 1 px:\n{}", report.join("\n"));
}

/// Mac #361: a movie let go over the preview's picture is a new layer that starts where it was dropped
/// (from the picture's middle, in Screen widths and heights, y up, within ±0.5).
#[test]
fn a_movie_dropped_on_the_preview_is_a_layer_where_it_lands() {
    let mut u = Ui2::new();
    let id = u.view.clips[0].id.clone();
    let mut out = vec![];
    let pic = Rect::from_min_size(pos2(100.0, 100.0), egui::vec2(200.0, 100.0));
    drop_on_preview(&u.prefs, &u.view, &mut u.edit, &mut out, &id, pic, pos2(250.0, 125.0));
    let asked: Vec<Change> = out.iter().filter_map(|a| if let Action::Edit(c) = a { Some(c.clone()) } else { None }).collect();
    match asked.as_slice() {
        [Change::AddLayers { layers, at: Some((x, y)), .. }] => {
            assert_eq!(layers.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), [id.as_str()]);
            assert!((x - 0.25).abs() < 1e-6 && (y - 0.25).abs() < 1e-6, "{x} {y}");
        }
        other => panic!("{other:?}"),
    }
}

/// Akira 2026-12-07: a layer chosen in the preview is deleted with Delete, asked first by default (the same
/// question as the Layers list, with "Don't ask again"; Ctrl+Z brings it back).
#[test]
fn delete_takes_the_layer_chosen_in_the_preview() {
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::User(1), [960.0, 540.0]));
    u.time_passes();
    u.click(pos2(640.0, 300.0));
    assert!(u.take().iter().any(|a| matches!(a, Action::PickLayer(..))));
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    let q = u.edit.question.as_ref().expect("asked before the layer goes");
    assert!(q.title.starts_with("Delete layer"), "{}", q.title);
}

/// Akira 2026-12-07 「通常考えられる操作はすべて」 (Mac #371): Ctrl+A, Esc, Shift+↑ ↓, Home / End, F2, Ctrl+D in Layers.
#[test]
fn the_layers_list_takes_the_usual_keys() {
    let mut u = Ui2::new();
    u.frame(vec![]);
    u.frame(vec![]);
    let ids: Vec<String> = u.view.shown().unwrap().layers.iter().map(|l| l.id.clone()).collect();
    // nothing pressed in a list yet: the keys are not the lists'
    u.edit.list_cmds.push(ListCmd::Clear);
    u.frame(vec![]);
    let a = in_list(&u, "alpha.mp4");
    u.click(a);
    u.take();
    let first = u.edit.layer.clone().unwrap();
    // Ctrl+A: every layer
    u.edit.select_all_wanted = true;
    u.frame(vec![]);
    assert_eq!(u.edit.layer_picks.picks.len(), ids.len(), "{:?}", u.edit.layer_picks);
    // Esc: nothing chosen, and the list still takes the keys
    assert!(u.edit.list_has_choice());
    u.edit.list_cmds.push(ListCmd::Clear);
    u.frame(vec![]);
    assert!(!u.edit.list_has_choice() && u.edit.list_takes_arrows());
    assert!(u.edit.layer_picks.picks.is_empty());
    // Home, then Shift+↓ twice: the first three rows
    u.edit.list_cmds.push(ListCmd::Edge { last: false, shift: false });
    u.frame(vec![]);
    assert_eq!(u.edit.layer.as_deref(), Some(ids[0].as_str()));
    u.edit.list_cmds.extend([ListCmd::Extend(1), ListCmd::Extend(1)]);
    u.frame(vec![]);
    assert_eq!(u.edit.layer_picks.picks.len(), 3.min(ids.len()), "{:?}", u.edit.layer_picks);
    // End: the last row alone
    u.edit.list_cmds.push(ListCmd::Edge { last: true, shift: false });
    u.frame(vec![]);
    assert_eq!((u.edit.layer.as_deref(), u.edit.layer_picks.picks.len()), (ids.last().map(|s| s.as_str()), 0));
    // F2: its name is typed
    u.edit.list_cmds.push(ListCmd::Rename);
    u.frame(vec![]);
    assert_eq!(u.edit.renaming.as_ref().map(|r| r.0.clone()), ids.last().cloned());
    u.edit.renaming = None;
    u.frame(vec![]);
    // Ctrl+D: duplicated, as one step
    u.take();
    u.edit.list_cmds.push(ListCmd::Duplicate);
    u.frame(vec![]);
    assert!(matches!(edits(&u.take()).as_slice(), [Change::DuplicateLayer { .. }]));
    let _ = first;
}

/// Mac #371: Ctrl+A, Shift+↓, Esc in Footage; Ctrl+C there, then Ctrl+V in Layers: those movies as new layers.
#[test]
fn footage_rows_take_the_keys_and_paste_into_layers_as_new_layers() {
    let mut u = Ui2::new();
    u.prefs.left_tab = 1;
    u.frame(vec![]);
    u.frame(vec![]);
    let a = in_list(&u, "alpha.mp4");
    u.click(a);
    u.take();
    assert!(u.edit.clip.is_some());
    u.edit.select_all_wanted = true;
    u.frame(vec![]);
    assert_eq!(u.edit.clip_picks.picks.len(), u.view.clips.len());
    u.edit.list_cmds.push(ListCmd::Clear);
    u.frame(vec![]);
    assert!(u.edit.clip.is_none() && u.edit.clip_picks.picks.is_empty());
    // Ctrl+V reads Explorer's files only from Footage (or no list)
    assert!(u.edit.pastes_files());
    let a = in_list(&u, "alpha.mp4");
    u.click(a);
    u.edit.list_cmds.push(ListCmd::Extend(1));
    u.frame(vec![]);
    assert_eq!(u.edit.clip_picks.picks.len(), 2);
    u.edit.copy_wanted = true;
    u.frame(vec![]);
    assert_eq!(u.edit.copied_clips.len(), 2);
    // into Layers
    u.prefs.left_tab = 0;
    u.frame(vec![]);
    u.frame(vec![]);
    let row = in_list(&u, "charlie.mp4");
    u.click(row);
    u.take();
    assert!(!u.edit.pastes_files());
    u.edit.paste_wanted = true;
    u.frame(vec![]);
    let done = edits(&u.take());
    assert!(matches!(done.as_slice(), [Change::AddLayers { layers, .. }] if layers.len() == 2), "{done:?}");
}

/// The screen-shaped full-screen marks under the preview, top first (the rows', then the heading's switch).
fn full_marks(u: &Ui2) -> Vec<Pos2> {
    fn walk(s: &Shape, out: &mut Vec<Pos2>) {
        match s {
            Shape::Rect(r) if (r.rect.width() - 26.0).abs() < 0.1 && (r.rect.height() - 20.0).abs() < 0.1 && r.corner_radius.nw == 5 && r.stroke.width >= 1.0 => out.push(r.rect.center()),
            Shape::Vec(v) => for s in v { walk(s, out) },
            _ => {}
        }
    }
    let mut out = vec![];
    for c in &u.shapes { walk(&c.shape, &mut out); }
    // the rows' own marks are at the right end of the Status area, past where below() looks
    out.retain(|p| p.x > 250.0 && p.y > 450.0);
    out.sort_by(|a, b| a.y.total_cmp(&b.y));
    out
}

/// Mac #370 / #381 (Akira 2026-12-07): each Screen row has its own full-screen mark; the mark beside the title
/// makes every Screen of the seat full screen and back (half filled while some are); only with two or more Screens.
#[test]
fn one_switch_makes_every_screen_full_screen() {
    let mut u = Ui2::new();
    // room for the rows, the title and the chosen Screen's settings
    (u.height, u.prefs.status_height) = (900.0, 420);
    u.ctx.memory_mut(|m| *m = Default::default());   // the panel takes the new height
    u.time_passes();
    assert_eq!(full_marks(&u).len(), 1, "one Screen: its row's mark, no switch");
    assert!(u.find_all("Full Screen (F)").is_empty() && u.find_all("All Screens Full Screen").is_empty(), "no checkboxes");
    let mut two = u.view.outputs[0].clone();
    (two.id, two.name, two.display, two.full) = ("o2".into(), "Wall".into(), 1, false);
    u.view.outputs.push(two);
    u.time_passes();
    let marks = full_marks(&u);
    assert_eq!(marks.len(), 3, "{marks:?}");
    // the heading band's mark is on top (Mac #446); a row's own mark: that Screen only, the row is not chosen
    u.click(marks[2]);
    assert_eq!(u.take(), vec![Action::ScreenFull("o2".into(), true)]);
    u.click(marks[0]);
    assert_eq!(u.take(), vec![Action::SetAllFull(true)]);
    u.view.outputs[1].full = true;
    u.time_passes();
    let marks = full_marks(&u);
    u.click(marks[0]);
    assert_eq!(u.take(), vec![Action::SetAllFull(true)], "some are full (half filled): all of them");
    for o in &mut u.view.outputs { o.full = true; }
    u.time_passes();
    let marks = full_marks(&u);
    u.click(marks[0]);
    assert_eq!(u.take(), vec![Action::SetAllFull(false)]);
}

/// Mac #412: the Screens heading holds only the all-screens switch: no seat name, no Seat Map button (seats are
/// reached by the Seat Map's pencils).
#[test]
fn the_screens_heading_has_no_seat_name_or_seat_map_button() {
    let mut u = Ui2::new();
    u.time_passes();
    assert!(u.find_all("Seat B").into_iter().all(|p| p.y < 450.0), "no seat name in Screens");
    assert!(u.find_all("\u{e464}").into_iter().all(|p| !(p.x > 250.0 && p.x < 900.0 && p.y > 450.0)), "no Seat Map button in Screens");
}

/// Mac #412: choosing another Screen leaves no Layer chosen, also on coming back.
#[test]
fn another_screen_leaves_no_layer_chosen() {
    let mut u = Ui2::new();
    (u.height, u.prefs.status_height) = (900.0, 420);
    u.ctx.memory_mut(|m| *m = Default::default());
    let mut two = u.view.outputs[0].clone();
    (two.id, two.name, two.display) = ("o2".into(), "Wall".into(), 1);
    u.view.outputs.push(two);
    u.time_passes();
    u.edit.layer = Some("1".into());
    let wall = below(&u, "2  Wall");
    u.click(wall);
    assert!(u.take().contains(&Action::SelectScreen("o2".into())));
    assert!(u.edit.layer.as_deref().is_none_or(str::is_empty), "no Layer chosen on the other Screen");
}

/// Mac #166: a drag down the eye column gives every row it passes the first row's new state; the rows do not move.
#[test]
fn a_drag_down_the_eyes_hides_every_row_it_passes() {
    let mut u = Ui2::new();
    u.frame(vec![]);
    u.frame(vec![]);
    let mut eyes: Vec<Pos2> = u.find_all(I_EYE).into_iter().filter(|p| p.x < 250.0).collect();
    eyes.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert!(eyes.len() >= 3, "{eyes:?}");
    u.take();
    u.drag(eyes[0], eyes[2]);
    let done = edits(&u.take());
    let hidden: Vec<&Change> = done.iter().filter(|c| matches!(c, Change::Visible { on: false, .. })).collect();
    assert_eq!(hidden.len(), 3, "{done:?}");
    assert!(!done.iter().any(|c| matches!(c, Change::MoveLayer { .. } | Change::DropLayer { .. })), "{done:?}");
}

/// Akira 2026-12-07 ("runway04_m…", Mac #395): the Audio tab shows each movie's whole name.
#[test]
fn the_sound_list_shows_whole_names() {
    let mut u = Ui2::new();
    let long = "runway04_mask_round_854x480_4s_long_name.mp4";
    u.view.sounds[2].name = long.into();
    u.prefs.bottom_tab = 3;
    u.time_passes();
    below(&u, long);
}

/// Mac #381: each seat in the Seat Map has a pencil that shows its Screens and Layers here; the one shown is lit
/// and does nothing; this PC's own seat goes back to it.
#[test]
fn a_seat_map_pencil_shows_that_seat() {
    let mut u = open_seats(true);
    let mut pens: Vec<Pos2> = u.find_all("\u{e3b4}").into_iter().filter(|p| p.y > 300.0).collect();
    pens.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(pens.len(), 2, "{pens:?}");
    u.click(pens[0]);
    assert_eq!(u.take(), vec![Action::ViewSeat(Some("s0".into()))]);
    u.time_passes();
    u.click(pens[1]);
    assert!(u.take().is_empty(), "the seat shown now");
    // another seat shown: B's pencil goes back to this PC's own
    u.view.map.as_mut().unwrap().shown = "A".into();
    u.time_passes();
    u.click(pens[1]);
    assert_eq!(u.take(), vec![Action::ViewSeat(None)]);
}

/// Mac #381: the top bar never cuts words to "…": the version is whole, and without room the state is its dot alone.
#[test]
fn the_top_bar_cuts_no_words() {
    let mut u = Ui2::new();
    let long = "Playing in sync with the master — 3 machines, error 0.4 ms, loop 2 of 12, all screens full screen";
    u.view.headline = long.into();
    // wide enough for the long words next to the six workspace icons
    u.width = 1700.0;
    u.time_passes();
    assert!(u.uncut(long), "room enough: the whole words");
    u.width = 760.0;
    for _ in 0..3 { u.frame(vec![]); }
    assert!(u.find_all(long).is_empty(), "no room: the dot alone");
    assert!(u.uncut(&crate::version_label()), "the version is whole");
    assert!(!u.shapes.iter().any(|c| matches!(&c.shape, Shape::Text(t) if t.galley.text().contains(long) && t.galley.text() != long)));
    // No-Sync is a button that opens Sync Settings
    u.width = 1360.0;
    u.time_passes();
    let no_sync = u.find("No-Sync");
    u.click(no_sync);
    u.time_passes();
    assert!(!u.find_all("Sync Settings").is_empty());
}

/// NAKA-MOUSE 2026-12-09 (0.4.4): beside the six workspace icons the "Waiting for the master" words became the dot
/// alone. The icons fold into one menu first, so the headline stays whole where both cannot fit.
#[test]
fn the_headline_wins_over_the_workspace_icons() {
    let mut u = Ui2::new();
    let waiting = "Waiting for the master ・ open SyncPlayer on the master";
    u.view.headline = waiting.into();
    u.width = 1150.0;
    u.time_passes();
    assert!(u.uncut(waiting), "the whole words beside the folded icons");
    assert!(u.uncut(&crate::version_label()), "the version is whole");
}

/// Mac (Akira 2026-12-07): no "Current / Loop" caption over the two times; they are drawn larger (17 pt).
#[test]
fn the_two_times_have_no_caption_and_are_large() {
    let u = Ui2::new();
    assert!(u.find_all("Current / Loop").is_empty() && u.find_all("位置 / ループ").is_empty(), "no caption");
    fn walk(s: &Shape, out: &mut Vec<f32>) {
        match s {
            Shape::Text(t) if t.galley.text().contains(':') => out.extend(t.galley.job.sections.iter().map(|x| x.format.font_id.size)),
            Shape::Vec(v) => for s in v { walk(s, out) },
            _ => {}
        }
    }
    let mut sizes = vec![];
    for c in &u.shapes { walk(&c.shape, &mut sizes); }
    assert!(sizes.iter().any(|s| (*s - 17.0).abs() < 0.01), "{sizes:?}");
}

/// Mac #412 (Akira 2026-12-07): no full-screen button at the end of the preview bar; full screen is on the Screens rows.
#[test]
fn the_preview_bar_has_no_full_screen_button() {
    let u = Ui2::new();
    assert!(u.find_all("\u{e1d0}").is_empty());
}

/// Mac (Akira 2026-12-07): the preview grid's spacing is a pulldown of set steps, not typed.
#[test]
fn the_grid_spacing_is_chosen_from_a_pulldown() {
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::default(), [960.0, 540.0]));
    u.prefs.preview_grid = true;
    u.time_passes();
    let menu = u.find(&format!("10%  {I_CARET_DOWN}"));
    u.click(menu);
    u.frame(vec![]);
    for s in ["2%", "5%", "12.5%", "20%", "25%", "50%"] { assert_eq!(u.find_all(s).len(), 1, "{s}"); }
    let pick = u.find("25%");
    u.click(pick);
    assert_eq!(u.prefs.grid_percent, 25.0);
}

/// Mac (Akira 2026-12-07): the Audio tab opens with a band for the whole seat's sound over the movies' rows.
#[test]
fn the_audio_tab_has_a_band_for_the_whole_sound() {
    let mut u = Ui2::new();
    u.prefs.bottom_tab = 3;
    u.time_passes();
    let band = u.find("Whole (all of this seat's Screens)");
    assert!(u.find_all("bravo.mp4").iter().any(|p| p.y > band.y + 10.0), "the rows under the band");
    assert!(u.find_all("Audio").len() >= 2, "the tab's name and the band's title");
}

/// Mac #379: the transform frame's points: a corner scales about the opposite one, an edge stretches, Ctrl pins,
/// Alt scales about the middle, Shift on an edge keeps the proportions.
#[test]
fn the_transform_frame_takes_its_points() {
    use crate::editing::FrameGrab;
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::default(), [960.0, 540.0]));
    let pts = vec![(0.25, 0.25), (0.75, 0.25), (0.75, 0.75), (0.25, 0.75), (0.5, 0.25), (0.75, 0.5), (0.5, 0.75), (0.25, 0.5)];
    u.view.editing = Some(crate::editing::Drawing { mode: crate::handles::Mode::Corners, lines: vec![], points: pts.clone(), chosen: 0, knobs_from: None, always: true });
    u.frame(vec![]);
    u.frame(vec![]);
    let at = u.edit.preview_picture.expect("a picture");
    let on = |q: (f32, f32)| pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    // white squares, not the yellow circles
    assert!(u.circles(4.0, 6.0).is_empty(), "no circles on the frame");
    for (k, held, want) in [(0, Modifiers::NONE, FrameGrab::Fit), (0, Modifiers::CTRL, FrameGrab::Pin), (0, Modifiers::ALT, FrameGrab::Centre),
        (5, Modifiers::NONE, FrameGrab::Edge), (5, Modifiers::SHIFT, FrameGrab::Fit), (5, Modifiers::CTRL, FrameGrab::Pin)] {
        u.time_passes();
        u.take();
        u.modifiers = held;
        u.drag(on(pts[k]), on(pts[k]) + egui::vec2(20.0, 10.0));
        u.modifiers = Modifiers::NONE;
        let asked = u.take();
        assert!(asked.iter().any(|a| matches!(a, Action::PressFrame(kk, g, ..) if *kk == k && *g == want)), "{k} {held:?}: {asked:?}");
        assert!(asked.iter().any(|a| matches!(a, Action::DragLayer(..))) && asked.contains(&Action::ReleaseLayer), "{asked:?}");
        assert!(!asked.iter().any(|a| matches!(a, Action::PressLayer(..) | Action::PickLayer(..) | Action::MovePoint(..))), "{asked:?}");
    }
}

/// Mac #379: a rectangle from empty space picks every layer it touches; Ctrl-click takes one out; the group's menu
/// spreads them over the Screen.
#[test]
fn a_rectangle_picks_layers_and_they_spread() {
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::default(), [960.0, 540.0]));
    let quad = |x0: f32, y0: f32, x1: f32, y1: f32| [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    u.view.boxes = vec![("l1".into(), quad(0.1, 0.6, 0.3, 0.9)), ("l2".into(), quad(0.4, 0.6, 0.6, 0.9)), ("l3".into(), quad(0.7, 0.1, 0.9, 0.3))];
    u.frame(vec![]);
    u.frame(vec![]);
    let at = u.edit.preview_picture.expect("a picture");
    let on = |q: (f32, f32)| pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    u.take();
    u.drag(on((0.05, 0.95)), on((0.5, 0.5)));
    let mut picked: Vec<String> = u.edit.layer_picks.picks.iter().cloned().collect();
    picked.sort();
    assert_eq!(picked, ["l1", "l2"], "the rectangle's layers");
    assert!(u.take().contains(&Action::Chosen));
    assert!(!u.shapes.is_empty());
    // Ctrl-click on a picked one takes it out: one is left, a plain choice
    u.time_passes();
    u.modifiers = Modifiers::CTRL;
    u.click(on((0.5, 0.75)));
    u.modifiers = Modifiers::NONE;
    assert!(u.edit.layer_picks.picks.is_empty());
    assert_eq!(u.edit.chosen_id(), Some("l1"));
    // Shift and a rectangle from empty space adds
    u.time_passes();
    u.modifiers = Modifiers::SHIFT;
    u.drag(on((0.65, 0.35)), on((0.95, 0.05)));
    u.modifiers = Modifiers::NONE;
    let mut picked: Vec<String> = u.edit.layer_picks.picks.iter().cloned().collect();
    picked.sort();
    assert_eq!(picked, ["l1", "l3"]);
}

/// Mac (Preview thread, Akira 2026-12-07): each Audio row names the Screens using that movie, small, as "Screen 1・2".
#[test]
fn the_audio_rows_name_the_screens_using_them() {
    assert_eq!(join_screen_names(&["Screen 1", "Screen 2"]), "Screen 1・2");
    assert_eq!(join_screen_names(&["Screen 1", "Wall"]), "Screen 1・Wall");
    let mut u = Ui2::new();
    let mut two = u.view.outputs[0].clone();
    (two.id, two.name) = ("o2".into(), "Screen 2".into());
    two.layers.truncate(1);
    u.view.outputs.push(two);
    u.prefs.bottom_tab = 3;
    u.time_passes();
    assert_eq!(u.find_all("Screen 1・2").len(), 1, "the movie on both Screens");
    assert!(u.find_all("Screen 1").iter().filter(|p| p.y > 450.0).count() >= 2, "the movies on Screen 1 only");
}

/// Mac #412 / #423: on the chosen (green) Screens row the full-screen mark and the Display words take the row's
/// text colour, so they read there; the mark is never filled (the arrows tell the state).
#[test]
fn a_full_mark_shows_on_the_chosen_row() {
    let mut u = Ui2::new();
    (u.height, u.prefs.status_height) = (900.0, 420);
    u.ctx.memory_mut(|m| *m = Default::default());
    u.view.outputs[0].full = true;
    u.time_passes();
    fn walk(s: &Shape, out: &mut Vec<(Rect, egui::Color32, egui::Color32)>) {
        match s {
            Shape::Rect(r) => out.push((r.rect, r.fill, r.stroke.color)),
            Shape::Vec(v) => for s in v { walk(s, out) },
            _ => {}
        }
    }
    let mut rects = vec![];
    for c in &u.shapes { walk(&c.shape, &mut rects); }
    let mark = full_marks(&u)[0];
    let outline = rects.iter().find(|(r, _, _)| (r.width() - 26.0).abs() < 0.1 && (r.height() - 20.0).abs() < 0.1 && r.center().distance(mark) < 1.0).expect("the mark");
    assert_eq!(outline.1, egui::Color32::TRANSPARENT, "not filled");
    let row = rects.iter().filter(|(r, f, _)| r.contains(mark) && r.width() > 100.0 && *f != egui::Color32::TRANSPARENT).min_by(|a, b| a.0.area().total_cmp(&b.0.area())).expect("the chosen row's fill");
    assert_ne!(outline.2, row.1, "the mark's line differs from the row it sits on");
    let words = format!("Display 1 (1920×1080)  {I_CARET_DOWN}");
    fn color_of(u: &Ui2, word: &str) -> Option<egui::Color32> {
        fn walk(s: &Shape, word: &str) -> Option<egui::Color32> {
            match s {
                Shape::Text(t) if t.galley.text() == word => Some(t.galley.job.sections[0].format.color),
                Shape::Vec(v) => v.iter().find_map(|s| walk(s, word)),
                _ => None,
            }
        }
        u.shapes.iter().find_map(|c| walk(&c.shape, word))
    }
    let ink = color_of(&u, &words).expect("the row's Display pulldown");
    assert_ne!(ink, row.1, "the Display words read on the green row");
}

/// Mac #423: Ctrl / Shift click picks several Screens; their right-click menu acts on all of them, and deleting
/// them is one question and one step.
#[test]
fn several_screens_are_picked_and_changed_together() {
    let mut u = Ui2::new();
    (u.height, u.prefs.status_height) = (900.0, 420);
    u.ctx.memory_mut(|m| *m = Default::default());
    for (id, name) in [("o2", "Wall"), ("o3", "Floor")] {
        let mut s = u.view.outputs[0].clone();
        (s.id, s.name) = (id.into(), name.into());
        u.view.outputs.push(s);
    }
    u.time_passes();
    let wall = below(&u, "2  Wall");
    u.modifiers = Modifiers::COMMAND;
    u.click(wall);
    u.modifiers = Modifiers::NONE;
    assert!(!u.take().iter().any(|a| matches!(a, Action::SelectScreen(_))), "Ctrl picks; the chosen Screen stays");
    let mut picked: Vec<String> = u.edit.screen_picks.picks.iter().cloned().collect();
    picked.sort();
    assert_eq!(picked, ["o1", "o2"]);
    u.time_passes();
    let wall = below(&u, "2  Wall");
    u.right_click(wall);
    assert!(!u.find_all("2 Screens").is_empty(), "the group's menu");
    let hide = u.find("Hide Windows");
    u.click(hide);
    assert_eq!(u.take(), vec![Action::HideScreens(vec!["o1".into(), "o2".into()], true)]);
    // the same two, deleted together after one question
    u.time_passes();
    let wall = below(&u, "2  Wall");
    u.right_click(wall);
    let del = u.find("Delete 2 Screens…");
    u.click(del);
    assert!(edits(&u.take()).is_empty(), "it asks first");
    assert_eq!(answer(&mut u, "Delete"), vec![Change::RemoveScreens { screens: vec!["o1".into(), "o2".into()] }]);
}

/// Mac #419: each Screens row has an eye at its left end (that Screen's window hidden / shown); the heading's eye does
/// all of them (shows them all while some are hidden).
#[test]
fn the_screens_eyes_hide_and_show_windows() {
    let mut u = Ui2::new();
    (u.height, u.prefs.status_height) = (900.0, 420);
    u.ctx.memory_mut(|m| *m = Default::default());
    let mut two = u.view.outputs[0].clone();
    (two.id, two.name, two.display) = ("o2".into(), "Wall".into(), 1);
    u.view.outputs.push(two);
    u.time_passes();
    let mut eyes: Vec<Pos2> = u.find_all(I_EYE).into_iter().filter(|p| p.x > 250.0 && p.y > 450.0).collect();
    eyes.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(eyes.len(), 3, "the heading band (on top, Mac #446) and two rows: {eyes:?}");
    u.click(eyes[2]);
    assert_eq!(u.take(), vec![Action::HideScreens(vec!["o2".into()], true)], "the row's eye: that Screen only, not chosen");
    u.click(eyes[0]);
    assert_eq!(u.take(), vec![Action::HideScreens(vec!["o1".into(), "o2".into()], true)]);
    u.view.outputs[1].hidden = true;
    u.time_passes();
    let off = u.find_all(I_EYE_OFF).into_iter().find(|p| p.x > 250.0 && p.y > 450.0).expect("the hidden one's eye");
    u.click(off);
    assert_eq!(u.take(), vec![Action::HideScreens(vec!["o2".into()], false)]);
    let head = u.find_all(I_EYE).into_iter().filter(|p| p.x > 250.0 && p.y > 450.0).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    u.click(head);
    assert_eq!(u.take(), vec![Action::HideScreens(vec!["o2".into()], false)], "some hidden: all shown");
}

/// Mac (Akira 2026-12-08): the loop-length menu by the times lists only the movies on this seat's Layers (and
/// "Longest Clip"), not the whole Footage.
#[test]
fn the_loop_menu_lists_only_the_movies_on_layers() {
    let mut u = Ui2::new();
    u.view.outputs[0].layers.retain(|l| l.clip_id != "c3");
    u.time_passes();
    let arrow = u.find_all(I_CARET_DOWN).into_iter().filter(|p| p.y < 120.0 || p.y > 600.0).find(|p| u.find_all("Loop Together").iter().any(|q| (q.y - p.y).abs() < 20.0)).expect("the loop menu's arrow");
    u.click(arrow);
    u.frame(vec![]);
    assert!(!u.find_all("Longest Clip").is_empty());
    assert!(u.find_all("bravo.mp4  0:04.0").len() == 1 && u.find_all("alpha.mp4  0:10.0").len() == 1, "the movies on the layers");
    assert!(u.find_all("charlie.mp4  0:07.0").is_empty(), "not on a layer: not listed");
}

/// Mac #424: Footage as a list or as icons (first frames in a grid), switched by two icons over it; the icons are
/// picked, ordered by name or duration and sized as the Mac's; the choice is the PC's own (Prefs).
#[test]
fn footage_shows_as_icons() {
    let mut u = Ui2::new();
    u.prefs.left_tab = 1;
    u.time_passes();
    let icons = u.find("\u{e464}");
    u.click(icons);
    assert!(u.prefs.footage_icons);
    u.time_passes();
    // a grid: two movies side by side at the first size
    let (a, b) = (u.find("alpha.mp4"), u.find("bravo.mp4"));
    assert!((a.y - b.y).abs() < 2.0, "{a:?} {b:?}");
    u.click(b);
    assert_eq!(u.edit.clip.as_deref(), Some("c1"));
    // ordered by duration from the menu
    let menu = u.find(&format!("Show Order  {I_CARET_DOWN}"));
    u.click(menu);
    u.frame(vec![]);
    let pick = u.find("By Duration");
    u.click(pick);
    assert_eq!(u.edit.clip_sort.map(|s| s.key), Some(crate::lists::Key::Length));
    u.time_passes();
    let (bravo, charlie) = (u.find("bravo.mp4"), u.find("charlie.mp4"));
    assert!(bravo.x < charlie.x || bravo.y < charlie.y, "4 s before 7 s");
    // back to the list
    let list = u.find("\u{e2f2}");
    u.click(list);
    assert!(!u.prefs.footage_icons);
}

/// Mac #429: each Layers row shows its movie's first frame (a 16:9 box 24 high) before the name; the picture
/// button under the list hides them and shows them again.
#[test]
fn layers_rows_show_a_small_picture_with_a_switch() {
    fn boxes(u: &Ui2, high: f32) -> Vec<Pos2> {
        fn walk(s: &Shape, size: egui::Vec2, out: &mut Vec<Pos2>) {
            match s {
                Shape::Rect(r) if (r.rect.size() - size).length() < 0.1 && r.fill == Color32::BLACK => out.push(r.rect.center()),
                Shape::Vec(v) => for s in v { walk(s, size, out) },
                _ => {}
            }
        }
        let mut out = vec![];
        for c in &u.shapes { walk(&c.shape, crate::panels::layer_thumb_box(high), &mut out); }
        out.retain(|p| p.x < 250.0);
        out
    }
    let mut u = Ui2::new();
    u.time_passes();
    assert!(boxes(&u, 24.0).is_empty(), "off: no pictures");
    u.prefs.layer_thumbs = true;
    u.time_passes();
    let shown = boxes(&u, 24.0);
    assert_eq!(shown.len(), 3, "one picture a row");
    let name = u.find_all("bravo.mp4").into_iter().find(|p| p.x < 250.0).expect("the row's name");
    assert!(shown.iter().any(|b| (b.y - name.y).abs() < 8.0 && b.x < name.x), "the picture is before the name");
    // Mac #438: their size, 16 to 40 high (40 at most, Mac 2026-12-08); the rows grow with them
    assert_eq!(crate::panels::layer_thumb_box(64.0).y, 40.0, "a larger saved size is held to 40");
    let first = u.find_all("bravo.mp4").into_iter().find(|p| p.x < 250.0).unwrap();
    let last = u.find_all("charlie.mp4").into_iter().find(|p| p.x < 250.0).unwrap();
    u.prefs.layer_thumb_size = 40.0;
    u.time_passes();
    assert_eq!(boxes(&u, 40.0).len(), 3, "larger pictures");
    let (first2, last2) = (u.find_all("bravo.mp4").into_iter().find(|p| p.x < 250.0).unwrap(), u.find_all("charlie.mp4").into_iter().find(|p| p.x < 250.0).unwrap());
    assert!(last2.y - first2.y > last.y - first.y + 20.0, "taller rows");
    let switch = u.find_all("\u{e2ca}").into_iter().find(|p| p.x < 250.0).expect("the pictures switch");
    u.click(switch);
    u.time_passes();
    assert!(!u.prefs.layer_thumbs, "the switch turns them off");
    assert!(boxes(&u, 40.0).is_empty());
}

/// Mac #434: a box dragged from the empty part under the Screens rows picks the rows it touches; a click there picks
/// none; Ctrl+A with the Screens list pressed last picks every Screen.
#[test]
fn screens_are_picked_with_a_box_and_ctrl_a() {
    let mut u = Ui2::new();
    // room for the heading band (Mac #446), the three rows, the + bar and empty space under it
    (u.height, u.prefs.status_height) = (1100.0, 560);
    u.ctx.memory_mut(|m| *m = Default::default());
    for (id, name) in [("o2", "Wall"), ("o3", "Floor")] {
        let mut s = u.view.outputs[0].clone();
        (s.id, s.name) = (id.into(), name.into());
        u.view.outputs.push(s);
    }
    u.time_passes();
    let wall = below(&u, "2  Wall");
    let floor = below(&u, "3  Floor");
    let plus = u.find_all(I_PLUS).into_iter().filter(|p| p.x > 250.0 && p.x < 900.0 && p.y > floor.y).min_by(|a, b| a.y.total_cmp(&b.y)).expect("the Screens' + under the rows");
    let empty = pos2(wall.x, plus.y + 30.0);
    u.drag(empty, pos2(wall.x + 10.0, wall.y));
    let mut picked: Vec<String> = u.edit.screen_picks.picks.iter().cloned().collect();
    picked.sort();
    assert_eq!(picked, ["o2", "o3"], "the box picks the rows it touches");
    assert!(!u.take().iter().any(|a| matches!(a, Action::SelectScreen(_))), "the chosen Screen stays");
    u.click(empty);
    assert!(u.edit.screen_picks.picks.is_empty(), "a click there picks none");
    u.edit.select_all_wanted = true;
    u.time_passes();
    let mut picked: Vec<String> = u.edit.screen_picks.picks.iter().cloned().collect();
    picked.sort();
    assert_eq!(picked, ["o1", "o2", "o3"], "Ctrl+A picks every Screen");
}

/// Mac #435: with several layers picked, their frame takes the press: inside moves them all, a corner scales them
/// about the opposite corner, just outside a corner turns them about the middle.
#[test]
fn several_picked_layers_move_scale_and_turn_together() {
    use crate::editing::GroupGrab;
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::default(), [960.0, 540.0]));
    let quad = |x0: f32, y0: f32, x1: f32, y1: f32| [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    u.view.boxes = vec![("l1".into(), quad(0.1, 0.6, 0.3, 0.9)), ("l2".into(), quad(0.4, 0.5, 0.6, 0.8))];
    u.frame(vec![]);
    u.frame(vec![]);
    let at = u.edit.preview_picture.expect("a picture");
    let on = |q: (f32, f32)| pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    u.drag(on((0.05, 0.95)), on((0.65, 0.45)));
    assert_eq!(u.edit.layer_picks.picks.len(), 2);
    let grabs = |u: &mut Ui2| -> Vec<(Vec<String>, GroupGrab)> { u.take().into_iter().filter_map(|a| match a { Action::PressGroup(mut ids, g, ..) => { ids.sort(); Some((ids, g)) } _ => None }).collect() };
    u.take();
    // inside the frame, between the two layers: a move of both
    u.time_passes();
    u.drag(on((0.35, 0.7)), on((0.4, 0.6)));
    assert_eq!(grabs(&mut u), [(vec!["l1".to_string(), "l2".to_string()], GroupGrab::Move)]);
    // the top-right corner (0.6, 0.9): a scale about the bottom-left one (0.1, 0.5)
    u.time_passes();
    u.drag(on((0.6, 0.9)), on((0.7, 0.95)));
    match grabs(&mut u).as_slice() {
        [(_, GroupGrab::Scale(o))] => assert!((o.0 - 0.1).abs() < 1e-4 && (o.1 - 0.5).abs() < 1e-4, "{o:?}"),
        g => panic!("{g:?}"),
    }
    // just outside the bottom-right corner: a turn about the middle (0.35, 0.7)
    u.time_passes();
    let corner = on((0.6, 0.5));
    u.drag(corner + egui::vec2(18.0, 14.0), corner + egui::vec2(30.0, 40.0));
    match grabs(&mut u).as_slice() {
        [(_, GroupGrab::Turn(c))] => assert!((c.0 - 0.35).abs() < 1e-4 && (c.1 - 0.7).abs() < 1e-4, "{c:?}"),
        g => panic!("{g:?}"),
    }
}

/// Mac #440: with Footage as icons, the empty place right of a row's last icon is the list's empty part: a click there
/// picks none, a drag from there is a box that picks the icons it touches.
#[test]
fn the_icons_empty_places_clear_and_start_a_box() {
    let mut u = Ui2::new();
    (u.prefs.left_tab, u.prefs.footage_icons) = (1, true);
    u.time_passes();
    u.time_passes();
    let (a, c) = (u.find("alpha.mp4"), u.find("charlie.mp4"));
    assert!(c.y > a.y + 10.0, "two a row: the third on the next");
    u.click(a);
    assert_eq!(u.edit.clip.as_deref(), Some("c2"));
    let empty = pos2(c.x + 110.0, c.y - 20.0);
    assert!(empty.x < 245.0, "{empty:?} is still in the column");
    u.time_passes();
    u.click(empty);
    assert_eq!(u.edit.clip, None, "a click on the empty place picks none");
    u.time_passes();
    u.drag(empty, a);
    let mut picked: Vec<String> = u.edit.clip_picks.picks.iter().cloned().collect();
    picked.sort();
    assert_eq!(picked, ["c1", "c2", "c3"], "the box from there picks the icons it touches");
}

/// Mac #442: an empty Footage says what the sample movies are and offers them in one press (Footage only).
#[test]
fn an_empty_footage_offers_the_sample_movies() {
    let mut u = Ui2::new();
    u.prefs.left_tab = 1;
    u.time_passes();
    assert!(u.find_all("Load Sample Movies").is_empty(), "not while there are movies");
    u.view.clips.clear();
    u.time_passes();
    let button = u.find("Load Sample Movies");
    u.take();
    u.click(button);
    assert!(u.take().contains(&Action::AddSamples));
}

/// 回帰項目 147 (Mac #444): the Properties tab strip is a band down the whole panel, and the loop menu's ▾ stays
/// on a follower, greyed (it opens nothing), as do the master's Screen items, instead of vanishing.
#[test]
fn the_tab_band_is_full_height_and_a_follower_sees_the_loop_menu_greyed() {
    let mut u = Ui2::new();
    (u.prefs.right_tab, u.height) = (0, 900.0);
    for _ in 0..2 { u.frame(vec![]); }
    let band = u.edit.prop_band.expect("the tab band");
    let layer = u.find("Layer");
    assert!(band.contains(egui::pos2(band.center().x, layer.y)), "the tabs are on the band: {band:?} {layer:?}");
    assert!(band.bottom() > u.height - 60.0, "down to the panel's foot: {band:?}");
    // Mac #452: a thin strip (24 wide) whose words are turned to read from bottom to top
    assert!((band.width() - 24.0).abs() < 1.0, "24 wide: {band:?}");
    for word in ["Layer", "Screen"] {
        let turned = u.shapes.iter().any(|c| matches!(&c.shape, Shape::Text(t) if t.galley.text() == word && (t.angle + std::f32::consts::FRAC_PI_2).abs() < 0.01));
        assert!(turned, "{word} reads from bottom to top");
    }
    // follower: the ▾ is there, and pressing it opens no list
    u.view.is_master = false;
    u.time_passes();
    let caret = u.loop_menu();
    u.click(caret);
    assert!(u.find_all("Longest Clip").is_empty());
    assert!(u.take().is_empty());
    let restart = u.find_all("Restart All from the Top (R)");
    for at in restart { u.click(at); }
    assert!(u.take().is_empty());
}

/// 回帰項目 148 (Mac #446): the Screens heading is a band like Audio's: a bold "Screens" with what it covers, the
/// large eye on its left and the all-screens full-screen button on its right, both only with two or more Screens.
#[test]
fn the_screens_heading_is_a_band_like_audio() {
    let mut u = Ui2::new();
    (u.height, u.prefs.status_height) = (900.0, 420);
    u.ctx.memory_mut(|m| *m = Default::default());
    u.time_passes();
    let cap = u.find("Whole (all of this seat's Screens)");
    let title = u.find_all("Screens").into_iter().find(|p| p.y < cap.y && cap.y - p.y < 30.0).expect("the band's bold title over its caption");
    assert_eq!(full_marks(&u).len(), 1, "one Screen: only its row's mark");
    let mut two = u.view.outputs[0].clone();
    (two.id, two.name, two.display) = ("o2".into(), "Wall".into(), 1);
    u.view.outputs.push(two);
    u.time_passes();
    let marks = full_marks(&u);
    let eye = u.find_all(I_EYE).into_iter().filter(|p| p.x > 250.0 && p.y > 450.0).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    assert!((eye.y - title.y).abs() < 20.0 && eye.x < title.x, "the eye left of the title: {eye:?} {title:?}");
    assert!((marks[0].y - title.y).abs() < 20.0 && marks[0].x > title.x + 100.0, "the full-screen button at the right: {marks:?}");
}

/// 回帰項目 150 (Mac movable panels stage 2): the window is drawn from the layout tree. Today's window until it is
/// changed; a divider dragged changes the two areas beside it and is kept; a tab dragged onto another area joins it;
/// an area collapses to a strip from its tab's menu and opens with one press; a tab chosen elsewhere is shown.
#[test]
fn the_areas_are_moved_dragged_and_collapsed_and_kept() {
    let mut u = Ui2::new();
    u.time_passes();
    assert!(u.prefs.layout.is_empty(), "nothing kept until changed");
    let rect = |u: &Ui2, path: &str| u.edit.area_rects.iter().find(|(p, _)| p == path).map(|(_, r)| *r).unwrap_or_else(|| panic!("no area {path}: {:?}", u.edit.area_rects));
    let left = rect(&u, "a");
    assert!((left.width() - 250.0).abs() < 2.0, "today's left column: {left:?}");
    // the divider right of the left column, dragged 60 to the right
    let at = egui::pos2(left.right() + 2.0, left.center().y);
    u.drag(at, at + egui::vec2(60.0, 0.0));
    let wider = rect(&u, "a");
    assert!((wider.width() - 310.0).abs() < 3.0, "{wider:?}");
    assert!(!u.prefs.layout.is_empty(), "kept for this PC");
    let right = rect(&u, "bb");
    assert!((right.right() - u.width).abs() < 2.0 && (right.width() - RIGHT_START).abs() < 3.0, "the right column keeps its size: {right:?}");
    // Footage's tab dragged onto the area under the preview: it joins those tabs and is shown there
    u.time_passes();
    let footage = u.find("Footage");
    let below = rect(&u, "bab").center();
    u.drag(footage, below);
    let l = syncplayer_proto::layout::Layout::load(&u.prefs.layout);
    assert_eq!(l.area("a").unwrap().tabs, vec![PanelKind::Layers]);
    let b = l.area("bab").unwrap();
    assert_eq!(b.tabs.last(), Some(&PanelKind::Footage));
    assert_eq!(b.tabs[b.active], PanelKind::Footage);
    // the Layers area collapses from its tab's menu, and opens again from its strip
    u.time_passes();
    let layers = u.find_all("Layers").into_iter().find(|p| p.x < 330.0).expect("the Layers tab");
    u.right_click(layers);
    let fold = u.find("Collapse This Area");
    u.click(fold);
    u.time_passes();
    let strip = rect(&u, "a");
    assert!((strip.width() - 24.0).abs() < 1.0, "a strip: {strip:?}");
    u.click(strip.center());
    u.time_passes();
    assert!(rect(&u, "a").width() > 200.0, "open again");
    // a tab chosen elsewhere (Setup, as from a key) is shown in its area
    u.prefs.right_tab = 1;
    u.time_passes();
    let l = syncplayer_proto::layout::Layout::load(&u.prefs.layout);
    let r = l.area("bb").unwrap();
    assert_eq!(r.tabs[r.active], PanelKind::Setup);
}

/// 回帰項目 151 (Mac movable panels stage 3): a corner dragged inward divides its area; the area menu changes what an
/// area shows; Ctrl+Enter fills the window with the area under the pointer and back; a tab dropped on an area's edge
/// makes a new half there.
#[test]
fn corners_divide_the_menu_changes_the_kind_and_ctrl_enter_fills_the_window() {
    let mut u = Ui2::new();
    u.time_passes();
    let rect = |u: &Ui2, path: &str| u.edit.area_rects.iter().find(|(p, _)| p == path).map(|(_, r)| *r).unwrap_or_else(|| panic!("no area {path}: {:?}", u.edit.area_rects));
    // the right column's top-left corner, dragged 300 down: two areas, the new one on top showing Properties
    let right = rect(&u, "bb");
    let corner = right.min + egui::vec2(5.0, 5.0);
    u.drag(corner, corner + egui::vec2(15.0, 300.0));
    let l = syncplayer_proto::layout::Layout::load(&u.prefs.layout);
    assert_eq!(l.area("bba").map(|a| a.tabs.clone()), Some(vec![PanelKind::Properties]), "{}", u.prefs.layout);
    assert!(l.area("bbb").is_some());
    // the new area's menu: it shows Audio instead
    u.time_passes();
    let top = rect(&u, "bba");
    let caret = u.find_all(I_CARET_DOWN).into_iter().find(|c| top.contains(*c) && c.y < top.top() + 30.0).expect("the area's menu");
    u.click(caret);
    let audio = u.find_all("Audio").into_iter().find(|a| a.x > right.left() - 40.0 && a.y < top.bottom()).expect("Audio in the menu");
    u.click(audio);
    let l = syncplayer_proto::layout::Layout::load(&u.prefs.layout);
    let a = l.area("bba").unwrap();
    assert_eq!(a.tabs[a.active], PanelKind::Audio);
    // Ctrl+Enter over the preview: it alone fills the window; again: back
    u.time_passes();
    let middle = rect(&u, "baa").center();
    let key = |pressed| Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND };
    u.frame(vec![Event::PointerMoved(middle)]);
    u.frame(vec![key(true), key(false)]);
    u.frame(vec![]);
    assert_eq!(u.edit.maximized.as_deref(), Some("baa"));
    assert_eq!(u.edit.area_rects.len(), 1);
    u.frame(vec![key(true), key(false)]);
    u.frame(vec![]);
    assert!(u.edit.maximized.is_none() && u.edit.area_rects.len() > 3);
    // Footage dropped on the left edge of the area under the preview: a new half at its left
    u.time_passes();
    let footage = u.find("Footage");
    let bottom = rect(&u, "bab");
    u.drag(footage, egui::pos2(bottom.left() + 10.0, bottom.center().y));
    let l = syncplayer_proto::layout::Layout::load(&u.prefs.layout);
    assert_eq!(l.area("baba").map(|a| a.tabs.clone()), Some(vec![PanelKind::Footage]), "{}", u.prefs.layout);
}

/// 回帰項目 152 (Mac stage 4, Workspaces.swift): six workspaces in the top bar and View ▸ Workspace; each keeps its
/// own layout and hidden columns; Show is locked (dividers and corners do nothing there); new ones are named in a box.
#[test]
fn workspaces_switch_keep_their_columns_and_show_is_locked() {
    use crate::menu::{self, Cmd, Item, WsCmd};
    let mut u = Ui2::new();
    u.time_passes();
    assert!(u.prefs.workspaces.is_empty(), "nothing kept until something changes");
    let m = menu::shown();
    for name in ["Import", "Edit", "Slice", "Adjust", "Seats", "Show", "Lock Layout", "Save Current Layout as New Workspace…"] {
        assert!(matches!(menu::find(&m, name), Some(Item::Cmd { .. })), "{name}");
    }
    assert!(matches!(menu::find(&m, "Edit"), Some(Item::Cmd { checked: true, key: "Ctrl+2", .. })));
    // Ctrl+3 (as the key sends it): Slice, its Slice panel at the right with Properties
    menu::choose(Cmd::Workspace(WsCmd::Index(2)));
    u.time_passes();
    u.time_passes();
    let s = workspace_set(&u.prefs).expect("kept once switched");
    assert_eq!(s.current(), "slice");
    assert_eq!(s.shown().layout.area("bb").map(|a| a.tabs.clone()), Some(vec![PanelKind::Slice, PanelKind::Properties]));
    assert!(!u.find_all("Select one layer with footage at the left to edit its Slice here").is_empty() || u.edit.one_layer(&u.view).is_some());
    // the left column hidden here stays hidden here only
    u.prefs.hide_left = true;
    menu::choose(Cmd::Workspace(WsCmd::Step(-1)));
    u.time_passes();
    assert_eq!(workspace_set(&u.prefs).unwrap().current(), "edit");
    assert!(!u.prefs.hide_left, "Edit's own columns");
    menu::choose(Cmd::Workspace(WsCmd::Select("slice".into())));
    u.time_passes();
    assert!(u.prefs.hide_left, "Slice's hidden column again");
    u.prefs.hide_left = false;
    // Seats (Ctrl+5): its big Seat Map has the map's data, though Screens is beside it (NAKA-MOUSE 2026-12-09: empty)
    menu::choose(Cmd::Workspace(WsCmd::Index(4)));
    u.time_passes();
    assert_eq!(workspace_set(&u.prefs).unwrap().current(), "seats");
    assert!(u.prefs.seat_map_shown, "a Seat Map is in sight");
    u.prefs.bottom_tab = 0;
    u.time_passes();
    assert!(u.prefs.seat_map_shown, "whatever the old bottom tab number");
    // the Show icon in the top bar (projector screen): locked, so a divider drag changes nothing
    let show = u.find(I_SHOW_WS);
    u.click(show);
    u.time_passes();
    let s = workspace_set(&u.prefs).unwrap();
    assert_eq!(s.current(), "show");
    assert!(s.shown().locked);
    let before = u.prefs.workspaces.clone();
    let preview = u.edit.area_rects.iter().find(|(p, _)| p == "a").map(|(_, r)| *r).expect("the preview area");
    let at = egui::pos2(preview.right() + 2.0, preview.center().y);
    u.take();
    u.drag(at, at + egui::vec2(-80.0, 0.0));
    assert_eq!(u.prefs.workspaces, before, "a locked workspace keeps its layout");
    // ... and says why (NAKA-MOUSE 2026-12-09: a divider drag in Show said nothing), with no "▸" the fonts may lack
    let said: Vec<_> = u.take().into_iter().filter(|a| matches!(a, Action::Notice(w) if w.starts_with("This workspace is locked"))).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(!format!("{said:?}").contains('▸'));
    // unlocked from the menu: the same drag moves the divider
    menu::choose(Cmd::Workspace(WsCmd::Lock));
    u.time_passes();
    u.drag(at, at + egui::vec2(-80.0, 0.0));
    let after = workspace_set(&u.prefs).unwrap();
    assert!(!after.shown().locked);
    assert_ne!(after.shown().layout, ws::presets()[5].layout, "moved once unlocked");
    // Save Current Layout as New Workspace…: a box asks the name
    menu::choose(Cmd::Workspace(WsCmd::Add));
    u.time_passes();
    assert!(matches!(u.edit.ws_dialog, Some(WsDialog::Add(_))));
    u.type_and_enter("Mine");
    u.time_passes();
    assert!(u.edit.ws_dialog.is_none());
    let s = workspace_set(&u.prefs).unwrap();
    assert_eq!((s.list().len(), ws::title(s.shown(), false)), (7, "Mine".to_string()));
    // Reset All… asks, then the six again
    menu::choose(Cmd::Workspace(WsCmd::ResetAll));
    // a new box is laid out unseen in its first frame and placed in the next
    u.time_passes();
    u.time_passes();
    assert!(matches!(u.edit.ws_dialog, Some(WsDialog::ResetAll)));
    let ask = u.find("Reset all workspaces? The ones you added are removed.");
    let reset = u.find_all("Reset").into_iter().filter(|r| r.y > ask.y && r.y < ask.y + 60.0 && (r.x - ask.x).abs() < 200.0).min_by(|a, b| a.y.total_cmp(&b.y)).expect("the box's Reset button");
    u.click(reset);
    u.time_passes();
    let s = workspace_set(&u.prefs).unwrap();
    assert_eq!((s.list().len(), s.current()), (6, "edit"));
    // Export hands the JSON on (the file dialog is control.rs's)
    menu::choose(Cmd::Workspace(WsCmd::Export));
    u.frame(vec![]);
    assert!(u.take().iter().any(|a| matches!(a, Action::ExportWorkspaces(j) if j.contains("\"current\":\"edit\""))));
}

/// Mac #389: Ctrl+L locks the picked layer, a locked layer is not deleted (a notice instead), its lock in the row unlocks it.
#[test]
fn a_locked_layer_is_not_deleted_and_its_row_lock_unlocks_it() {
    let mut u = Ui2::new();
    let first = in_list(&u, "bravo.mp4");
    u.click(first);
    u.take();
    u.edit.list_cmds.push(ListCmd::Lock { all: false });
    u.frame(vec![]);
    assert_eq!(edits(&u.take()), vec![Change::Lock { layers: vec!["l1".into()], locked: true }]);
    for l in u.view.outputs[0].layers.iter_mut().filter(|l| l.id == "l1") { l.locked = true; }
    u.time_passes();
    u.edit.delete_wanted = true;
    u.frame(vec![]);
    let done = u.take();
    assert!(edits(&done).is_empty() && u.edit.question.is_none(), "nothing deleted, nothing asked");
    assert!(done.iter().any(|a| matches!(a, Action::Notice(w) if w.contains("Locked") || w.contains("ロック"))), "a notice says why");
    // Ctrl+Alt+L: every lock of the Screen comes off
    u.edit.list_cmds.push(ListCmd::Lock { all: true });
    u.frame(vec![]);
    assert_eq!(edits(&u.take()), vec![Change::Lock { layers: vec!["l1".into()], locked: false }]);
}

/// Mac #394: Alt-click on an eye shows only that layer; again, what was shown comes back. Mac #385: Ctrl+] / Ctrl+Shift+[.
#[test]
fn alt_on_an_eye_shows_one_layer_and_the_order_keys_move_the_picked() {
    let mut u = Ui2::new();
    // the eye of the second row (alpha, id l2)
    let eye = u.find_all(I_EYE).into_iter().filter(|p| p.x < 250.0).nth(1).unwrap();
    u.modifiers = Modifiers::ALT;
    u.click(eye);
    u.modifiers = Modifiers::NONE;
    assert_eq!(edits(&u.take()), vec![Change::Visibility { layers: vec![("l1".into(), false), ("l3".into(), false)] }]);
    for l in u.view.outputs[0].layers.iter_mut() { l.visible = l.id == "l2"; }
    u.time_passes();
    u.modifiers = Modifiers::ALT;
    u.click(eye);
    u.modifiers = Modifiers::NONE;
    let back = edits(&u.take());
    assert!(matches!(back.as_slice(), [Change::Visibility { layers }] if layers.len() == 2 && layers.iter().all(|x| x.1)), "{back:?}");
    // the order keys take the chosen layer
    let first = in_list(&u, "bravo.mp4");
    u.click(first);
    u.take();
    u.edit.list_cmds.push(ListCmd::Order { front: true, edge: false });
    u.frame(vec![]);
    assert_eq!(edits(&u.take()), vec![Change::StepLayers { layers: vec!["l1".into()], by: 1 }]);
    u.edit.list_cmds.push(ListCmd::Order { front: false, edge: true });
    u.frame(vec![]);
    assert_eq!(edits(&u.take()), vec![Change::SendLayers { layers: vec!["l1".into()], front: false }]);
}

/// Mac #383: the preview bar's guides icon opens switches for the centre cross, thirds and safe areas (kept per PC).
#[test]
fn the_guides_menu_switches_the_composition_guides() {
    let mut u = Ui2::new();
    let at = u.find("\u{e746}");
    u.click(at);
    u.time_passes();
    let thirds = u.find("Thirds (snapped to as well)");
    u.click(thirds);
    u.time_passes();
    assert!(u.prefs.guide_thirds && !u.prefs.guide_centre && !u.prefs.guide_safe);
}

/// Mac #382: with the rulers on, a drag from the left ruler pulls a vertical guide (kept per Screen), and a drag of it
/// back onto the ruler removes it; a press on the ruler does not pick or move a layer.
#[test]
fn a_guide_is_pulled_from_the_ruler_and_put_back() {
    let mut u = Ui2::new();
    u.view.preview = Some((egui::TextureId::User(1), [960.0, 540.0]));
    u.prefs.rulers = true;
    u.time_passes();
    let at = u.edit.preview_picture.expect("the picture");
    let seen = at;
    let from = pos2(seen.left() + 8.0, seen.center().y);
    let to = pos2(seen.center().x, seen.center().y);
    u.drag(from, to);
    let asked = u.take();
    assert!(!asked.iter().any(|a| matches!(a, Action::PressLayer(..) | Action::PickLayer(..) | Action::DragLayer(..))), "{asked:?}");
    let g = u.prefs.guides.get("o1").cloned().expect("a guide on this Screen");
    assert!(g.h.is_empty() && g.v.len() == 1 && (g.v[0] - 0.5).abs() < 0.03, "{g:?}");
    // back onto its ruler: gone
    u.time_passes();
    u.drag(to, from);
    assert!(u.prefs.guides.get("o1").is_none(), "{:?}", u.prefs.guides);
}
