//! Folders in the Layers and Footage lists (Akira 2026-12-04): what the lists show, read from the
//! show's JSON. The changes themselves are `edit::Change::Folder*`. One level only, and the Layers
//! and Footage folders are separate (not linked), as on the Mac (Show.swift `Folder`).
use crate::panels::{ClipView, OutputView};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct FolderView { pub id: String, pub name: String, pub open: bool }

fn text<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(|x| x.as_str()).unwrap_or("") }

fn read_folders(v: &Value, key: &str) -> Vec<FolderView> {
    v.get(key).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|f| {
        let id = f.get("id")?.as_str()?.to_string();
        Some(FolderView { id, name: text(f, "name").to_string(), open: f.get("open").and_then(|x| x.as_bool()).unwrap_or(true) })
    }).collect()).unwrap_or_default()
}

/// The folders of every Screen and each layer's folder, put into the views.
pub fn decorate_outputs(doc: &Value, outputs: &mut [OutputView]) {
    for o in outputs.iter_mut() {
        let json = doc.get("seats").and_then(|s| s.as_array()).into_iter().flatten()
            .flat_map(|s| s.get("outputs").and_then(|a| a.as_array()).into_iter().flatten())
            .find(|j| text(j, "id") == o.id);
        let Some(json) = json else { continue };
        o.folders = read_folders(json, "layerFolders");
        let layers = json.get("layers").and_then(|a| a.as_array());
        for l in o.layers.iter_mut() {
            let f = layers.and_then(|a| a.iter().find(|j| text(j, "id") == l.id)).map(|j| text(j, "folder")).unwrap_or("");
            l.folder = o.folders.iter().find(|x| x.id == f).map(|x| x.id.clone());
        }
    }
}

/// The Footage folders, and each clip's folder put into the views.
pub fn decorate_clips(doc: &Value, clips: &mut [ClipView]) -> Vec<FolderView> {
    let folders = read_folders(doc, "footageFolders");
    let json = doc.get("clips").and_then(|a| a.as_array());
    for c in clips.iter_mut() {
        let f = json.and_then(|a| a.iter().find(|j| text(j, "id") == c.id)).map(|j| text(j, "folder")).unwrap_or("");
        c.folder = folders.iter().find(|x| x.id == f).map(|x| x.id.clone());
    }
    folders
}

/// One step of a list: a folder row (its index and how many items it holds) or an item (its index and
/// whether it sits inside a folder).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step { Folder(usize, usize), Item(usize, bool) }

/// The rows to show. `order` = item indices in the order the list shows them (front first, or sorted);
/// `folder_of(i)` = the folder id of item i. Folders without items come first; a folder sits where its
/// first item is, its items follow when it is open.
pub fn plan(order: &[usize], folder_of: impl Fn(usize) -> Option<String>, folders: &[FolderView]) -> Vec<Step> {
    let mut steps = vec![];
    for (fi, f) in folders.iter().enumerate() {
        if !order.iter().any(|&i| folder_of(i).as_deref() == Some(f.id.as_str())) { steps.push(Step::Folder(fi, 0)); }
    }
    let mut seen: Vec<usize> = vec![];
    for &i in order {
        let fi = folder_of(i).and_then(|id| folders.iter().position(|f| f.id == id));
        let Some(fi) = fi else { steps.push(Step::Item(i, false)); continue };
        if seen.contains(&fi) { continue; }
        seen.push(fi);
        let members: Vec<usize> = order.iter().copied().filter(|&m| folder_of(m).as_deref() == Some(folders[fi].id.as_str())).collect();
        steps.push(Step::Folder(fi, members.len()));
        if folders[fi].open { steps.extend(members.into_iter().map(|m| Step::Item(m, true))); }
    }
    steps
}

