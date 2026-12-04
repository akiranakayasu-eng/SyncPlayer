//! A mesh that follows a Cut's outline (`meshFitOn` / `meshFit`; the Mac's MeshFit.swift, ported).
//! The Mac makes the switch; here the stored lattice is played (warp.rs), and made again when an edit
//! on this PC changes the outline, the layer's Cut or the mesh size, as the Mac does after every change.
use crate::show::Cut;
use serde_json::{json, Value};

type P = (f64, f64);

/// The outline (the first closed path, Mac #158) as a closed polyline in (u, v) (v points up), counter-clockwise.
fn outline(cut: &Cut) -> Vec<P> {
    let Some(sh) = cut.closed_paths().first().copied() else { return vec![] };
    let steps = 16;
    let mut pts = vec![];
    for i in 0..sh.len() {
        let (a, b) = (&sh[i], &sh[(i + 1) % sh.len()]);
        let c1 = a.out.unwrap_or((a.x, a.y));
        let c2 = b.inn.unwrap_or((b.x, b.y));
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            let u = 1.0 - t;
            let x = u * u * u * a.x + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * b.x;
            let y = u * u * u * a.y + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * b.y;
            pts.push((x, 1.0 - y));
        }
    }
    let area: f64 = (0..pts.len()).map(|i| { let (p, q) = (pts[i], pts[(i + 1) % pts.len()]); p.0 * q.1 - q.0 * p.1 }).sum();
    if area < 0.0 { pts.reverse(); }
    pts
}

fn length(a: P, b: P) -> f64 { ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() }

/// `count + 1` points spread evenly (by length) along a polyline, ends included.
fn resample(path: &[P], count: usize) -> Vec<P> {
    let mut acc = vec![0.0];
    for i in 1..path.len() { acc.push(acc[i - 1] + length(path[i], path[i - 1])); }
    let total = acc[acc.len() - 1];
    if total <= 1e-9 { return vec![path[0]; count + 1]; }
    let mut seg = 1;
    (0..=count).map(|k| {
        let d = total * k as f64 / count as f64;
        while seg < path.len() - 1 && acc[seg] < d { seg += 1; }
        let l = acc[seg] - acc[seg - 1];
        let t = if l > 1e-12 { (d - acc[seg - 1]) / l } else { 0.0 };
        let (a, b, t) = (path[seg - 1], path[seg], t.clamp(0.0, 1.0));
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }).collect()
}

/// The part of a closed polyline from vertex a to vertex b going forward (wrapping).
fn part(pts: &[P], a: usize, b: usize) -> Vec<P> {
    let mut out = vec![pts[a]];
    let mut i = a;
    while i != b { i = (i + 1) % pts.len(); out.push(pts[i]); }
    if out.len() >= 2 { out } else { vec![pts[a], pts[a]] }
}

