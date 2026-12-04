//! The Cuts of the footage whose details are open (CutsView.swift): a list, the rectangle's
//! numbers and the outline editor. A Cut is a rectangle of the movie frame and, inside it, an
//! outline of corners and Bezier curves; a layer can show a Cut instead of the whole movie.
//! A submodule of panels.rs.
use super::*;
use crate::show::{Cut, CutPoint};
use egui::{pos2, vec2, Pos2, Rect, Stroke};

const I_SCISSORS: &str = "\u{eae0}";
const I_LAYERS: &str = "\u{e466}";
const I_PEN: &str = "\u{e3ac}";
const I_CURSOR: &str = "\u{e1dc}";
const I_WAND: &str = "\u{e6b6}";
const I_POINT_OFF: &str = "\u{e32c}";
const I_SWAP_IN_OUT: &str = "\u{e18c}";
const I_FIT: &str = "\u{e09a}";
const I_CLEAR: &str = "\u{e69a}";

/// How near (points) a press must be to take a point or a handle.
const NEAR: f32 = 8.0;
const CYAN: Color32 = Color32::from_rgb(0, 220, 230);

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Tool { Move, #[default] Pen }

/// What a held press is dragging: a point, one of its handles, or the handles of a new pen point.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip { Point(usize), Out(usize), In(usize), Pen(usize) }

#[derive(Default)]
pub struct CutUi {
    /// The chosen Cut (id) of the footage shown.
    pub selected: Option<String>,
    pub tool: Tool,
    /// The chosen point of the outline.
    pub picked: Option<usize>,
    /// The press under way: what it holds, the Cut as it was then, and where it began.
    drag: Option<(Grip, Cut, Pos2)>,
    /// The dimmed part drawn over the picture, and what it was made for.
    overlay: Option<(String, egui::TextureHandle)>,
}

fn set(out: &mut Vec<Action>, clip: &str, cut: Cut) { out.push(Action::Edit(Change::SetCut { clip: clip.to_string(), cut: Box::new(cut) })); }

fn add_layer(v: &View, e: &mut Edit, out: &mut Vec<Action>, clip: &str, cut: &str) {
    let Some(o) = v.shown() else { return };
    let id = edit::new_id();
    e.choose(id.clone());
    out.push(Action::Edit(Change::AddCutLayer { screen: o.id.clone(), clip: clip.to_string(), cut: cut.to_string(), id }));
}

#[allow(clippy::too_many_arguments)]
pub fn section(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>, c: &ClipView, still: Option<egui::TextureId>) {
    if !e.cuts.selected.as_ref().is_some_and(|s| c.cuts.iter().any(|k| &k.id == s)) {
        e.cuts.selected = c.cuts.first().map(|k| k.id.clone());
        (e.cuts.picked, e.cuts.drag) = (None, None);
    }
    let chosen = c.cuts.iter().find(|k| Some(&k.id) == e.cuts.selected.as_ref()).cloned();
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(icon(I_SCISSORS, 12.0).color(weak(ui))).selectable(false));
        if tool(ui, I_PLUS, true, l(p, "この映像から Cut（一部分を 1 つの映像として扱うもの）を足す", "Add a Cut: a part of this movie used like a movie of its own")) {
            let taken = v.clips.iter().flat_map(|c| c.cuts.iter().map(|k| k.id.as_str()));
            let id = edit::new_cut_id(taken);
            e.cuts.selected = Some(id.clone());
            e.cuts.picked = None;
            out.push(Action::Edit(Change::AddCut { clip: c.id.clone(), id }));
        }
        if tool(ui, I_LAYERS, chosen.is_some(), l(p, "選んだ Cut を、選んでいる Screen の新しいレイヤーとして出す（Cut の行のダブルクリック、右クリックでも）", "Show the selected Cut as a new layer on the selected Screen (also: double-click or right-click a Cut)")) {
            if let Some(k) = &chosen { add_layer(v, e, out, &c.id, &k.id); }
        }
        if tool(ui, I_MINUS, chosen.is_some(), l(p, "選んだ Cut を消す（使っているレイヤーは映像全体に戻る）", "Delete the selected Cut (layers using it show the whole movie again)")) {
            if let Some(k) = &chosen { out.push(Action::Edit(Change::RemoveCut { clip: c.id.clone(), cut: k.id.clone() })); }
        }
    });
    if c.cuts.is_empty() {
        ui.add(egui::Label::new(RichText::new(l(p, "＋で Cut を足す。長方形で切り出し、多角形やベジェ曲線で形も切れる。Cut の行をダブルクリックか右クリックで、レイヤーとして出せる。",
            "Press + to add a Cut: a rectangle of the frame, shaped with polygon corners and Bezier curves. Double-click or right-click a Cut to show it as a layer.")).small().color(weak(ui))).wrap());
        return;
    }
    for (n, k) in c.cuts.iter().enumerate() {
        let lit = Some(&k.id) == e.cuts.selected.as_ref();
        let used = c.cut_uses.get(n).copied().unwrap_or(0);
        let r = row(ui, t, lit, |ui| {
            ui.add(egui::Label::new(icon(I_SCISSORS, 11.0)).selectable(false));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if used > 0 { ui.add(egui::Label::new(RichText::new(format!("×{used}")).small()).selectable(false)); }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(&k.name).truncate().selectable(false));
                });
            });
        });
        if r.clicked() || r.secondary_clicked() {
            if !lit { (e.cuts.picked, e.cuts.drag) = (None, None); }
            e.cuts.selected = Some(k.id.clone());
        }
        if r.double_clicked() { add_layer(v, e, out, &c.id, &k.id); }
        r.context_menu(|ui| {
            if ui.button(l(p, "レイヤーに追加", "Add as Layer")).clicked() { add_layer(v, e, out, &c.id, &k.id); ui.close(); }
            if ui.button(l(p, "Cut を消す", "Delete Cut")).clicked() { out.push(Action::Edit(Change::RemoveCut { clip: c.id.clone(), cut: k.id.clone() })); ui.close(); }
        });
    }
    let Some(k) = c.cuts.iter().find(|k| Some(&k.id) == e.cuts.selected.as_ref()) else { return };
    let mut name = k.name.clone();
    if ui.add(egui::TextEdit::singleline(&mut name).hint_text("Name").desired_width(ui.available_width())).changed() {
        set(out, &c.id, Cut { name, ..k.clone() });
    }
    let tip = l(p, "この Cut の長方形（映像の枠に対する割合、左上が 0）", "The Cut's rectangle (fraction of the movie frame, 0 = top left)");
    let rows: [(&str, f64, f64, f64, fn(&mut Cut, f64)); 4] = [("X", k.x, 0.0, 0.0, |c, v| c.x = v), ("Y", k.y, 0.0, 0.0, |c, v| c.y = v),
        ("W", k.w, 1.0, 100.0, |c, v| c.w = v), ("H", k.h, 1.0, 100.0, |c, v| c.h = v)];
    for (label, now, min, default, put) in rows {
        let r = ui.scope(|ui| slider_row(ui, t, p, label, now * 100.0, min..=100.0, default, 0.2, 1, " %", 100.0));
        if let Some(value) = r.inner {
            let mut cut = k.clone();
            put(&mut cut, value);
            cut.clamp();
            if cut != *k { set(out, &c.id, cut); }
        }
        r.response.on_hover_text(tip);
    }
    let video = c.info.map(|(w, h, ..)| w as f64 / h.max(1) as f64).unwrap_or(16.0 / 9.0);
    editor(ui, p, t, &mut e.cuts, out, &c.id, k, video, still);
}