/// The # of the Layers list: (each layer's, each folder's). `folder_of` = the layers front first.
/// 1, 2, … from the front; a folder counts like a layer and numbers its own 1.1, 1.2, …; empty folders,
/// shown first, are counted first. Open or closed does not matter (AppModel.swift layerNumbering).
// Not shown now (Mac #140 hid the # column); kept so the numbering can come back as it was.
#[allow(dead_code)]
pub fn numbers(folder_of: &[Option<String>], folders: &[FolderView]) -> (Vec<String>, Vec<String>) {
    let mut of_folder = vec![String::new(); folders.len()];
    let mut inside = vec![0usize; folders.len()];
    let mut number = vec![0usize; folders.len()];
    let mut n = 0;
    for (fi, f) in folders.iter().enumerate() {
        if !folder_of.iter().any(|x| x.as_deref() == Some(f.id.as_str())) { n += 1; of_folder[fi] = n.to_string(); }
    }
    let of_layer = folder_of.iter().map(|id| {
        let Some(fi) = id.as_deref().and_then(|id| folders.iter().position(|f| f.id == id)) else { n += 1; return n.to_string() };
        if number[fi] == 0 { n += 1; number[fi] = n; of_folder[fi] = n.to_string(); }
        inside[fi] += 1;
        format!("{}.{}", number[fi], inside[fi])
    }).collect();
    (of_layer, of_folder)
}

/// A layer dragged in the Layers list and let go on a layer's row, above it or (`below`) under it:
/// it goes there and takes that row's folder, or none (AppModel.swift moveLayer(toRowOf:)).
/// `shown` = (layer id, folder id or ""), front first. None = nothing changes.
pub fn drop_layer(shown: &[(String, String)], id: &str, target: &str, below: bool) -> Option<Vec<(String, String)>> {
    if id == target { return None; }
    let folder = shown.iter().find(|x| x.0 == target)?.1.clone();
    let mut out = shown.to_vec();
    let moved = out.remove(out.iter().position(|x| x.0 == id)?);
    let at = out.iter().position(|x| x.0 == target)? + below as usize;
    out.insert(at, (moved.0, folder));
    (out != shown).then_some(out)
}

/// Layers dragged out of the folders: `above` = just above that folder (a drop on the top of its
/// row), None = to the very back (the strip under the list). They keep their order and are in no
/// folder (AppModel.swift moveLayersAboveFolder, moveLayersToBack).
pub fn drop_out(shown: &[(String, String)], ids: &[String], above: Option<&str>) -> Option<Vec<(String, String)>> {
    let moving: Vec<(String, String)> = shown.iter().filter(|x| ids.contains(&x.0)).map(|x| (x.0.clone(), String::new())).collect();
    if moving.is_empty() { return None; }
    let mut out: Vec<(String, String)> = shown.iter().filter(|x| !ids.contains(&x.0)).cloned().collect();
    let at = match above {
        Some(folder) => {
            let first = shown.iter().position(|x| x.1 == folder)?;
            first - shown[..first].iter().filter(|x| ids.contains(&x.0)).count()
        }
        None => out.len(),
    };
    let at = at.min(out.len());
    out.splice(at..at, moving);
    (out != shown).then_some(out)
}

/// A folder dragged to the strip under the list: it and its layers go to the back.
pub fn folder_to_back(shown: &[(String, String)], folder: &str) -> Option<Vec<(String, String)>> {
    let (block, mut out): (Vec<(String, String)>, Vec<(String, String)>) = shown.iter().cloned().partition(|x| x.1 == folder);
    out.extend(block);
    (out != shown).then_some(out)
}