/// Each mesh point's place in the picture (u, v per point, in the order of `mesh`), or None when
/// the Cut has no outline to follow.
pub fn nodes(cut: &Cut, cols: usize, rows: usize) -> Option<Vec<f64>> {
    if cut.closed_paths().is_empty() || cut.invert || cols < 2 || rows < 2 { return None; }
    let pts = outline(cut);
    if pts.len() < 4 { return None; }
    let lo = pts.iter().fold(pts[0], |m, p| (m.0.min(p.0), m.1.min(p.1)));
    let hi = pts.iter().fold(pts[0], |m, p| (m.0.max(p.0), m.1.max(p.1)));
    // The outline's corners: its points nearest the four corners of its box, if they come in order.
    let nearest = |c: P| {
        let (mut best, mut bd) = (0, f64::INFINITY);
        for (i, p) in pts.iter().enumerate() { let d = length(*p, c); if d < bd { bd = d; best = i; } }
        best
    };
    let mut idx = [nearest((lo.0, lo.1)), nearest((hi.0, lo.1)), nearest((hi.0, hi.1)), nearest((lo.0, hi.1))];
    let n = pts.len();
    let d: Vec<usize> = idx.iter().map(|i| (i + n - idx[0]) % n).collect();
    if !(d[1] > 0 && d[1] < d[2] && d[2] < d[3]) {
        let first = idx[0];
        for (k, i) in idx.iter_mut().enumerate() { *i = (first + n * k / 4) % n; }
    }
    let bottom = resample(&part(&pts, idx[0], idx[1]), cols); // left to right
    let right = resample(&part(&pts, idx[1], idx[2]), rows);  // bottom to top
    let top = resample(&part(&pts, idx[2], idx[3]), cols);    // right to left
    let left = resample(&part(&pts, idx[3], idx[0]), rows);   // top to bottom
    let (w, h) = (cols + 1, rows + 1);
    let mut g = vec![(0.0, 0.0); w * h];
    let at = |i: usize, j: usize| j * w + i;
    let (bl, br, tr, tl) = (bottom[0], bottom[cols], top[0], top[cols]);
    for j in 0..h {
        for i in 0..w {
            let (s, t) = (i as f64 / cols as f64, j as f64 / rows as f64);
            let (b, tp, l, r) = (bottom[i], top[cols - i], left[rows - j], right[j]);
            let mix = |k: fn(P) -> f64| {
                let corners = k(bl) * ((1.0 - s) * (1.0 - t)) + k(br) * (s * (1.0 - t)) + k(tr) * (s * t) + k(tl) * ((1.0 - s) * t);
                k(b) * (1.0 - t) + k(tp) * t + k(l) * (1.0 - s) + k(r) * s - corners
            };
            g[at(i, j)] = (mix(|p| p.0), mix(|p| p.1));
        }
    }
    // The edge is the outline itself; the inside is smoothed (each point the mean of its four neighbours).
    for i in 0..w { g[at(i, 0)] = bottom[i]; g[at(i, rows)] = top[cols - i]; }
    for j in 0..h { g[at(0, j)] = left[rows - j]; g[at(cols, j)] = right[j]; }
    for _ in 0..80 {
        for j in 1..rows {
            for i in 1..cols {
                let (a, b, c, d) = (g[at(i - 1, j)], g[at(i + 1, j)], g[at(i, j - 1)], g[at(i, j + 1)]);
                g[at(i, j)] = ((a.0 + b.0 + c.0 + d.0) / 4.0, (a.1 + b.1 + c.1 + d.1) / 4.0);
            }
        }
    }
    Some(g.iter().flat_map(|p| [p.0.clamp(0.0, 1.0), p.1.clamp(0.0, 1.0)]).collect())
}

/// How many inside points fall outside the outline plus how many mesh cells are folded over (0: the
/// lattice follows the shape cleanly; MeshFit.swift `trouble`, a deep notch cannot).
pub fn trouble(cut: &Cut, nodes: &[f64], cols: usize, rows: usize) -> usize {
    let (w, h) = (cols + 1, rows + 1);
    let poly = outline(cut);
    if nodes.len() != w * h * 2 || poly.len() < 3 { return 0; }
    let at = |i: usize, j: usize| (nodes[(j * w + i) * 2], nodes[(j * w + i) * 2 + 1]);
    let inside = |p: P| (0..poly.len()).filter(|&i| {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0
    }).count() % 2 == 1;
    let cross = |p: P, q: P, r: P| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    let mut bad = (1..rows).flat_map(|j| (1..cols).map(move |i| (i, j))).filter(|&(i, j)| !inside(at(i, j))).count();
    for j in 0..rows {
        for i in 0..cols {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            bad += usize::from(cross(a, b, d) <= 0.0 || cross(c, d, b) <= 0.0);
        }
    }
    bad
}

