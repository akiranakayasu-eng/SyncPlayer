//! The parts of a Mac `.syncshow` (version 3, also reads 1–2) that the Windows player uses: clips,
//! seats, and each seat's first output: its layers (order, visible, opacity, look = position /
//! scale / rotation / crop / feather / corner pin / mesh, mask) and the Screen's edge blend.
//! Defaults and the reading of old files follow Show.swift / Settings.swift. Sound is not used yet.
#![allow(dead_code)]
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Clip { pub id: String, pub path: String, pub cuts: Vec<Cut> }

/// One point of a Cut's outline (fractions of the cut's own picture, 0,0 top left) with its Bezier
/// handles (absolute, same space; None = a corner). Show.swift `CutPoint`.
#[derive(Debug, Clone, PartialEq)]
pub struct CutPoint { pub x: f64, pub y: f64, pub out: Option<(f64, f64)>, pub inn: Option<(f64, f64)> }

/// One further path of a Cut: its points and whether it is still open (a line being drawn). Only a
/// closed path (at least 3 points) cuts. Show.swift `CutPath`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CutPath { pub points: Vec<CutPoint>, pub open: bool }

/// A named part of a movie: a rectangle of its frame (fractions, 0,0 top left) and optional paths
/// inside it (docs/protocol.md "Cuts", "Closed paths"). The first path is `shape` (`open`: still
/// being drawn); further ones are `more` (JSON "paths"). Show.swift `Cut`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut { pub id: String, pub name: String, pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub shape: Vec<CutPoint>, pub invert: bool, pub open: bool, pub more: Vec<CutPath> }

fn read_points(a: Option<&Value>) -> Vec<CutPoint> {
    let pair = |p: &Value, a: &str, b: &str| Some((p.get(a)?.as_f64()?, p.get(b)?.as_f64()?));
    a.and_then(|s| s.as_array()).map(|a| a.iter().filter_map(|p| {
        Some(CutPoint { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()?, out: pair(p, "ox", "oy"), inn: pair(p, "ix", "iy") })
    }).collect()).unwrap_or_default()
}

fn write_points(points: &[CutPoint]) -> Value {
    Value::Array(points.iter().map(|p| {
        let mut o = serde_json::json!({ "x": p.x, "y": p.y });
        if let Some((x, y)) = p.out { (o["ox"], o["oy"]) = (x.into(), y.into()); }
        if let Some((x, y)) = p.inn { (o["ix"], o["iy"]) = (x.into(), y.into()); }
        o
    }).collect())
}

/// A path as a polygon in pixels (y down), curves cut into 24 straight steps; an open path has no
/// side from its last point back to the first.
pub fn flatten_points(points: &[CutPoint], open: bool, w: f64, h: f64) -> Vec<(f64, f64)> {
    let mut out = vec![];
    let n = points.len();
    let sides = if open { n.saturating_sub(1) } else { n };
    for i in 0..sides {
        let (a, b) = (&points[i], &points[(i + 1) % n]);
        let p0 = (a.x, a.y);
        let p1 = a.out.unwrap_or(p0);
        let p3 = (b.x, b.y);
        let p2 = b.inn.unwrap_or(p3);
        let steps = if a.out.is_some() || b.inn.is_some() { 24 } else { 1 };
        for s in 0..steps {
            let t = s as f64 / steps as f64; let u = 1.0 - t;
            let x = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
            let y = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
            out.push((x * w, y * h));
        }
    }
    if open { if let Some(last) = points.last() { out.push((last.x * w, last.y * h)); } }
    out
}

impl Cut {
    pub(crate) fn read(v: &Value) -> Option<Cut> {
        let n = |k: &str, d: f64| v.get(k).and_then(|x| x.as_f64()).unwrap_or(d);
        let w = n("w", 1.0).clamp(0.01, 1.0);
        let h = n("h", 1.0).clamp(0.01, 1.0);
        let more = v.get("paths").and_then(|a| a.as_array()).map(|a| a.iter().map(|q| CutPath {
            points: read_points(q.get("points")), open: q.get("open").and_then(|x| x.as_bool()).unwrap_or(false),
        }).collect()).unwrap_or_default();
        let mut c = Cut { id: v.get("id")?.as_str()?.to_string(), name: v.get("name").and_then(|x| x.as_str()).unwrap_or("Slice").to_string(),
            x: n("x", 0.0).clamp(0.0, 1.0 - w), y: n("y", 0.0).clamp(0.0, 1.0 - h), w, h,
            shape: read_points(v.get("shape")), invert: v.get("invert").and_then(|x| x.as_bool()).unwrap_or(false),
            open: v.get("open").and_then(|x| x.as_bool()).unwrap_or(false), more };
        c.normalize_paths();
        Some(c)
    }
    /// Width over height of the part for a movie of aspect `video`.
    pub fn aspect_factor(&self) -> f64 { self.w / self.h }

    /// The rectangle kept inside the frame and not under 1 %.
    pub fn clamp(&mut self) {
        self.w = self.w.clamp(0.01, 1.0);
        self.h = self.h.clamp(0.01, 1.0);
        self.x = self.x.clamp(0.0, 1.0 - self.w);
        self.y = self.y.clamp(0.0, 1.0 - self.h);
    }

