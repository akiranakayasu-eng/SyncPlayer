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

    #[test]
    fn an_empty_folder_comes_first() {
        let steps = plan(&[0, 1], |_| None, &[f("e", true)]);
        assert_eq!(steps, vec![Step::Folder(0, 0), Step::Item(0, false), Step::Item(1, false)]);
    }
}
