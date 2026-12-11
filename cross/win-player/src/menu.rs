//! The control window's menu bar as Windows' own menu (Akira 2026-12-06: "メニューがよくある Windows のアプリの
//! メニューとは異なる" → chose "Windows 本来のメニューにする"). The items are the Mac's menus (AppModel.swift
//! buildMenu); this file says what is in them, winmenu.rs puts them on the window, and panels.rs carries out a
//! chosen item on the next frame (where the confirmations, the Sync window and the settings are).
use crate::panels::{l, Action, Prefs, View};
use std::cell::RefCell;

/// What a menu item does.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Act(Action),
    /// asked with the usual confirmation (settings.rs)
    NewShow,
    ClearShow,
    SyncWindow,
    ToggleLeft,
    ToggleRight,
    ToggleStatus,
    /// a Screen picked in the Screens menu (the layer choice is dropped, as a click in the list does)
    SelectScreen(String),
    /// every Screen to this display, then the words to show
    Gather(u64, String),
    /// View ▸ Workspace, the top bar's workspace icons and their keys (Mac WorkspaceViews.swift)
    Workspace(WsCmd),
    /// already so (a checked item chosen again)
    Nothing,
}

/// What is done to the workspaces (panels.rs `workspace_cmd`). The ones with … ask first.
#[derive(Clone, Debug, PartialEq)]
pub enum WsCmd {
    Select(String),
    /// Ctrl+1 … Ctrl+6
    Index(usize),
    /// Ctrl+PageUp / Ctrl+PageDown
    Step(i64),
    Add,
    Rename,
    Duplicate,
    Delete,
    Reset,
    ResetAll,
    Lock,
    Export,
    Import,
}