    /// Writes the Cut into `v` (an object of the file), leaving what this player does not know. One
    /// closed path is written as before; "open" and "paths" only when used.
    pub fn write(&self, v: &mut Value) {
        if !v.is_object() { *v = serde_json::json!({}); }
        v["id"] = self.id.clone().into();
        v["name"] = self.name.clone().into();
        (v["x"], v["y"], v["w"], v["h"]) = (self.x.into(), self.y.into(), self.w.into(), self.h.into());
        v["shape"] = write_points(&self.shape);
        v["invert"] = self.invert.into();
        let o = v.as_object_mut().expect("an object");
        if self.open { o.insert("open".into(), true.into()); } else { o.remove("open"); }
        if self.more.is_empty() { o.remove("paths"); } else {
            o.insert("paths".into(), Value::Array(self.more.iter().map(|q| {
                let mut j = serde_json::json!({ "points": write_points(&q.points) });
                if q.open { j["open"] = true.into(); }
                j
            }).collect()));
        }
    }

    /// How many paths there are (the first one always, maybe empty).
    pub fn path_count(&self) -> usize { 1 + self.more.len() }

    pub fn path(&self, i: usize) -> CutPath {
        if i == 0 { return CutPath { points: self.shape.clone(), open: self.open }; }
        self.more.get(i - 1).cloned().unwrap_or_default()
    }

    pub fn set_path(&mut self, i: usize, q: CutPath) {
        if i == 0 { (self.shape, self.open) = (q.points, q.open); }
        else if let Some(m) = self.more.get_mut(i - 1) { *m = q; }
    }

    /// The closed paths (at least 3 points, not open): the ones that cut.
    pub fn closed_paths(&self) -> Vec<&[CutPoint]> {
        std::iter::once((self.shape.as_slice(), self.open)).chain(self.more.iter().map(|q| (q.points.as_slice(), q.open)))
            .filter(|(p, open)| !open && p.len() >= 3).map(|(p, _)| p).collect()
    }

    /// The first path (the one the editor works on) is closed.
    pub fn is_closed(&self) -> bool { !self.open && self.shape.len() >= 3 }

    /// Drops what is no path: a closed one with fewer than 3 points, an open one with no point; the
    /// first further path moves up when the first is empty (Show.swift normalizePaths).
    pub fn normalize_paths(&mut self) -> bool {
        let before = (self.shape.clone(), self.open, self.more.clone());
        if !self.open && self.shape.len() < 3 { self.shape.clear(); }
        if self.shape.is_empty() { self.open = false; }
        self.more.retain(|q| if q.open { !q.points.is_empty() } else { q.points.len() >= 3 });
        if self.shape.is_empty() && !self.more.is_empty() {
            let f = self.more.remove(0);
            (self.shape, self.open) = (f.points, f.open);
        }
        before != (self.shape.clone(), self.open, self.more.clone())
    }

    /// A copy that has path `i` as its first path and no further ones (the editor works on one path).
    pub fn viewing(&self, i: usize) -> Cut {
        let q = self.path(i);
        Cut { shape: q.points, open: q.open, more: vec![], ..self.clone() }
    }

    /// The editor's copy (`viewing(i)`, changed) put back as path `i`, with its rectangle, name and
    /// swap; paths left with too few points go.
    pub fn merged(&self, i: usize, view: Cut) -> Cut {
        let mut c = Cut { name: view.name, x: view.x, y: view.y, w: view.w, h: view.h, invert: view.invert, ..self.clone() };
        if i < c.path_count() { c.set_path(i, CutPath { points: view.shape, open: view.open }); }
        c.normalize_paths();
        c
    }

    /// Shrinks the rectangle to the box around the closed paths (curves included), every path
    /// keeping its place in the movie (Show.swift fitRectToShape). Not for a swapped inside and outside.
    pub fn fit_rect_to_shape(&mut self) {
        let closed = self.closed_paths();
        if closed.is_empty() || self.invert { return; }
        let (mut lox, mut hix, mut loy, mut hiy) = (1.0f64, 0.0f64, 1.0f64, 0.0f64);
        for pts in &closed {
            for (x, y) in flatten_points(pts, false, 1.0, 1.0).into_iter().chain(pts.iter().map(|p| (p.x, p.y))) {
                (lox, hix, loy, hiy) = (lox.min(x), hix.max(x), loy.min(y), hiy.max(y));
            }
        }
        let (lox, loy, hix, hiy) = (lox.max(0.0), loy.max(0.0), hix.min(1.0), hiy.min(1.0));
        let (bw, bh) = (hix - lox, hiy - loy);
        if bw <= 0.01 || bh <= 0.01 { return; }
        let mx = |v: f64| (v - lox) / bw;
        let my = |v: f64| (v - loy) / bh;
        let remap = |pts: &mut Vec<CutPoint>| for p in pts {
            (p.x, p.y) = (mx(p.x), my(p.y));
            p.out = p.out.map(|(x, y)| (mx(x), my(y)));
            p.inn = p.inn.map(|(x, y)| (mx(x), my(y)));
        };
        remap(&mut self.shape);
        for q in &mut self.more { remap(&mut q.points); }
        (self.x, self.y, self.w, self.h) = (self.x + lox * self.w, self.y + loy * self.h, self.w * bw, self.h * bh);
        self.clamp();
    }