/// Draws and edits a Cut's outline on its part of the picture. Pen tool (Adobe's way): click for a
/// corner, click and drag for a curve. Arrow tool: drag points and handles.
#[allow(clippy::too_many_arguments)]
fn editor(ui: &mut Ui, p: &Prefs, t: &Theme, s: &mut CutUi, out: &mut Vec<Action>, clip: &str, cut: &Cut, video: f64, still: Option<egui::TextureId>) {
    if s.picked.is_some_and(|i| i >= cut.shape.len()) { s.picked = None; }
    ui.horizontal(|ui| {
        for (tool_, glyph, tip) in [(Tool::Move, I_CURSOR, l(p, "矢印: 点とハンドルをドラッグで動かす", "Arrow: drag points and handles")),
            (Tool::Pen, I_PEN, l(p, "ペン: クリックで角、ドラッグで曲線の点を足す（Alt でハンドルを片方だけ）", "Pen: click for a corner, drag for a curve point (Alt moves one handle)"))] {
            if ui.selectable_label(s.tool == tool_, icon(glyph, 13.0)).on_hover_text(tip).clicked() { s.tool = tool_; }
        }
        ui.separator();
        if tool(ui, I_WAND, s.picked.is_some() && cut.shape.len() >= 3, l(p, "選んだ点を角と曲線で切り替える", "Switch the selected point between corner and curve")) {
            if let Some(i) = s.picked { set(out, clip, toggle_smooth(cut, i)); }
        }
        if tool(ui, I_POINT_OFF, s.picked.is_some(), l(p, "選んだ点を消す", "Delete the selected point")) {
            if let Some(i) = s.picked.take() { set(out, clip, delete_point(cut, i)); }
        }
        if tool(ui, I_SWAP_IN_OUT, cut.shape.len() >= 3, l(p, "内と外を入れ替える", "Swap inside and outside")) { set(out, clip, Cut { invert: !cut.invert, ..cut.clone() }); }
        if tool(ui, I_FIT, cut.shape.len() >= 3 && !cut.invert, l(p, "枠を形にぴったり合わせる（レイヤーの枠・四隅・メッシュが形に合う）", "Fit the frame to the shape (the layer's frame, corners and mesh then sit on the shape)")) {
            s.picked = None;
            let mut c = cut.clone();
            c.fit_rect_to_shape();
            set(out, clip, c);
        }
        if tool(ui, I_CLEAR, !cut.shape.is_empty(), l(p, "形を消して長方形に戻す", "Clear the outline (back to the rectangle)")) {
            s.picked = None;
            set(out, clip, Cut { shape: vec![], invert: false, ..cut.clone() });
        }
    });
    let aspect = (video * cut.w / cut.h).clamp(0.2, 5.0) as f32;
    let mut size = vec2(ui.available_width(), ui.available_width() / aspect);
    if size.y > 260.0 { size = vec2(260.0 * aspect, 260.0); }
    let (area, r) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let at = |x: f64, y: f64| pos2(area.min.x + x as f32 * area.width(), area.min.y + y as f32 * area.height());

    // the press: begins on the box, goes on wherever the pointer goes
    let (pressed, down, pointer, alt) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.interact_pos(), i.modifiers.alt));
    if let Some(pointer) = pointer {
        if pressed && r.contains_pointer() && s.drag.is_none() {
            match hit(cut, s.picked, pointer, area) {
                Some(grip) => {
                    if let Grip::Point(i) = grip { s.picked = Some(i); }
                    s.drag = Some((grip, cut.clone(), pointer));
                }
                None if s.tool == Tool::Pen => {
                    let mut added = cut.clone();
                    let (x, y) = unit(pointer, area);
                    added.shape.push(CutPoint { x, y, out: None, inn: None });
                    let i = added.shape.len() - 1;
                    s.picked = Some(i);
                    s.drag = Some((Grip::Pen(i), added.clone(), pointer));
                    set(out, clip, added);
                }
                None => s.picked = None,
            }
        } else if down {
            if let Some((grip, start, from)) = &s.drag {
                let moved = pointer - *from;
                let next = dragged(start, *grip, ((moved.x / area.width()) as f64, (moved.y / area.height()) as f64), unit(pointer, area), alt);
                if next != *cut && (moved != vec2(0.0, 0.0)) { set(out, clip, next); }
            }
        }
    }
    if !down { s.drag = None; }

    let painter = ui.painter_at(area.expand(5.0));
    painter.rect_filled(area, 4.0, Color32::BLACK);
    if let Some(tex) = still {
        let uv = Rect::from_min_size(pos2(cut.x as f32, cut.y as f32), vec2(cut.w as f32, cut.h as f32));
        painter.image(tex, area, uv, Color32::WHITE);
    }
    if cut.shape.len() >= 3 {
        // outside dimmed (inside when swapped)
        let key = format!("{:?}{}{video:.4}{:.4}", cut.shape, cut.invert, cut.w / cut.h);
        if s.overlay.as_ref().map(|o| o.0 != key).unwrap_or(true) {
            let (w, h, mask) = cut.mask_picture(video, 384);
            let dim: Vec<u8> = mask.chunks(4).flat_map(|px| [0, 0, 0, ((255 - px[0]) as u32 * 150 / 255) as u8]).collect();
            let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &dim);
            s.overlay = Some((key, ui.ctx().load_texture("cut-outline", image, egui::TextureOptions::LINEAR)));
        }
        if let Some((_, tex)) = &s.overlay { painter.image(tex.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
        let outline: Vec<Pos2> = cut.flatten(1.0, 1.0).into_iter().map(|(x, y)| at(x, y)).collect();
        painter.add(egui::Shape::closed_line(outline, Stroke::new(1.5, Color32::WHITE)));
    } else if cut.shape.len() == 2 {
        painter.line_segment([at(cut.shape[0].x, cut.shape[0].y), at(cut.shape[1].x, cut.shape[1].y)], Stroke::new(1.5, Color32::WHITE));
    }
    for (i, point) in cut.shape.iter().enumerate() {
        let here = at(point.x, point.y);
        if s.picked == Some(i) {
            for (x, y) in [point.out, point.inn].into_iter().flatten() {
                painter.line_segment([here, at(x, y)], Stroke::new(1.0, CYAN));
                painter.circle_filled(at(x, y), 3.5, CYAN);
            }
        }
        let square = Rect::from_center_size(here, vec2(8.0, 8.0));
        painter.rect(square, 0.0, if s.picked == Some(i) { CYAN } else { Color32::WHITE }, Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Middle);
    }
    let words = if cut.shape.len() < 3 { l(p, "ペンで 3 点以上クリックすると形ができる（まだ長方形のまま）", "Click 3 or more points with the pen to make a shape (still the plain rectangle)").to_string() }
        else if p.japanese { format!("{} 点。ハンドルで曲線、点を選んで角と曲線を切り替え", cut.shape.len()) }
        else { format!("{} points. Drag handles for curves", cut.shape.len()) };
    ui.add(egui::Label::new(RichText::new(words).size(t.small).color(weak(ui))).wrap());
}

