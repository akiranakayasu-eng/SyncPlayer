//! Named layouts to switch between (docs/design/ui-layout-design-v0.md, 2.4 and 2.5): the Mac's
//! Workspaces.swift as Rust, so the Windows player (and later the shared core) keep the same six first
//! workspaces and read and write the same JSON. Pure data; kept per machine, never in a show.
use crate::layout::{Area, Axis, Layout, Node, PanelKind, Workspace};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Which of the three hide switches (left, right, status) are on in a workspace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenColumns {
    pub left: bool,
    pub right: bool,
    pub status: bool,
}

impl HiddenColumns {
    pub fn names(&self) -> Vec<&'static str> {
        [(self.left, "left"), (self.right, "right"), (self.status, "status")].iter().filter(|(on, _)| *on).map(|(_, n)| *n).collect()
    }
    pub fn from_names(names: &[&str]) -> HiddenColumns {
        HiddenColumns { left: names.contains(&"left"), right: names.contains(&"right"), status: names.contains(&"status") }
    }
}

/// The workspaces of this machine and which one is shown. Never empty.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceSet {
    list: Vec<Workspace>,
    current: String,
    hidden: BTreeMap<String, HiddenColumns>,
}

pub const VERSION: i64 = 1;
/// The most workspaces one machine keeps.
pub const MOST: usize = 20;

fn area(tabs: &[PanelKind], collapsed: bool) -> Node {
    Node::Area(Area { tabs: tabs.to_vec(), active: 0, collapsed })
}
fn split(axis: Axis, ratio: f64, a: Node, b: Node) -> Node {
    Node::Split { axis, ratio, a: Box::new(a), b: Box::new(b) }
}

/// The six workspaces a machine starts with (the Mac's `WorkspaceSet.presets`). Their name is empty: it is
/// shown in the app's language. The icons are the Mac's symbol names (Windows draws its own for them).
pub fn presets() -> Vec<Workspace> {
    use Axis::{H, V};
    use PanelKind::*;
    let w = |id: &str, icon: &str, root: Node, locked: bool| Workspace { id: id.into(), name: String::new(), icon: icon.into(), layout: Layout { root }, locked };
    vec![
        w("import", "square.and.arrow.down", split(H, 0.45, area(&[Footage], false),
            split(H, 0.64, split(V, 0.8, area(&[Preview], false), area(&[Debug], true)), area(&[Layers], false))), false),
        w("edit", "film", Layout::default().root, false),
        w("slice", "scissors", split(H, 0.17, area(&[Layers], false), split(H, 0.64, area(&[Preview], false), area(&[Slice, Properties], false))), false),
        w("adjust", "slider.horizontal.3", split(H, 0.2, area(&[Layers, Screens], false),
            split(H, 0.62, area(&[Preview], false), area(&[Properties, Setup], false))), false),
        w("seats", "map", split(H, 0.95, split(V, 0.6, area(&[SeatMap], false), split(H, 0.55, area(&[Screens], false), area(&[Setup], false))),
            area(&[Preview, Properties], true)), false),
        w("show", "play.fill", split(H, 0.66, area(&[Preview], false), split(V, 0.55, area(&[Debug], false), area(&[SeatMap], false))), true),
    ]
}

/// A workspace's name as shown: its own, or the first six's in the app's language.
pub fn title(w: &Workspace, japanese: bool) -> String {
    if !w.name.is_empty() { return w.name.clone(); }
    let (ja, en) = match w.id.as_str() {
        "import" => ("取り込み", "Import"),
        "edit" => ("編集", "Edit"),
        "slice" => ("Slice", "Slice"),
        "adjust" => ("調整", "Adjust"),
        "seats" => ("配置", "Seats"),
        "show" => ("本番", "Show"),
        _ => ("名前なし", "Untitled"),
    };
    (if japanese { ja } else { en }).to_string()
}

/// True when `new` differs from `old` only in what a locked workspace still allows: which tab of an area is
/// shown, and collapsed areas opened. Nothing moves, is added, taken away or made smaller.
pub fn moves_nothing(old: &Layout, new: &Layout) -> bool {
    fn same(a: &Node, b: &Node) -> bool {
        match (a, b) {
            (Node::Split { axis: x, ratio: r, a: a1, b: b1 }, Node::Split { axis: y, ratio: s, a: a2, b: b2 }) =>
                x == y && (r - s).abs() < 1e-9 && same(a1, a2) && same(b1, b2),
            (Node::Area(x), Node::Area(y)) => x.tabs == y.tabs && (x.collapsed || !y.collapsed),
            _ => false,
        }
    }
    same(&old.root, &new.root)
}