    /// Undoes `fit_rect_to_shape`: the rectangle goes back to the whole movie frame and every path
    /// keeps its place in the movie (points and handles re-expressed against the frame; Show.swift
    /// resetRectToFrame, Mac #169). Nothing happens when the rectangle already is the frame.
    pub fn reset_rect_to_frame(&mut self) {
        if self.is_whole_frame() { return; }
        let (ox, oy, ow, oh) = (self.x, self.y, self.w, self.h);
        let mx = |v: f64| ox + v * ow;
        let my = |v: f64| oy + v * oh;
        let remap = |pts: &mut Vec<CutPoint>| for p in pts {
            (p.x, p.y) = (mx(p.x), my(p.y));
            p.out = p.out.map(|(x, y)| (mx(x), my(y)));
            p.inn = p.inn.map(|(x, y)| (mx(x), my(y)));
        };
        remap(&mut self.shape);
        for q in &mut self.more { remap(&mut q.points); }
        (self.x, self.y, self.w, self.h) = (0.0, 0.0, 1.0, 1.0);
    }

    /// The rectangle is the whole movie frame (0, 0, 1, 1).
    pub fn is_whole_frame(&self) -> bool { self.x == 0.0 && self.y == 0.0 && self.w == 1.0 && self.h == 1.0 }

    /// The closed paths together as a mask picture of the cut's aspect (RGBA, white inside any of
    /// them, premultiplied like a loaded mask), long side `size`. Curves are flattened; filled with
    /// 4×4 supersampling. `invert` swaps inside and outside of the whole.
    pub fn mask_picture(&self, video: f64, size: u32) -> (u32, u32, Vec<u8>) {
        let a = (video * self.aspect_factor()).clamp(0.05, 20.0);
        let (w, h) = if a >= 1.0 { (size, ((size as f64 / a) as u32).max(16)) } else { (((size as f64 * a) as u32).max(16), size) };
        let polys: Vec<Vec<(f64, f64)>> = self.closed_paths().iter().map(|p| flatten_points(p, false, w as f64, h as f64)).collect();
        let mut px = vec![0u8; (w * h * 4) as usize];
        const SS: usize = 4;
        for y in 0..h as usize {
            let mut best = vec![0u32; w as usize];
            for poly in &polys {
                let mut cover = vec![0u32; w as usize];
                for sy in 0..SS {
                    let yy = y as f64 + (sy as f64 + 0.5) / SS as f64;
                    // nonzero winding, as on Mac: a span is inside while the crossings so far do not add up to 0
                    // (even-odd would leave the middle of a pentagram empty)
                    let mut xs: Vec<(f64, i32)> = vec![];
                    for i in 0..poly.len() {
                        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
                        if (p.1 <= yy) != (q.1 <= yy) { xs.push((p.0 + (yy - p.1) / (q.1 - p.1) * (q.0 - p.0), if q.1 > p.1 { 1 } else { -1 })); }
                    }
                    xs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                    let (mut winding, mut prev) = (0i32, 0.0f64);
                    for (x, dir) in xs {
                        if winding != 0 {
                            let (x0, x1) = (prev.max(0.0), x.min(w as f64));
                            if x1 > x0 {
                                let (c0, c1) = (x0.floor() as usize, (x1.ceil() as usize).min(w as usize));
                                for xi in c0..c1 {
                                    let l = (xi as f64).max(x0); let r = ((xi + 1) as f64).min(x1);
                                    if r > l { cover[xi] += ((r - l) * SS as f64).round() as u32; }
                                }
                            }
                        }
                        winding += dir;
                        prev = x;
                    }
                }
                // the union: a pixel is as covered as the path that covers it most
                for (b, c) in best.iter_mut().zip(cover) { *b = (*b).max(c); }
            }
            for xi in 0..w as usize {
                let mut v = (best[xi] as f64 / (SS * SS) as f64).clamp(0.0, 1.0);
                if self.invert { v = 1.0 - v; }
                let g = (v * 255.0).round() as u8;
                let o = (y * w as usize + xi) * 4;
                px[o] = g; px[o + 1] = g; px[o + 2] = g; px[o + 3] = 255;
            }
        }
        (w, h, px)
    }

    /// The first path as a polygon in pixels (y down), curves cut into 24 straight steps.
    pub fn flatten(&self, w: f64, h: f64) -> Vec<(f64, f64)> { flatten_points(&self.shape, self.open, w, h) }
}

/// DisplaySettings of the Mac (only what drawing needs).
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub pos_x: f64, pub pos_y: f64, pub scale: f64, pub rotation: f64,
    /// The point scale and rotation turn about (Settings.swift `pivot`, Mac #392): a place (u, v) in the picture,
    /// 0...1 across the movie, as mapped by the corner pin. None = the middle of the four corners.
    pub pivot: Option<(f64, f64)>,
    pub crop_l: f64, pub crop_r: f64, pub crop_t: f64, pub crop_b: f64,
    pub feather: f64,
    pub corners: Option<[f64; 8]>,
    /// The check grid drawn on the layer (G).
    pub show_grid: bool,
    pub mesh_cols: usize, pub mesh_rows: usize, pub mesh: Vec<f64>,
    /// Bezier handles of the mesh (Settings.swift `meshTan`): per point the slope along the columns
    /// (x, y) and along the rows (x, y), per cell. Empty = the automatic Catmull-Rom smoothness.
    pub mesh_tan: Vec<f64>,
    /// The mesh follows the layer's Cut outline (Settings.swift `meshFitOn` / `meshFit`): each point's
    /// place in the picture (u, v), made by the Mac. Played as stored; empty / off = the regular lattice.
    pub mesh_fit_on: bool,
    pub mesh_fit: Vec<f64>,
    // edge blend of 0.3.4 and before (read only to build the Screen's blend)
    pub blend_l: f64, pub blend_r: f64, pub blend_t: f64, pub blend_b: f64, pub blend_gamma: f64,
}