/// A folder dragged with all its layers onto a layer's row. A row inside another folder means above
/// or below that whole folder, never into it; its own rows mean nothing (AppModel.swift moveFolder).
pub fn drop_folder(shown: &[(String, String)], folder: &str, target: &str, below: bool) -> Option<Vec<(String, String)>> {
    let of_target = shown.iter().find(|x| x.0 == target)?.1.clone();
    if of_target == folder { return None; }
    let block: Vec<(String, String)> = shown.iter().filter(|x| x.1 == folder).cloned().collect();
    if block.is_empty() { return None; }
    let mut rest: Vec<(String, String)> = shown.iter().filter(|x| x.1 != folder).cloned().collect();
    let at = if of_target.is_empty() { rest.iter().position(|x| x.0 == target)? + below as usize }
        else if below { rest.iter().rposition(|x| x.1 == of_target)? + 1 }
        else { rest.iter().position(|x| x.1 == of_target)? };
    rest.splice(at..at, block);
    (rest != shown).then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(id: &str, open: bool) -> FolderView { FolderView { id: id.into(), name: id.into(), open } }

    #[test]
    fn a_folder_sits_at_its_first_item_and_closed_ones_hide_their_items() {
        let of = |i: usize| match i { 1 | 3 => Some("a".to_string()), _ => None };
        let open = plan(&[0, 1, 2, 3], of, &[f("a", true)]);
        assert_eq!(open, vec![Step::Item(0, false), Step::Folder(0, 2), Step::Item(1, true), Step::Item(3, true), Step::Item(2, false)]);
        let shut = plan(&[0, 1, 2, 3], of, &[f("a", false)]);
        assert_eq!(shut, vec![Step::Item(0, false), Step::Folder(0, 2), Step::Item(2, false)]);
    }

    fn rows(s: &str) -> Vec<(String, String)> {
        s.split(' ').map(|w| { let (id, f) = w.split_once(':').unwrap_or((w, "")); (id.to_string(), f.to_string()) }).collect()
    }

    #[test]
    fn layers_are_dragged_out_of_a_folder() {
        let shown = rows("a b:f c:f d");
        let ids = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        // just above the folder, outside it: its first layer stays where it is and only leaves it
        assert_eq!(drop_out(&shown, &ids("c"), Some("f")), Some(rows("a c b:f d")));
        assert_eq!(drop_out(&shown, &ids("b"), Some("f")), Some(rows("a b c:f d")));
        assert_eq!(drop_out(&shown, &ids("a d"), Some("f")), Some(rows("a d b:f c:f")), "picked ones keep their order");
        // to the very back
        assert_eq!(drop_out(&shown, &ids("b"), None), Some(rows("a c:f d b")));
        assert_eq!(drop_out(&shown, &ids("d"), None), None);
        assert_eq!(drop_out(&shown, &ids("c"), Some("gone")), None);
        assert_eq!(folder_to_back(&shown, "f"), Some(rows("a d b:f c:f")));
        assert_eq!(folder_to_back(&rows("a b:f"), "f"), None);
    }

    #[test]
    fn a_dropped_layer_takes_the_folder_of_the_row() {
        let shown = rows("a b:f c:f d");
        assert_eq!(drop_layer(&shown, "d", "b", true), Some(rows("a b:f d:f c:f")), "into the folder");
        assert_eq!(drop_layer(&shown, "c", "a", false), Some(rows("c a b:f d")), "out of it");
        assert_eq!(drop_layer(&shown, "a", "d", true), Some(rows("b:f c:f d a")));
        assert_eq!(drop_layer(&shown, "a", "a", true), None);
        assert_eq!(drop_layer(&shown, "b", "c", false), None, "where it already is");
    }

    #[test]
    fn a_dropped_folder_moves_with_its_layers_and_never_into_another() {
        let shown = rows("a b:f c:f d e:g h:g");
        assert_eq!(drop_folder(&shown, "f", "a", false), Some(rows("b:f c:f a d e:g h:g")));
        assert_eq!(drop_folder(&shown, "f", "d", true), Some(rows("a d b:f c:f e:g h:g")));
        assert_eq!(drop_folder(&shown, "f", "e", true), Some(rows("a d e:g h:g b:f c:f")), "below the whole folder");
        assert_eq!(drop_folder(&shown, "g", "c", false), Some(rows("a e:g h:g b:f c:f d")), "above the whole folder");
        assert_eq!(drop_folder(&shown, "f", "c", true), None, "its own rows");
        assert_eq!(drop_folder(&shown, "empty", "a", false), None);
    }

    #[test]
    fn numbers_follow_the_folders() {
        let of = |s: &[&str]| s.iter().map(|x| (!x.is_empty()).then(|| x.to_string())).collect::<Vec<_>>();
        // closed or open makes no difference
        for open in [true, false] {
            let (layers, folders) = numbers(&of(&["", "a", "a", "", "b"]), &[f("b", open), f("e", open), f("a", open)]);
            assert_eq!(layers, ["2", "3.1", "3.2", "4", "5.1"]);
            assert_eq!(folders, ["5", "1", "3"], "the empty one first");
        }
        assert_eq!(numbers(&of(&["", ""]), &[]).0, ["1", "2"]);
    }

    #[test]
    fn an_empty_folder_comes_first() {
        let steps = plan(&[0, 1], |_| None, &[f("e", true)]);
        assert_eq!(steps, vec![Step::Folder(0, 0), Step::Item(0, false), Step::Item(1, false)]);
    }
}