impl WorkspaceSet {
    /// The starting set. `edit` is the window this machine had (so nothing moves when the workspaces arrive).
    pub fn new(edit: Layout) -> WorkspaceSet {
        let list = presets().into_iter().map(|mut w| { if w.id == "edit" { w.layout = edit.clone(); } w }).collect();
        WorkspaceSet { list, current: "edit".into(), hidden: BTreeMap::new() }
    }

    pub fn list(&self) -> &[Workspace] { &self.list }
    pub fn current(&self) -> &str { &self.current }
    pub fn shown(&self) -> &Workspace { self.list.iter().find(|w| w.id == self.current).unwrap_or(&self.list[0]) }
    /// The hide switches kept for a workspace (the shown one's are the window's own).
    pub fn hidden(&self, id: &str) -> HiddenColumns { self.hidden.get(id).copied().unwrap_or_default() }

    /// Keeps a workspace's hide switches (all off is not written, as in the JSON).
    fn keep_hidden(&mut self, id: &str, h: HiddenColumns) {
        if h == HiddenColumns::default() { self.hidden.remove(id); } else { self.hidden.insert(id.to_string(), h); }
    }

    /// The first workspace that has this panel, the shown one first.
    pub fn holding(&self, kind: PanelKind) -> Option<String> {
        if self.shown().layout.find(kind).is_some() { return Some(self.current.clone()); }
        self.list.iter().find(|w| w.layout.find(kind).is_some()).map(|w| w.id.clone())
    }

    pub fn set_layout(&mut self, layout: Layout) {
        let current = self.current.clone();
        if let Some(w) = self.list.iter_mut().find(|w| w.id == current) { w.layout = layout; }
    }

    /// Shows another workspace. `now` are the hide switches as they are; the ones to set come back.
    pub fn select(&mut self, id: &str, now: HiddenColumns) -> Option<HiddenColumns> {
        if id == self.current || !self.list.iter().any(|w| w.id == id) { return None; }
        self.keep_hidden(&self.current.clone(), now);
        self.current = id.to_string();
        Some(self.hidden(id))
    }

    /// The id `step` places further round the list.
    pub fn neighbour(&self, step: i64) -> String {
        let n = self.list.len() as i64;
        let i = self.list.iter().position(|w| w.id == self.current).unwrap_or(0) as i64;
        self.list[(((i + step) % n + n) % n) as usize].id.clone()
    }

    fn fresh_id(&self) -> String {
        let mut n = 1;
        while self.list.iter().any(|w| w.id == format!("w{n}")) { n += 1; }
        format!("w{n}")
    }

    /// The shown layout as a new, unlocked workspace, which is then the shown one.
    pub fn add(&mut self, name: &str, now: HiddenColumns) {
        let name = name.trim();
        if name.is_empty() || self.list.len() >= MOST { return; }
        let w = Workspace { id: self.fresh_id(), name: name.into(), icon: "square.grid.2x2".into(), layout: self.shown().layout.clone(), locked: false };
        self.keep_hidden(&self.current.clone(), now);
        self.keep_hidden(&w.id, now);
        self.current = w.id.clone();
        self.list.push(w);
    }

    pub fn duplicate(&mut self, now: HiddenColumns, japanese: bool) {
        let name = title(self.shown(), japanese) + if japanese { " のコピー" } else { " copy" };
        self.add(&name, now);
    }

    pub fn rename(&mut self, name: &str) {
        let name = name.trim();
        let current = self.current.clone();
        if let (false, Some(w)) = (name.is_empty(), self.list.iter_mut().find(|w| w.id == current)) { w.name = name.into(); }
    }

    /// Takes the shown workspace away and shows the one before it. Not the last one.
    pub fn remove(&mut self) -> Option<HiddenColumns> {
        if self.list.len() <= 1 { return None; }
        let i = self.list.iter().position(|w| w.id == self.current)?;
        self.hidden.remove(&self.current);
        self.list.remove(i);
        self.current = self.list[i.saturating_sub(1)].id.clone();
        Some(self.hidden(&self.current.clone()))
    }