/// A press as fractions of the box, kept inside it.
fn unit(at: Pos2, area: Rect) -> (f64, f64) {
    ((((at.x - area.min.x) / area.width().max(1.0)) as f64).clamp(0.0, 1.0), (((at.y - area.min.y) / area.height().max(1.0)) as f64).clamp(0.0, 1.0))
}

/// What is under a press (the handles of the chosen point first, then the points, front first).
pub fn hit(cut: &Cut, picked: Option<usize>, at: Pos2, area: Rect) -> Option<Grip> {
    let near = |x: f64, y: f64| pos2(area.min.x + x as f32 * area.width(), area.min.y + y as f32 * area.height()).distance(at) <= NEAR;
    if let Some((k, p)) = picked.and_then(|k| cut.shape.get(k).map(|p| (k, p))) {
        if p.out.is_some_and(|(x, y)| near(x, y)) { return Some(Grip::Out(k)); }
        if p.inn.is_some_and(|(x, y)| near(x, y)) { return Some(Grip::In(k)); }
    }
    cut.shape.iter().enumerate().rev().find(|(_, p)| near(p.x, p.y)).map(|(i, _)| Grip::Point(i))
}

/// The Cut after a drag by `by` (fractions of the box) of `grip`, the pointer now at `to`; `alt`
/// moves one handle alone.
pub fn dragged(start: &Cut, grip: Grip, by: (f64, f64), to: (f64, f64), alt: bool) -> Cut {
    let mut cut = start.clone();
    match grip {
        Grip::Point(i) => if let Some(p) = cut.shape.get_mut(i) {
            let (x, y) = ((p.x + by.0).clamp(0.0, 1.0), (p.y + by.1).clamp(0.0, 1.0));
            let (dx, dy) = (x - p.x, y - p.y);
            (p.x, p.y) = (x, y);
            p.out = p.out.map(|(a, b)| (a + dx, b + dy));
            p.inn = p.inn.map(|(a, b)| (a + dx, b + dy));
        },
        // smooth: the other handle mirrors it
        Grip::Out(i) => if let Some(p) = cut.shape.get_mut(i) {
            p.out = Some(to);
            if !alt { p.inn = Some((2.0 * p.x - to.0, 2.0 * p.y - to.1)); }
        },
        Grip::In(i) => if let Some(p) = cut.shape.get_mut(i) {
            p.inn = Some(to);
            if !alt { p.out = Some((2.0 * p.x - to.0, 2.0 * p.y - to.1)); }
        },
        // dragging out of a new point pulls its curve handles out
        Grip::Pen(i) => if by.0.abs() + by.1.abs() > 0.01 {
            if let Some(p) = cut.shape.get_mut(i) {
                p.out = Some(to);
                p.inn = Some((2.0 * p.x - to.0, 2.0 * p.y - to.1));
            }
        },
    }
    cut
}