impl Default for Look {
    fn default() -> Self {
        Look { pos_x: 0.0, pos_y: 0.0, scale: 1.0, rotation: 0.0, pivot: None, crop_l: 0.0, crop_r: 0.0, crop_t: 0.0, crop_b: 0.0,
            feather: 0.0, corners: None, show_grid: false, mesh_cols: 4, mesh_rows: 4, mesh: vec![], mesh_tan: vec![], mesh_fit_on: false, mesh_fit: vec![],
            blend_l: 0.0, blend_r: 0.0, blend_t: 0.0, blend_b: 0.0, blend_gamma: 2.2 }
    }
}

impl Look {
    fn read(v: Option<&Value>) -> Look {
        let mut s = Look::default();
        let Some(v) = v else { return s };
        let n = |k: &str, d: f64| v.get(k).and_then(|x| x.as_f64()).unwrap_or(d);
        s.pos_x = n("posX", 0.0); s.pos_y = n("posY", 0.0); s.scale = n("scale", 1.0); s.rotation = n("rotation", 0.0);
        s.pivot = match v.get("pivot").and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect::<Vec<_>>()) {
            Some(a) if a.len() == 2 && a.iter().all(|x| x.is_finite()) => Some((a[0], a[1])),
            _ => None,
        };
        s.crop_l = n("cropL", 0.0); s.crop_r = n("cropR", 0.0); s.crop_t = n("cropT", 0.0); s.crop_b = n("cropB", 0.0);
        s.blend_l = n("blendL", 0.0); s.blend_r = n("blendR", 0.0); s.blend_t = n("blendT", 0.0); s.blend_b = n("blendB", 0.0);
        s.blend_gamma = n("blendGamma", 2.2);
        s.feather = n("feather", 0.0).clamp(0.0, 0.5);
        s.show_grid = v.get("showGrid").and_then(|x| x.as_bool()).unwrap_or(false);
        s.corners = v.get("corners").and_then(|c| c.as_array()).and_then(|a| {
            let f: Vec<f64> = a.iter().filter_map(|x| x.as_f64()).collect();
            (f.len() == 8).then(|| [f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7]])
        });
        s.mesh_cols = v.get("meshCols").and_then(|x| x.as_i64()).unwrap_or(4) as usize;
        s.mesh_rows = v.get("meshRows").and_then(|x| x.as_i64()).unwrap_or(4) as usize;
        s.mesh = v.get("mesh").and_then(|m| m.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
        s.mesh_tan = v.get("meshTan").and_then(|m| m.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
        s.mesh_fit_on = v.get("meshFitOn").and_then(|x| x.as_bool()).unwrap_or(false);
        s.mesh_fit = v.get("meshFit").and_then(|m| m.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
        // Values from a hand-edited file: keep the mesh in the range the controls allow.
        if !(2..=8).contains(&s.mesh_cols) || !(2..=8).contains(&s.mesh_rows) { s.mesh_cols = 4; s.mesh_rows = 4; s.mesh = vec![]; s.mesh_tan = vec![]; s.mesh_fit = vec![]; }
        s
    }
    /// The Bezier handles, only when they fit the mesh; None = automatic.
    pub fn tangents(&self) -> Option<&[f64]> {
        (self.mesh_tan.len() == (self.mesh_cols + 1) * (self.mesh_rows + 1) * 4).then_some(&self.mesh_tan[..])
    }
    /// The shape-following lattice, only when the switch is on and it fits the mesh; None = the regular one.
    pub fn fit_nodes(&self) -> Option<&[f64]> {
        (self.mesh_fit_on && self.mesh_fit.len() == (self.mesh_cols + 1) * (self.mesh_rows + 1) * 2).then_some(&self.mesh_fit[..])
    }
    /// Mesh offsets, always the right length (zeros when the stored list does not fit).
    pub fn mesh_offsets(&self) -> Vec<f64> {
        let n = (self.mesh_cols + 1) * (self.mesh_rows + 1) * 2;
        if self.mesh.len() == n { self.mesh.clone() } else { vec![0.0; n] }
    }
}

#[derive(Debug, Clone)]
pub struct Layer {
    /// "" in a hand-written file without ids (edit.rs gives it one when the show is first read).
    pub id: String, pub clip_id: String, pub visible: bool, pub opacity: f64, pub name: Option<String>,
    pub look: Look, pub mask: Option<String>, pub mask_invert: bool,
    /// The Slice this layer shows (None = the whole movie). The layer owns it (Show.swift `Layer.cut`);
    /// shows before 0.3.10 kept the cuts on the clip and named one with `cutID` (read as a fallback).
    pub cut: Option<Cut>,
    /// The id of `cut` (or the legacy `cutID` when the cut is not found).
    pub cut_id: Option<String>,
    /// Locked in the Preview (Show.swift `locked`, Mac #389): not picked, moved or deleted there; the Layers list still picks it.
    pub locked: bool,
}

/// The Screen's edge blend (fractions of its width / height, and the gamma of the fade).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blend { pub l: f64, pub r: f64, pub t: f64, pub b: f64, pub gamma: f64 }
impl Default for Blend { fn default() -> Self { Blend { l: 0.0, r: 0.0, t: 0.0, b: 0.0, gamma: 2.2 } } }

#[derive(Debug, Clone)]
pub struct Output { pub id: String, pub name: String, pub layers: Vec<Layer>, pub blend: Blend,
    /// Its window hidden (Mac #419 OutputConfig.hidden); it still plays and follows. Older shows have none: shown.
    pub hidden: bool }
#[derive(Debug, Clone)]
pub struct Seat { pub id: String, pub name: String, pub outputs: Vec<Output> }

static FOOTAGE: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Folders also searched by file name (set while a show from the master is open).
pub fn set_footage_folders(f: Vec<PathBuf>) { *FOOTAGE.lock().unwrap() = f; }
fn footage_folders() -> Vec<PathBuf> { FOOTAGE.lock().unwrap().clone() }

#[derive(Debug, Clone)]
pub struct ShowFile {
    pub folder: PathBuf,
    pub title: String,
    pub clips: Vec<Clip>,
    pub seats: Vec<Seat>,
    /// Loop together (one common loop length for every machine) and its fixed length (0 = automatic).
    pub loop_together: bool,
    pub loop_length: f64,
    /// The clip the loop length follows (Show.swift loopClip).
    pub loop_clip: Option<String>,
}

fn outputs_of(v: Option<&Value>) -> Vec<Output> {
    v.and_then(|o| o.as_array()).map(|outs| outs.iter().map(|o| {
        let mut layers: Vec<Layer> = o.get("layers").and_then(|l| l.as_array()).map(|ls| ls.iter().filter_map(|l| {
            Some(Layer {
                id: l.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                clip_id: l.get("clipID")?.as_str()?.to_string(),
                visible: l.get("visible").and_then(|v| v.as_bool()).unwrap_or(true),
                opacity: l.get("opacity").and_then(|v| v.as_f64()).unwrap_or(1.0),
                name: l.get("name").and_then(|v| v.as_str()).map(String::from),
                look: Look::read(l.get("look")),
                mask: l.get("mask").and_then(|v| v.as_str()).map(String::from),
                mask_invert: l.get("maskInvert").and_then(|v| v.as_bool()).unwrap_or(false),
                cut: l.get("cut").and_then(Cut::read),
                cut_id: l.get("cut").and_then(|c| c.get("id")).or_else(|| l.get("cutID")).and_then(|v| v.as_str()).map(String::from),
                locked: l.get("locked").and_then(|v| v.as_bool()).unwrap_or(false),
            })
        }).collect()).unwrap_or_default();
        // A hand-written file may have no ids: each layer still needs its own (to be chosen by).
        for (k, l) in layers.iter_mut().enumerate() { if l.id.is_empty() { l.id = format!("auto-{k}"); } }
        let mut blend = Blend::default();
        if let Some(b) = o.get("blend") {
            let n = |k: &str, d: f64| b.get(k).and_then(|x| x.as_f64()).unwrap_or(d);
            blend = Blend { l: n("l", 0.0), r: n("r", 0.0), t: n("t", 0.0), b: n("b", 0.0), gamma: n("gamma", 2.2) };
        } else {
            // 0.3.4 and before kept the edge blend on each layer: the Screen takes the widest of each side.
            let mx = |f: fn(&Look) -> f64| layers.iter().map(|l| f(&l.look)).fold(0.0, f64::max);
            blend.l = mx(|s| s.blend_l); blend.r = mx(|s| s.blend_r); blend.t = mx(|s| s.blend_t); blend.b = mx(|s| s.blend_b);
            if let Some(l) = layers.iter().find(|l| l.look.blend_l + l.look.blend_r + l.look.blend_t + l.look.blend_b > 0.0) {
                blend.gamma = l.look.blend_gamma;
            }
        }
        blend.gamma = blend.gamma.clamp(0.5, 4.0);
        Output { id: o.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(), name: o.get("name").and_then(|v| v.as_str()).unwrap_or("Screen").to_string(), layers, blend,
            hidden: o.get("hidden").and_then(|v| v.as_bool()).unwrap_or(false) }
    }).collect()).unwrap_or_default()
}

impl ShowFile {
    pub fn read(path: &Path) -> Result<ShowFile, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        // A file saved by a Windows editor may start with a byte order mark.
        Self::parse(text.trim_start_matches('\u{feff}'), path)
    }

    pub fn parse(text: &str, path: &Path) -> Result<ShowFile, String> {
        let j: Value = serde_json::from_str(text).map_err(|e| format!("not a SyncPlayer show: {e}"))?;
        let clips: Vec<Clip> = j.get("clips").and_then(|c| c.as_array()).ok_or("no clips")?.iter().filter_map(|c| {
            Some(Clip { id: c.get("id")?.as_str()?.to_string(), path: c.get("path")?.as_str()?.to_string(),
                cuts: c.get("cuts").and_then(|k| k.as_array()).map(|a| a.iter().filter_map(Cut::read).collect()).unwrap_or_default() })
        }).collect();
        let mut seats: Vec<Seat> = j.get("seats").and_then(|s| s.as_array()).map(|ss| ss.iter().enumerate().map(|(k, s)| Seat {
            id: s.get("id").and_then(|v| v.as_str()).map(String::from).unwrap_or(format!("seat{k}")),
            name: s.get("name").and_then(|v| v.as_str()).unwrap_or("A").to_string(),
            outputs: outputs_of(s.get("outputs")),
        }).collect()).unwrap_or_default();
        // Versions 1–2 have no seats: their top-level outputs are seat "A" (as Show.swift reads them).
        if seats.is_empty() {
            let outs = outputs_of(j.get("outputs"));
            if !outs.is_empty() { seats.push(Seat { id: "A".into(), name: "A".into(), outputs: outs }); }
        }
        if seats.is_empty() { return Err("the show has no seats".into()); }
        // An older show: the layer names one of its clip's cuts with `cutID`.
        for l in seats.iter_mut().flat_map(|s| s.outputs.iter_mut()).flat_map(|o| o.layers.iter_mut()) {
            if l.cut.is_some() { continue; }
            let Some(k) = l.cut_id.as_deref() else { continue };
            l.cut = clips.iter().find(|c| c.id == l.clip_id).and_then(|c| c.cuts.iter().find(|c| c.id == k)).cloned();
        }
        Ok(ShowFile {
            folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
            title: path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            loop_clip: j.get("loopClip").and_then(|v| v.as_str()).map(String::from),
            clips, seats,
            loop_together: j.get("loopTogether").and_then(|v| v.as_bool()).unwrap_or(true),
            loop_length: j.get("loopLength").and_then(|v| v.as_f64()).unwrap_or(0.0),
        })
    }

    pub fn clip(&self, id: &str) -> Option<&Clip> { self.clips.iter().find(|c| c.id == id) }

    /// The Cut a layer shows (None = the whole movie, or the Cut is gone).
    pub fn cut<'a>(&self, l: &'a Layer) -> Option<&'a Cut> { l.cut.as_ref() }

    /// Relative paths (a Collect Files folder) are next to the show; Mac absolute paths are looked
    /// up by file name next to the show and in its `movies` folder.
    pub fn clip_path(&self, id: &str) -> Option<PathBuf> { self.find(&self.clip(id)?.path) }

    /// A file the show names (movie or mask): relative to the show, else by name next to it or in
    /// its `movies` / `masks` folder.
    pub fn find(&self, path: &str) -> Option<PathBuf> { find_file(&self.folder, path) }

    pub fn clip_label(&self, l: &Layer) -> String {
        l.name.clone().or_else(|| self.clip(&l.clip_id).map(|c| c.path.rsplit(['/', '\\']).next().unwrap_or(&c.path).to_string()))
            .unwrap_or(l.clip_id.clone())
    }
}