#[derive(Clone, Debug)]
pub enum Item {
    /// `text` may carry an access key (&O); `key` is the shortcut shown at the right.
    Cmd { text: String, key: &'static str, enabled: bool, checked: bool, cmd: Cmd },
    /// greyed words (a heading or a path)
    Label(String),
    Sep,
    Sub { text: String, enabled: bool, items: Vec<Item> },
}

#[derive(Clone, Debug)]
pub struct Top { pub text: String, pub items: Vec<Item> }

fn cmd(text: impl Into<String>, key: &'static str, enabled: bool, c: Cmd) -> Item {
    Item::Cmd { text: text.into(), key, enabled, checked: false, cmd: c }
}
fn check(text: impl Into<String>, checked: bool, c: Cmd) -> Item {
    Item::Cmd { text: text.into(), key: "", enabled: true, checked, cmd: c }
}

/// The menus for this view (Japanese items say their access key in brackets, as Windows apps in Japanese do).
pub fn model(v: &View, p: &Prefs) -> Vec<Top> {
    let free = !v.busy;
    let mut recent = vec![Item::Label(l(p, "最近のショー", "Recent Shows").into())];
    if v.recent.shows.is_empty() { recent.push(Item::Label(l(p, "（まだありません）", "(none yet)").into())); }
    for r in &v.recent.shows { recent.push(check(&r.title, r.current, Cmd::Act(Action::OpenRecent(r.path.clone())))); }
    if !v.recent.backups.is_empty() {
        recent.push(Item::Sep);
        recent.push(Item::Label(l(p, "以前の保存（自動バックアップ、コピーとして開く）", "Earlier saves (automatic backups, opened as a copy)").into()));
        for r in &v.recent.backups { recent.push(cmd(&r.title, "", true, Cmd::Act(Action::OpenBackup(r.path.clone())))); }
    }
    let file = vec![
        cmd(l(p, "新規ショー(&N)…", "&New Show…"), "", free, Cmd::NewShow),
        cmd(l(p, "開く(&O)…", "&Open…"), "Ctrl+O", free, Cmd::Act(Action::OpenShow)),
        Item::Sub { text: l(p, "最近のショーを開く(&R)", "Open &Recent Show").into(), enabled: free, items: recent },
        cmd(l(p, "いまのショーをクリア(&C)…", "&Clear This Show…"), "", free, Cmd::ClearShow),
        Item::Sep,
        cmd(l(p, "名前を付けて保存(&A)…", "Save &As…"), "Ctrl+S", free, Cmd::Act(Action::SaveAs)),
        Item::Sub { text: l(p, "保存場所(&L)", "Storage &Location").into(), enabled: true, items: vec![
            Item::Label(crate::storage::base().display().to_string()),
            Item::Sep,
            cmd(l(p, "フォルダを選ぶ(&F)…", "Choose &Folder…"), "", free, Cmd::Act(Action::ChooseDataFolder)),
            cmd(l(p, "エクスプローラーで開く(&E)", "Show in &Explorer"), "", true, Cmd::Act(Action::RevealDataFolder)),
            cmd(l(p, "標準の場所に戻す(&S)", "Use the &Standard Location"), "", free && crate::storage::custom(), Cmd::Act(Action::StandardDataFolder)),
        ] },
        Item::Sep,
        cmd(l(p, "素材をまとめる(&M)…", "Collect &Files…"), "Ctrl+Shift+E", free, Cmd::Act(Action::Collect)),
        Item::Sep,
        cmd(l(p, "設定(&T)…", "Se&ttings…"), "Ctrl+,", true, Cmd::Act(Action::Settings)),
        Item::Sep,
        cmd(l(p, "終了(&X)", "E&xit"), "Ctrl+Q", true, Cmd::Act(Action::Quit)),
    ];
    let edit = vec![
        cmd(l(p, "元に戻す(&U)", "&Undo"), "Ctrl+Z", true, Cmd::Act(Action::Undo(false))),
        cmd(l(p, "やり直し(&R)", "&Redo"), "Ctrl+Y", true, Cmd::Act(Action::Undo(true))),
        Item::Sep,
        cmd(l(p, "コピー(&C)", "&Copy"), "Ctrl+C", true, Cmd::Act(Action::CopyLayers(false))),
        cmd(l(p, "貼り付け(&P)", "&Paste"), "Ctrl+V", true, Cmd::Act(Action::CopyLayers(true))),
        cmd(l(p, "複製(&D)", "&Duplicate"), "Ctrl+D", true, Cmd::Act(Action::ListKey(crate::panels::ListCmd::Duplicate))),
        cmd(l(p, "ロック(&K)", "Loc&k"), "Ctrl+L", true, Cmd::Act(Action::ListKey(crate::panels::ListCmd::Lock { all: false }))),
        cmd(l(p, "すべてのロックを外す", "Unlock All"), "Ctrl+Alt+L", true, Cmd::Act(Action::ListKey(crate::panels::ListCmd::Lock { all: true }))),
        Item::Sep,
        cmd(l(p, "最前面へ", "Bring to Front"), "Ctrl+Shift+]", true, Cmd::Act(Action::ListKey(crate::panels::ListCmd::Order { front: true, edge: true }))),
        cmd(l(p, "前面へ", "Bring Forward"), "Ctrl+]", true, Cmd::Act(Action::ListKey(crate::panels::ListCmd::Order { front: true, edge: false }))),
        cmd(l(p, "背面へ", "Send Backward"), "Ctrl+[", true, Cmd::Act(Action::ListKey(crate::panels::ListCmd::Order { front: false, edge: false }))),
        cmd(l(p, "最背面へ", "Send to Back"), "Ctrl+Shift+[", true, Cmd::Act(Action::ListKey(crate::panels::ListCmd::Order { front: false, edge: true }))),
        Item::Sep,
        cmd(l(p, "すべて選択(&A)", "Select &All"), "Ctrl+A", true, Cmd::Act(Action::SelectAll)),
        cmd(l(p, "選択を解除(&N)", "Select &None"), "Esc", true, Cmd::Act(Action::ListKey(crate::panels::ListCmd::Clear))),
    ];
    let view = vec![
        check(l(p, "左の欄(&L)", "&Left Column"), !p.hide_left, Cmd::ToggleLeft),
        check(l(p, "右の欄(&R)", "&Right Column"), !p.hide_right, Cmd::ToggleRight),
        check(l(p, "詳しい状態(&S)", "&Status Panel"), !p.hide_status, Cmd::ToggleStatus),
        Item::Sep,
        Item::Sub { text: l(p, "ワークスペース(&W)", "&Workspace").into(), enabled: true, items: workspace_items(p) },
        Item::Sep,
        cmd("Seat &Map", "Ctrl+Shift+M", true, Cmd::Act(Action::SeatMap)),
    ];
    // Screens: pick one, send the picked one to a display, gather all on one display
    let own = v.view_seat.is_none();
    let chosen = v.shown().map(|o| (o.id.clone(), o.display));
    let mut screens = vec![Item::Label(if v.seats.len() > 1 { format!("Seat {}", v.seats.get(v.seat_index).cloned().unwrap_or_default()) } else { l(p, "Screen を選ぶ", "Select Screen").into() })];
    for o in &v.outputs { screens.push(check(&o.name, chosen.as_ref().map(|c| &c.0) == Some(&o.id), Cmd::SelectScreen(o.id.clone()))); }
    screens.push(Item::Sep);
    let count = v.outputs.iter().map(|o| o.display + 1).max().unwrap_or(0).max(v.displays.len());
    let name = |i: usize| v.displays.get(i).cloned().unwrap_or_else(|| format!("Display {}{}", i + 1, l(p, "（つながっていない）", " (not connected)")));
    let send = (0..count).map(|i| match &chosen {
        Some((id, d)) => check(name(i), *d == i, if *d == i { Cmd::Nothing } else { Cmd::Act(Action::Edit(crate::edit::Change::ScreenDisplay { screen: id.clone(), display: i as u64 })) }),
        None => Item::Label(name(i)),
    }).collect();
    screens.push(Item::Sub { text: l(p, "選んだ Screen をディスプレイへ移動(&D)", "Send Selected Screen to &Display").into(), enabled: own && chosen.is_some(), items: send });
    let gather = (0..count).map(|i| {
        let n = name(i);
        let words = if p.japanese { format!("すべての Screen を「{n}」に集めました") } else { format!("Gathered all screens on \u{201c}{n}\u{201d}") };
        cmd(n, "", true, Cmd::Gather(i as u64, words))
    }).collect();
    screens.push(Item::Sub { text: l(p, "すべての Screen をディスプレイに集める(&G)", "&Gather All Screens on Display").into(), enabled: own, items: gather });
    let all = !v.outputs.is_empty() && v.outputs.iter().all(|o| o.full);
    screens.push(Item::Sep);
    screens.push(cmd(if all { l(p, "すべての Screen の全画面を戻す(&W)", "&Leave Full Screen on All Screens") } else { l(p, "すべての Screen を全画面にする(&U)", "All Screens F&ull Screen") }, "", own, Cmd::Act(Action::SetAllFull(!all))));
    if !own { screens.push(Item::Label(l(p, "別の Seat を見ているときは、その Seat の PC で行う", "While viewing another seat, do this on that seat's PC").into())); }
    vec![
        Top { text: l(p, "ファイル(&F)", "&File").into(), items: file },
        Top { text: l(p, "編集(&E)", "&Edit").into(), items: edit },
        Top { text: l(p, "表示(&V)", "&View").into(), items: view },
        Top { text: "&Screens".into(), items: screens },
        Top { text: "S&ync".into(), items: vec![cmd(l(p, "Sync 設定(&S)…", "&Sync Settings…"), "", true, Cmd::SyncWindow)] },
        Top { text: l(p, "ヘルプ(&H)", "&Help").into(), items: vec![cmd(l(p, "キー一覧(&K)", "&Keyboard Shortcuts"), "Ctrl+/", true, Cmd::Act(Action::KeyList))] },
    ]
}

/// View ▸ Workspace (Mac WorkspaceMenu): the list with Ctrl+1–6, previous / next, then what is done to the shown one.
fn workspace_items(p: &Prefs) -> Vec<Item> {
    use syncplayer_proto::workspaces::title;
    const KEYS: [&str; 6] = ["Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4", "Ctrl+5", "Ctrl+6"];
    let set = crate::panels::workspace_set(p);
    let (list, current, locked) = match &set {
        Some(s) => (s.list().to_vec(), s.current().to_string(), s.shown().locked),
        None => (syncplayer_proto::workspaces::presets(), "edit".to_string(), false),
    };
    let mut items: Vec<Item> = list.iter().enumerate().map(|(i, w)| Item::Cmd {
        text: title(w, p.japanese), key: KEYS.get(i).copied().unwrap_or(""), enabled: true, checked: w.id == current,
        cmd: if w.id == current { Cmd::Nothing } else { Cmd::Workspace(WsCmd::Select(w.id.clone())) },
    }).collect();
    let ws = |c: WsCmd| Cmd::Workspace(c);
    items.extend([
        Item::Sep,
        cmd(l(p, "前のワークスペース(&P)", "&Previous Workspace"), "Ctrl+PgUp", true, ws(WsCmd::Step(-1))),
        cmd(l(p, "次のワークスペース(&N)", "&Next Workspace"), "Ctrl+PgDn", true, ws(WsCmd::Step(1))),
        Item::Sep,
        cmd(l(p, "いまの配置を新しいワークスペースとして保存(&S)…", "&Save Current Layout as New Workspace…"), "", list.len() < syncplayer_proto::workspaces::MOST, ws(WsCmd::Add)),
        cmd(l(p, "名前を変える(&R)…", "&Rename…"), "", true, ws(WsCmd::Rename)),
        cmd(l(p, "複製(&D)", "&Duplicate"), "", list.len() < syncplayer_proto::workspaces::MOST, ws(WsCmd::Duplicate)),
        cmd(l(p, "削除(&E)…", "D&elete…"), "", list.len() > 1, ws(WsCmd::Delete)),
        Item::Sep,
        cmd(l(p, "この配置を既定に戻す(&T)", "Rese&t This Layout"), "", true, ws(WsCmd::Reset)),
        cmd(l(p, "すべて初期に戻す(&A)…", "Reset &All…"), "", true, ws(WsCmd::ResetAll)),
        check(l(p, "配置をロック(&L)", "&Lock Layout"), locked, ws(WsCmd::Lock)),
        Item::Sep,
        cmd(l(p, "書き出す(&X)…", "E&xport…"), "", true, ws(WsCmd::Export)),
        cmd(l(p, "読み込む(&I)…", "&Import…"), "", true, ws(WsCmd::Import)),
    ]);
    items
}

// Kept per thread: the window's menu messages come on the thread that draws it (and tests run side by side).
thread_local! {
    /// The menus as the window shows them next (published every frame the control window draws).
    static SHOWN: RefCell<Vec<Top>> = const { RefCell::new(Vec::new()) };
    /// Items chosen and not yet carried out.
    static CHOSEN: RefCell<Vec<Cmd>> = const { RefCell::new(Vec::new()) };
}

pub fn publish(m: Vec<Top>) { SHOWN.with(|s| *s.borrow_mut() = m); }
pub fn shown() -> Vec<Top> { SHOWN.with(|s| s.borrow().clone()) }
pub fn choose(c: Cmd) { CHOSEN.with(|s| s.borrow_mut().push(c)); }
pub fn pending() -> bool { CHOSEN.with(|s| !s.borrow().is_empty()) }
pub fn take() -> Vec<Cmd> { CHOSEN.with(|s| std::mem::take(&mut *s.borrow_mut())) }

/// The item whose words (without the access-key mark) are `words`, anywhere in the menus.
pub fn find<'a>(menus: &'a [Top], words: &str) -> Option<&'a Item> {
    fn walk<'a>(items: &'a [Item], words: &str) -> Option<&'a Item> {
        items.iter().find_map(|i| match i {
            Item::Cmd { text, .. } if plain(text) == words => Some(i),
            Item::Sub { text, items, .. } => if plain(text) == words { Some(i) } else { walk(items, words) },
            _ => None,
        })
    }
    menus.iter().find_map(|t| walk(&t.items, words))
}

/// The words without the access-key mark ("開く(&O)…" → "開く(O)…", "&Open…" → "Open…").
pub fn plain(text: &str) -> String { text.replace('&', "") }