    pub fn set_locked(&mut self, locked: bool) {
        let current = self.current.clone();
        if let Some(w) = self.list.iter_mut().find(|w| w.id == current) { w.locked = locked; }
    }

    /// The shown workspace as it was at the start (one of the six), or as the plain window (one added later).
    pub fn reset(&mut self, edit: &Layout) {
        let current = self.current.clone();
        let Some(i) = self.list.iter().position(|w| w.id == current) else { return };
        let start = presets().into_iter().find(|w| w.id == current);
        let layout = if current == "edit" { edit.clone() } else { start.as_ref().map(|s| s.layout.clone()).unwrap_or_else(|| edit.clone()) };
        self.list[i].layout = layout.clone();
        if let Some(s) = start { self.list[i] = Workspace { id: s.id, name: String::new(), icon: s.icon, layout, locked: s.locked }; }
        self.hidden.remove(&current);
    }

    // JSON (the Mac's: version, current, workspaces with their hidden switches)

    pub fn to_value(&self) -> Value {
        let list: Vec<Value> = self.list.iter().map(|w| {
            let mut o = w.to_value();
            let h = self.hidden(&w.id).names();
            if !h.is_empty() { o["hidden"] = json!(h); }
            o
        }).collect();
        json!({ "version": VERSION, "current": self.current, "workspaces": list })
    }

    pub fn to_json(&self) -> String { self.to_value().to_string() }

    fn entries(value: &Value) -> Option<Vec<(Workspace, Option<HiddenColumns>)>> {
        if value.get("version")?.as_i64()? != VERSION { return None; }
        let mut seen = std::collections::HashSet::new();
        let list: Vec<_> = value.get("workspaces")?.as_array()?.iter().filter_map(|v| {
            let w = Workspace::parse(v)?;
            if w.id.is_empty() || !seen.insert(w.id.clone()) { return None; }
            let h = v.get("hidden").and_then(Value::as_array).map(|a| HiddenColumns::from_names(&a.iter().filter_map(Value::as_str).collect::<Vec<_>>()));
            Some((w, h))
        }).take(MOST).collect();
        (!list.is_empty()).then_some(list)
    }

    /// None: not a saved set.
    pub fn parse(text: &str) -> Option<WorkspaceSet> {
        let value: Value = serde_json::from_str(text).ok()?;
        let entries = Self::entries(&value)?;
        let hidden = entries.iter().filter_map(|(w, h)| h.map(|h| (w.id.clone(), h))).collect();
        let list: Vec<Workspace> = entries.into_iter().map(|(w, _)| w).collect();
        let wanted = value.get("current").and_then(Value::as_str).unwrap_or("");
        let current = if list.iter().any(|w| w.id == wanted) { wanted.to_string() } else { list[0].id.clone() };
        Some(WorkspaceSet { list, current, hidden })
    }