/// A file a show in `folder` names (movie or mask): relative to the show, else by name next to it or in
/// its `movies` / `masks` folder, or in the folder of this PC's own show.
pub fn find_file(folder: &Path, path: &str) -> Option<PathBuf> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
    let mut cands = vec![];
    if !path.starts_with('/') { cands.push(folder.join(path)); }
    cands.push(folder.join(&name));
    cands.push(folder.join("movies").join(&name));
    cands.push(folder.join("masks").join(&name));
    // A show handed over by the master (docs/protocol.md "Show sharing") lives in app data; its
    // movies are looked up by name in the folder of this PC's own show.
    for f in footage_folders() {
        cands.push(f.join(&name));
        cands.push(f.join("movies").join(&name));
        cands.push(f.join("masks").join(&name));
    }
    cands.into_iter().find(|p| p.is_file())
}

/// What makes two Footage paths "the same movie" (Show.swift fileKey, Mac #300): a file that is found is
/// known by its size and name (a copy, another way to write its path or a link to it are the same movie);
/// one that is not found, by its path written one way (edit::path_key). Kept, as it runs on every change.
pub fn file_key(folder: &Path, path: &str) -> String {
    thread_local! { static KEYS: std::cell::RefCell<std::collections::HashMap<(PathBuf, String), String>> = Default::default(); }
    let at = (folder.to_path_buf(), path.to_string());
    if let Some(k) = KEYS.with(|m| m.borrow().get(&at).cloned()) { return k; }
    let key = find_file(folder, path).and_then(|f| {
        let real = std::fs::canonicalize(&f).unwrap_or(f);
        let size = std::fs::metadata(&real).ok()?.len();
        Some(format!("{size}|{}", real.file_name()?.to_string_lossy().to_lowercase()))
    }).unwrap_or_else(|| crate::edit::path_key(path));
    KEYS.with(|m| { let mut m = m.borrow_mut(); if m.len() > 2000 { m.clear(); } m.insert(at, key.clone()); });
    key
}