/// Every layer whose switch is on gets the lattice of its Cut's outline as it is now (an empty one
/// when there is nothing to follow). A lattice that is already the same is left as written.
pub fn refresh(doc: &mut Value) {
    let clips = doc["clips"].clone();
    let Some(seats) = doc.get_mut("seats").and_then(Value::as_array_mut) else { return };
    for s in seats {
        for o in s.get_mut("outputs").and_then(Value::as_array_mut).into_iter().flatten() {
            for layer in o.get_mut("layers").and_then(Value::as_array_mut).into_iter().flatten() {
                if layer["look"]["meshFitOn"].as_bool() != Some(true) { continue; }
                let cut = clips.as_array().and_then(|a| a.iter().find(|c| c["id"] == layer["clipID"]))
                    .and_then(|c| c["cuts"].as_array())
                    .and_then(|a| a.iter().find(|k| k["id"] == layer["cutID"]))
                    .and_then(Cut::read);
                let size = |k: &str| layer["look"][k].as_i64().unwrap_or(4).clamp(0, 8) as usize;
                let made = cut.and_then(|c| nodes(&c, size("meshCols"), size("meshRows"))).unwrap_or_default();
                let now: Vec<f64> = layer["look"]["meshFit"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
                let same = now.len() == made.len() && now.iter().zip(&made).all(|(a, b)| (a - b).abs() < 1e-9);
                if !same { layer["look"]["meshFit"] = json!(made); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::CutPoint;

    fn cut(points: &[P]) -> Cut {
        Cut { id: "k".into(), name: "k".into(), x: 0.0, y: 0.0, w: 1.0, h: 1.0, invert: false, open: false, more: vec![],
            shape: points.iter().map(|&(x, y)| CutPoint { x, y, out: None, inn: None }).collect() }
    }

    fn close(a: &[f64], b: &[f64]) -> bool { a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6) }

    #[test]
    fn a_square_outline_gives_the_regular_lattice_of_its_part() {
        // the left half of the picture, written top left, top right, bottom right, bottom left
        let got = nodes(&cut(&[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (0.0, 1.0)]), 4, 4).unwrap();
        let want: Vec<f64> = (0..=4).flat_map(|j| (0..=4).flat_map(move |i| [i as f64 / 8.0, j as f64 / 4.0])).collect();
        assert!(close(&got, &want), "{got:?}");
        // the same square the other way round
        let other = nodes(&cut(&[(0.0, 0.0), (0.0, 1.0), (0.5, 1.0), (0.5, 0.0)]), 4, 4).unwrap();
        assert!(close(&other, &want), "{other:?}");
    }

    #[test]
    fn no_outline_no_lattice() {
        assert!(nodes(&cut(&[(0.0, 0.0), (1.0, 0.0)]), 4, 4).is_none());
        let mut k = cut(&[(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)]);
        assert!(nodes(&k, 4, 4).is_some_and(|n| n.len() == 50 && n.iter().all(|v| (0.0..=1.0).contains(v))));
        k.invert = true;
        assert!(nodes(&k, 4, 4).is_none());
    }

    #[test]
    fn a_deep_notch_is_reported() {
        let square = cut(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]);
        assert_eq!(trouble(&square, &nodes(&square, 4, 4).unwrap(), 4, 4), 0);
        let u = cut(&[(0.0, 0.0), (0.2, 0.0), (0.2, 0.9), (0.8, 0.9), (0.8, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]);
        assert!(trouble(&u, &nodes(&u, 4, 4).unwrap(), 4, 4) > 0);
        assert_eq!(trouble(&u, &[], 4, 4), 0);
    }

    #[test]
    fn only_layers_with_the_switch_are_made_again() {
        let mut doc = json!({ "clips": [{ "id": "c", "cuts": [{ "id": "k", "x": 0, "y": 0, "w": 1, "h": 1,
                "shape": [{ "x": 0, "y": 0 }, { "x": 0.5, "y": 0 }, { "x": 0.5, "y": 1 }, { "x": 0, "y": 1 }] }] }],
            "seats": [{ "outputs": [{ "layers": [
                { "clipID": "c", "cutID": "k", "look": { "meshFitOn": true, "meshCols": 2, "meshRows": 2 } },
                { "clipID": "c", "cutID": "k", "look": { "meshCols": 2, "meshRows": 2 } },
                { "clipID": "c", "look": { "meshFitOn": true, "meshFit": [0.5] } } ] }] }] });
        refresh(&mut doc);
        let layers = &doc["seats"][0]["outputs"][0]["layers"];
        assert_eq!(layers[0]["look"]["meshFit"].as_array().unwrap().len(), 18);
        assert_eq!(layers[0]["look"]["meshFit"][4], json!(0.5));
        assert!(layers[1]["look"].get("meshFit").is_none());
        // no Cut: nothing to follow
        assert_eq!(layers[2]["look"]["meshFit"], json!([]));
    }
}