pub fn toggle_smooth(cut: &Cut, i: usize) -> Cut {
    let mut c = cut.clone();
    let n = c.shape.len();
    if i >= n || n < 3 { return c; }
    if c.shape[i].out.is_some() || c.shape[i].inn.is_some() {
        (c.shape[i].out, c.shape[i].inn) = (None, None);
    } else {
        let (a, b, p) = (c.shape[(i + n - 1) % n].clone(), c.shape[(i + 1) % n].clone(), c.shape[i].clone());
        let (dx, dy) = ((b.x - a.x) / 6.0, (b.y - a.y) / 6.0);
        c.shape[i].out = Some((p.x + dx, p.y + dy));
        c.shape[i].inn = Some((p.x - dx, p.y - dy));
    }
    c
}

pub fn delete_point(cut: &Cut, i: usize) -> Cut {
    let mut c = cut.clone();
    if i < c.shape.len() { c.shape.remove(i); }
    if c.shape.len() < 3 { c.shape.clear(); }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Cut {
        let p = |x, y| CutPoint { x, y, out: None, inn: None };
        Cut { id: "k1".into(), name: "Cut 1".into(), x: 0.0, y: 0.0, w: 0.5, h: 0.5, invert: false, shape: vec![p(0.2, 0.2), p(0.8, 0.2), p(0.8, 0.8), p(0.2, 0.8)] }
    }

    #[test]
    fn points_and_handles_are_taken_and_dragged() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let mut c = square();
        assert_eq!(hit(&c, None, pos2(21.0, 22.0), area), Some(Grip::Point(0)));
        assert_eq!(hit(&c, None, pos2(50.0, 50.0), area), None);
        c = toggle_smooth(&c, 0);
        let (ox, oy) = c.shape[0].out.unwrap();
        assert_eq!(hit(&c, Some(0), pos2(ox as f32 * 100.0, oy as f32 * 100.0), area), Some(Grip::Out(0)));
        // a point takes its handles along; a handle mirrors unless alt
        let moved = dragged(&c, Grip::Point(0), (0.1, 0.0), (0.0, 0.0), false);
        assert!((moved.shape[0].x - 0.3).abs() < 1e-9 && (moved.shape[0].out.unwrap().0 - ox - 0.1).abs() < 1e-9);
        let h = dragged(&c, Grip::Out(0), (0.0, 0.0), (0.4, 0.3), false);
        let m = h.shape[0].inn.unwrap();
        assert!((m.0 - 0.0).abs() < 1e-9 && (m.1 - 0.1).abs() < 1e-9, "{m:?}");
        assert_eq!(dragged(&c, Grip::Out(0), (0.0, 0.0), (0.4, 0.3), true).shape[0].inn, c.shape[0].inn);
        assert_eq!(toggle_smooth(&c, 0).shape[0].out, None);
        // fewer than 3 points is no outline
        assert!(delete_point(&delete_point(&c, 0), 0).shape.is_empty());
    }

    #[test]
    fn the_frame_fits_the_shape_without_moving_it() {
        let mut c = square();
        let before: Vec<(f64, f64)> = c.shape.iter().map(|p| (c.x + p.x * c.w, c.y + p.y * c.h)).collect();
        c.fit_rect_to_shape();
        assert!((c.x - 0.1).abs() < 1e-9 && (c.w - 0.3).abs() < 1e-9, "{c:?}");
        for (p, was) in c.shape.iter().zip(before) { assert!((c.x + p.x * c.w - was.0).abs() < 1e-9 && (c.y + p.y * c.h - was.1).abs() < 1e-9); }
        assert!(c.shape.iter().all(|p| (p.x == 0.0 || (p.x - 1.0).abs() < 1e-9) && (p.y == 0.0 || (p.y - 1.0).abs() < 1e-9)));
    }
}