#[cfg(test)]
mod tests {
    /// docs/design/slice-vectors.json (what a Slice shows): the mask picture agrees with the shared test points.
    /// Points outside the picture and Slices without a closed path never reach `mask_picture` (the player
    /// uses no mask then), so those are skipped here.
    #[test]
    fn the_mask_picture_agrees_with_the_shared_slice_vectors() {
        let path = format!("{}/../../docs/design/slice-vectors.json", env!("CARGO_MANIFEST_DIR"));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("slice-vectors.json")).expect("json");
        let (mut checked, mut cases) = (0, 0);
        for c in v["cases"].as_array().expect("cases") {
            let name = c["name"].as_str().unwrap_or("?");
            let json = serde_json::json!({ "id": "k", "name": "v", "shape": c["shape"]["points"], "open": c["shape"]["open"],
                                           "paths": c["paths"], "invert": c["invert"] });
            let cut = Cut::read(&json).unwrap_or_else(|| panic!("{name}: not a Cut"));
            if cut.closed_paths().is_empty() { continue; }
            cases += 1;
            let (w, h, px) = cut.mask_picture(1.0, 512);
            for (p, want) in c["points"].as_array().unwrap().iter().zip(c["expect"].as_array().unwrap()) {
                let (x, y) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
                if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y) { continue; }
                let (ix, iy) = ((x * w as f64) as usize, (y * h as f64) as usize);
                let shown = px[(iy * w as usize + ix) * 4] > 127;
                assert_eq!(shown, want.as_bool().unwrap(), "{name} at ({x}, {y})");
                checked += 1;
            }
        }
        assert!(cases >= 14 && checked > 2000, "{cases} cases, {checked} points");
    }

    /// Mac #419: `hidden` is read; a show without it (older, or from Windows before) opens with every Screen shown.
    #[test]
    fn a_screens_hidden_word_is_read_and_missing_means_shown() {
        let v = serde_json::json!([{ "id": "a", "name": "A", "layers": [], "hidden": true }, { "id": "b", "name": "B", "layers": [] }]);
        let outs = outputs_of(Some(&v));
        assert_eq!(outs.iter().map(|o| o.hidden).collect::<Vec<_>>(), vec![true, false]);
    }

    use super::*;
    #[test]
    fn a_copy_of_a_movie_has_its_key() {
        // Mac #300: a file that is there is known by size and name; one that is not, by its path
        let dir = std::env::temp_dir().join(format!("syncplayer-key-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("movies")).unwrap();
        std::fs::create_dir_all(dir.join("copy")).unwrap();
        std::fs::write(dir.join("movies").join("a.mp4"), b"12345").unwrap();
        std::fs::write(dir.join("copy").join("a.mp4"), b"12345").unwrap();
        std::fs::write(dir.join("copy").join("b.mp4"), b"123").unwrap();
        let k = |p: &str| file_key(&dir, p);
        assert_eq!(k("movies/a.mp4"), k("copy/a.mp4"));
        assert_eq!(k("movies/a.mp4"), k("/Users/someone/a.mp4"), "found by name next to the show");
        assert_ne!(k("movies/a.mp4"), k("copy/b.mp4"));
        assert_eq!(k("gone/./x.mp4"), "gone/x.mp4");
        std::fs::remove_dir_all(&dir).ok();
    }
    #[test]
    fn reads_v1_without_seats() {
        let s = ShowFile::parse(r#"{"version":1,"clips":[{"id":"c1","path":"/Users/x/a.mp4"}],
            "outputs":[{"name":"o","layers":[{"clipID":"c1","look":{}}]}]}"#, Path::new("C:/t/s.syncshow")).unwrap();
        assert_eq!(s.seats.len(), 1);
        assert_eq!(s.seats[0].outputs[0].layers[0].clip_id, "c1");
        assert_eq!(s.seats[0].outputs[0].layers[0].opacity, 1.0);
    }
    #[test]
    fn reads_cuts_and_draws_the_outline() {
        let s = ShowFile::parse(r#"{"version":3,"clips":[{"id":"c1","path":"a.mp4","cuts":[
            {"id":"k1","name":"Sofa","x":0.5,"y":0.25,"w":0.5,"h":0.5,
             "shape":[{"x":0,"y":0},{"x":1,"y":0},{"x":1,"y":1},{"x":0,"y":1}]}]}],
            "seats":[{"id":"s1","name":"A","outputs":[{"name":"o","layers":[{"clipID":"c1","cutID":"k1"}]}]}]}"#,
            Path::new("C:/t/s.syncshow")).unwrap();
        let l = &s.seats[0].outputs[0].layers[0];
        let c = s.cut(l).unwrap();
        assert_eq!((c.name.as_str(), c.x, c.w), ("Sofa", 0.5, 0.5));
        // a square covering the whole cut: white everywhere; a 16:9 movie, cut 0.5 x 0.5 = 16:9 part
        let (w, h, px) = c.mask_picture(16.0 / 9.0, 64);
        assert_eq!((w, h), (64, 36));
        assert!(px.chunks(4).all(|p| p[0] > 250));
    }
    #[test]
    fn a_triangle_covers_about_half() {
        let c = Cut { id: "k".into(), name: "t".into(), x: 0.0, y: 0.0, w: 1.0, h: 1.0, invert: false, open: false, more: vec![],
            shape: vec![CutPoint { x: 0.0, y: 0.0, out: None, inn: None }, CutPoint { x: 1.0, y: 0.0, out: None, inn: None },
                        CutPoint { x: 0.0, y: 1.0, out: None, inn: None }] };
        let (_, _, px) = c.mask_picture(1.0, 100);
        let on: f64 = px.chunks(4).map(|p| p[0] as f64 / 255.0).sum::<f64>() / (px.len() / 4) as f64;
        assert!((on - 0.5).abs() < 0.03, "{on}");
    }
    #[test]
    fn several_closed_paths_cut_together_and_open_ones_do_not() {
        let pt = |x: f64, y: f64| CutPoint { x, y, out: None, inn: None };
        let sq = |x: f64, y: f64| vec![pt(x, y), pt(x + 0.3, y), pt(x + 0.3, y + 0.3), pt(x, y + 0.3)];
        let read = |j: &str| Cut::read(&serde_json::from_str(j).unwrap()).unwrap();
        // the file of the Mac (#158): the first path in "shape", the others in "paths"
        let c = read(r#"{"id":"k","x":0,"y":0,"w":1,"h":1,
            "shape":[{"x":0.1,"y":0.1},{"x":0.4,"y":0.1},{"x":0.4,"y":0.4},{"x":0.1,"y":0.4}],
            "paths":[{"points":[{"x":0.6,"y":0.6},{"x":0.9,"y":0.6},{"x":0.9,"y":0.9},{"x":0.6,"y":0.9}]},
                     {"points":[{"x":0.6,"y":0.1},{"x":0.9,"y":0.1},{"x":0.9,"y":0.4}],"open":true},
                     {"points":[{"x":0.2,"y":0.7}]}]}"#);
        assert_eq!(c.more.len(), 2, "a closed path of 1 point is no path");
        assert_eq!(c.closed_paths().len(), 2, "the open one does not cut");
        let (w, _, px) = c.mask_picture(1.0, 100);
        let at = |x: usize, y: usize| px[(y * w as usize + x) * 4];
        assert!(at(25, 25) > 250 && at(75, 75) > 250, "inside either closed path shows");
        assert!(at(80, 20) < 5 && at(50, 50) < 5, "inside the open path and between the paths: cut away");
        let inv = Cut { invert: true, ..c.clone() }.mask_picture(1.0, 100).2;
        assert!(inv[(25 * 100 + 25) * 4] < 5 && inv[(50 * 100 + 50) * 4] > 250, "swapped for the whole union");
        // written back as read; one closed path is written as before (no "open", no "paths")
        let mut v = serde_json::json!({"keep": 1, "open": true, "paths": []});
        c.write(&mut v);
        assert_eq!(Cut::read(&v).unwrap(), c);
        assert_eq!(v["keep"], 1);
        let one = Cut { more: vec![], ..c.clone() };
        let mut v = serde_json::json!({"open": true, "paths": [1]});
        one.write(&mut v);
        assert!(v.get("open").is_none() && v.get("paths").is_none());
        // an empty first path: the next one moves up; an open first path keeps its flag
        let up = read(r#"{"id":"k","shape":[],"paths":[{"points":[{"x":0.1,"y":0.1}],"open":true}]}"#);
        assert_eq!((up.shape.len(), up.open, up.more.len()), (1, true, 0));
        assert!(up.closed_paths().is_empty());
        // the editor's copy of one path, put back
        let mut view = c.viewing(1);
        assert_eq!((view.shape.len(), view.shape[0].x, view.more.len()), (4, 0.6, 0));
        view = c.viewing(2);
        assert!(view.open);
        view.shape.push(pt(0.6, 0.1));
        view.open = false;
        let back = c.merged(2, view);
        assert_eq!(back.closed_paths().len(), 3, "closing a path makes it cut");
        assert_eq!(back.shape, c.shape);
        // a path left with too few points goes, the others stay
        let mut gone = c.viewing(1);
        gone.shape.truncate(2);
        assert_eq!(c.merged(1, gone).path_count(), 2);
        // the frame fits the box around all closed paths, every path keeping its place
        let mut f = Cut { more: vec![CutPath { points: sq(0.6, 0.6), open: false }], shape: sq(0.1, 0.1), ..c.clone() };
        f.fit_rect_to_shape();
        assert!((f.x - 0.1).abs() < 1e-9 && (f.w - 0.8).abs() < 1e-9, "{f:?}");
        assert!((f.more[0].points[2].x - 1.0).abs() < 1e-9);
        // and goes back to the whole frame, every point and handle at its old place in the movie (Mac #169)
        let mut b = Cut { more: vec![CutPath { points: sq(0.6, 0.6), open: false }], shape: sq(0.1, 0.1), ..c.clone() };
        b.shape[1].out = Some((0.3, 0.05));
        let before = b.clone();
        assert!(before.is_whole_frame());
        b.fit_rect_to_shape();
        assert!(!b.is_whole_frame());
        b.reset_rect_to_frame();
        assert!(b.is_whole_frame());
        let near = |a: f64, c: f64| (a - c).abs() < 1e-9;
        for (p, q) in b.shape.iter().chain(&b.more[0].points).zip(before.shape.iter().chain(&before.more[0].points)) {
            assert!(near(p.x, q.x) && near(p.y, q.y), "{p:?} {q:?}");
        }
        let (o, o0) = (b.shape[1].out.unwrap(), before.shape[1].out.unwrap());
        assert!(near(o.0, o0.0) && near(o.1, o0.1));
    }
    #[test]
    fn reads_v3_seats() {
        let s = ShowFile::parse(r#"{"version":3,"clips":[{"id":"c1","path":"a.mp4"},{"id":"c2","path":"b.mp4"}],
            "seats":[{"id":"s1","name":"A","outputs":[{"name":"o","layers":[{"clipID":"c1"}]}]},
                     {"id":"s2","name":"B","outputs":[{"name":"o","layers":[{"clipID":"c1"},{"clipID":"c2","opacity":0.5,"visible":false}]}]}]}"#,
            Path::new("C:/t/s.syncshow")).unwrap();
        assert_eq!(s.seats[1].name, "B");
        let l = &s.seats[1].outputs[0].layers[1];
        assert_eq!((l.opacity, l.visible), (0.5, false));
        // without ids in the file, the layers still differ
        assert_ne!(s.seats[1].outputs[0].layers[0].id, s.seats[1].outputs[0].layers[1].id);
    }
}
