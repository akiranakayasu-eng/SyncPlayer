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
    fn an_empty_folder_comes_first() {
        let steps = plan(&[0, 1], |_| None, &[f("e", true)]);
        assert_eq!(steps, vec![Step::Folder(0, 0), Step::Item(0, false), Step::Item(1, false)]);
    }
}