    /// Adds the workspaces of an exported file (under new ids where one is taken). Returns how many came in.
    pub fn take(&mut self, text: &str) -> usize {
        let Some(entries) = serde_json::from_str::<Value>(text).ok().and_then(|v| Self::entries(&v)) else { return 0 };
        let mut added = 0;
        for (mut w, _) in entries {
            if self.list.len() >= MOST { break; }
            // A copy of one that is here already, unchanged, is not added again.
            if self.list.iter().any(|x| x.layout == w.layout && title(x, true) == title(&w, true) && x.locked == w.locked) { continue; }
            if self.list.iter().any(|x| x.id == w.id) {
                w.name = title(&w, true);
                w.id = self.fresh_id();
            }
            self.list.push(w);
            added += 1;
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none() -> HiddenColumns { HiddenColumns::default() }

    #[test]
    fn six_workspaces_to_start_with_edit_as_the_window_was() {
        let mut edit = Layout::default();
        edit = edit.resize("", 0.3).unwrap();
        let s = WorkspaceSet::new(edit.clone());
        let ids: Vec<&str> = s.list().iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["import", "edit", "slice", "adjust", "seats", "show"]);
        assert_eq!(s.current(), "edit");
        assert_eq!(s.shown().layout, edit);
        assert!(s.list()[5].locked && !s.list()[0].locked);
        assert_eq!(title(&s.list()[4], true), "配置");
        assert_eq!(title(&s.list()[4], false), "Seats");
        // the Mac's changes after the first design (Akira 2026-12-08): Import's middle is the preview,
        // Seats keeps the preview folded at the right, Adjust has no Layer beside Screen
        assert_eq!(s.list()[0].layout.find(PanelKind::Preview).map(|f| f.0), Some("baa".into()));
        let seats = &s.list()[4].layout;
        assert!(seats.area("b").is_some_and(|a| a.collapsed && a.tabs.contains(&PanelKind::Preview)));
    }

    #[test]
    fn switching_keeps_each_ones_hidden_columns() {
        let mut s = WorkspaceSet::new(Layout::default());
        let mine = HiddenColumns { left: true, right: false, status: true };
        assert_eq!(s.select("show", mine), Some(none()));
        assert_eq!(s.select("show", none()), None);
        assert_eq!(s.select("nope", none()), None);
        assert_eq!(s.select("edit", none()), Some(mine));
        assert_eq!(s.neighbour(1), "slice");
        assert_eq!(s.neighbour(-2), "show");
        assert_eq!(s.holding(PanelKind::Slice), Some("slice".into()));
    }

    #[test]
    fn add_rename_duplicate_remove_lock_and_reset() {
        let mut s = WorkspaceSet::new(Layout::default());
        s.add("  ", none());
        assert_eq!(s.list().len(), 6);
        s.add("Mine", none());
        assert_eq!((s.current(), s.list().len()), ("w1", 7));
        s.duplicate(none(), false);
        assert_eq!(title(s.shown(), false), "Mine copy");
        s.rename("Other");
        assert_eq!(title(s.shown(), true), "Other");
        assert_eq!(s.remove(), Some(none()));
        assert_eq!(s.current(), "w1");
        s.select("slice", none());
        s.set_layout(Layout::default());
        s.set_locked(true);
        s.rename("Cut it");
        s.reset(&Layout::default());
        assert_eq!(s.shown(), &presets()[2]);
        for _ in 0..30 { s.add("more", none()); }
        assert_eq!(s.list().len(), MOST);
        let mut one = WorkspaceSet::new(Layout::default());
        while one.list().len() > 1 { one.remove(); }
        assert_eq!(one.remove(), None);
    }

    #[test]
    fn json_round_trip_and_take() {
        let mut s = WorkspaceSet::new(Layout::default());
        s.select("seats", HiddenColumns { left: true, ..none() });
        s.add("Mine", none());
        let text = s.to_json();
        let back = WorkspaceSet::parse(&text).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.hidden("edit"), HiddenColumns { left: true, ..none() });
        assert!(WorkspaceSet::parse("{}").is_none());
        assert!(WorkspaceSet::parse(r#"{"version":2,"workspaces":[]}"#).is_none());
        // the same six again add nothing; "Mine" is there already unchanged
        let mut other = WorkspaceSet::new(Layout::default());
        assert_eq!(other.take(&text), 1);
        assert_eq!(other.list().last().map(|w| w.name.as_str()), Some("Mine"));
        let mut again = s.clone();
        again.set_layout(Layout::default().resize("", 0.4).unwrap());
        let changed = again.to_json();
        // a changed one under a taken id comes in under a new id, with its name written out
        assert_eq!(s.take(&changed), 1);
        assert_eq!(s.list().last().map(|w| (w.id.as_str(), w.name.as_str())), Some(("w2", "Mine")));
        assert_eq!(s.take("not json"), 0);
    }

    #[test]
    fn a_locked_workspace_only_shows_other_tabs_and_opens_strips() {
        let l = presets()[4].layout.clone();
        assert!(moves_nothing(&l, &l.set_collapsed("b", false).unwrap()));
        let open = l.set_collapsed("b", false).unwrap();
        assert!(!moves_nothing(&open, &l));
        let mut b = l.area("b").unwrap().clone();
        b.active = 1;
        assert!(moves_nothing(&l, &l.with_node("b", Node::Area(b)).unwrap()));
        assert!(!moves_nothing(&l, &l.resize("", 0.5).unwrap()));
        assert!(!moves_nothing(&l, &l.swap("aa", "b").unwrap()));
    }
}
