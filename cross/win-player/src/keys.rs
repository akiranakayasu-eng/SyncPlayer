//! The key list (AppModel.swift `keyGroups` :159), with Windows' keys: in its own window (Ctrl+/)
//! and, as text, on the Screens with H.
use crate::{theme, ui, App};
use egui::{RichText, Ui};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;

pub struct Group { pub title: &'static str, pub ja: &'static str, pub keys: &'static [(&'static str, &'static str, &'static str)] }

/// (keys, Japanese, English)
pub const GROUPS: &[Group] = &[
    Group { title: "Playback", ja: "再生", keys: &[
        ("space", "再生／停止（マスター）", "Play / stop (master)"),
        ("R  ↑", "頭へ", "Go to start"),
        ("↓", "終わりの 3 秒前へ", "3 s before the end"),
        ("←  →", "1 コマ戻る／進む", "1 frame back / forward"),
        ("Shift + ← →", "1 秒戻る／進む", "1 s back / forward"),
        ("A", "音を出す／消す", "Sound on / off"),
    ] },
    Group { title: "Windows and Display", ja: "窓と表示", keys: &[
        ("S", "操作の窓を出す／隠す", "Show / hide the control window"),
        ("Ctrl + 0", "左の欄を隠す／出す", "Hide / show the left column"),
        ("Ctrl + Alt + 0", "右の欄を隠す／出す", "Hide / show the right column"),
        ("Ctrl + Shift + Y", "詳しい状態を隠す／出す", "Hide / show the status panel"),
        ("Ctrl + Shift + M", "Seat Map（全部の Seat と機器）", "Seat Map (every seat and machine)"),
        ("Ctrl + 1〜6", "ワークスペースを切り替える（取り込み・編集・Slice・調整・配置・本番）", "Switch workspace (Import, Edit, Slice, Adjust, Seats, Show)"),
        ("Ctrl + PgUp / PgDn", "前・次のワークスペース", "Previous / next workspace"),
        ("Ctrl + Enter", "ポインタの下の欄を窓いっぱいに出す／戻す", "The area under the pointer fills the window / back"),
        ("I", "動作確認の文字", "Info text"),
        ("N", "PC 名とディスプレイの番号", "PC names and display numbers"),
        ("T", "レイヤー名とファイル名", "Layer and file names"),
        ("V", "選択ツール（既定）: 左ドラッグで素材を動かす・回す（プレビューだけ）", "Selection tool (default): a left drag moves or turns a layer (preview only)"),
        ("P", "手のひらツール: 左ドラッグでプレビューを動かす（プレビューだけ）", "Hand tool: a left drag moves the preview (preview only)"),
        ("'  ;", "プレビューの格子を出す／消す（'）、吸着の入／切（;）。ドラッグ中 Ctrl で逆（プレビューだけ）", "Preview grid on/off ('), snapping on/off (;). Hold Ctrl while dragging for the opposite (preview only)"),
        ("Shift + Z", "プレビューを選んだレイヤーに合わせる", "Fit the preview to the selected layer"),
        ("C", "プレビューに切り抜き枠（辺・角をドラッグで切り取る。Shift で縦横比、Alt で中心から）", "Crop frame on the preview (drag a side or corner; Shift keeps the shape, Alt from the middle)"),
        ("Ctrl + R", "プレビューの定規とガイド線（定規からドラッグでガイド、定規へ戻すと消える、ダブルクリックで数値）", "Preview rulers and guide lines (drag from a ruler for a guide, back onto it to remove, double-click to type)"),
        ("H  ?", "キー一覧（Screen に）", "Key list (on the screens)"),
        ("F", "全画面", "Full screen"),
        ("D", "次のディスプレイへ", "Next display"),
        ("G", "格子", "Grid"),
        ("M", "マスター⇔フォロワー", "Master ⇔ follower"),
        ("Q  Ctrl + Q", "終了", "Quit"),
    ] },
    Group { title: "Screens and Layers", ja: "Screen とレイヤー", keys: &[
        ("O", "次の Screen", "Next screen"),
        ("L", "次のレイヤー", "Next layer"),
        ("+  −", "大きさ", "Scale"),
        ("[  ]", "回転", "Rotate"),
        ("0", "戻す（編集中はその変形、ほかは位置・大きさ・回転）", "Reset (the warp being edited, else the transform)"),
    ] },
    Group { title: "Editing Warps", ja: "変形の編集", keys: &[
        ("E", "変形: 素材の中をドラッグで移動、角の外で回転、角の点で四隅、Shift か Alt + 角の点で縦横比を保って全体を拡大縮小（中心から）、Shift で縦横・15°", "Transform: drag inside to move, outside a corner to rotate, a corner point to pin, Shift or Alt + point to scale everything with the aspect kept (about the middle), Shift for axis / 15°"),
        ("W / B", "曲面メッシュ: 点をドラッグ。押した点にハンドルが出て、ハンドルで曲げる。0 で点とハンドルを戻す", "Mesh: drag points; the picked point shows handles to bend the curve; 0 resets points and handles"),
        ("Tab", "次の点", "Next point"),
        ("↑ ↓ ← →", "点を 1 px 動かす", "Move the point 1 px"),
        ("Shift + ↑ ↓ ← →", "点を 10 px 動かす", "Move the point 10 px"),
    ] },
    Group { title: "Show File", ja: "ショーのファイル", keys: &[
        ("Ctrl + O", "展示のファイルを開く", "Open a show"),
        ("Ctrl + S", "別名で保存", "Save As"),
        ("Ctrl + Shift + E", "素材をまとめる", "Collect Files"),
        ("Ctrl + Z", "戻す", "Undo"),
        ("Ctrl + Shift + Z  Ctrl + Y", "やり直す", "Redo"),
        ("Ctrl + ,", "設定（この PC の見た目・言語・確かめの窓）", "Settings (this PC: look, language, questions)"),
        ("Ctrl + /", "このキー一覧", "This key list"),
    ] },
    Group { title: "Footage and Layers Lists", ja: "Footage と Layers の一覧", keys: &[
        ("Ctrl + A", "一覧の行を全部選ぶ（Slice の形を最後に押したときはその点を全部）", "Select every row of the list (the Slice outline's points when it was pressed last)"),
        ("Esc", "選択を外す", "Select none"),
        ("Shift / Ctrl + クリック", "範囲 / 1 行ずつ足す・外す", "Range / add or remove one row"),
        ("↑ ↓  Shift + ↑ ↓", "上・下の行へ / 範囲を広げる・狭める", "Row above or below / grow or shrink the range"),
        ("Home  End", "先頭・末尾の行へ（Shift で範囲）", "First / last row (Shift: range)"),
        ("F2  Enter", "選んだレイヤーの名前を変える", "Rename the chosen layer"),
        ("Ctrl + D", "選んだレイヤーを複製", "Duplicate the picked layers"),
        ("Ctrl + ]  Ctrl + [", "選んだレイヤーを 1 つ手前へ／奥へ（Shift で最前面／最背面）", "Bring the picked layers forward / backward (Shift: front / back)"),
        ("← → ↑ ↓", "プレビューを押したあと: 選んだレイヤーを 1 画素動かす（Shift で 10 画素）", "After a click in the preview: nudge the picked layers 1 pixel (Shift: 10)"),
        ("Alt + ドラッグ", "プレビューでレイヤーを複製して、複製を動かす", "In the preview: copy the layer and move the copy"),
        ("Alt + 目玉", "そのレイヤーだけを見せる（もう一度で元に戻す）", "Show only that layer (again: back as before)"),
        ("Ctrl + L  Ctrl + Alt + L", "選んだレイヤーをロック／全部外す（プレビューで選べず・動かせず・消えない）", "Lock the picked layers / unlock all (not picked, moved or deleted in the preview)"),
        ("Ctrl + C → Ctrl + V", "Layers: 選んだレイヤーを複製。Footage で Ctrl + C → Layers で Ctrl + V: その映像を新しいレイヤーに", "Layers: duplicate the picked layers. Ctrl + C in Footage → Ctrl + V in Layers: those clips as new layers"),
        ("Ctrl + V（Footage）", "エクスプローラーでコピーした映像ファイルを読み込む（窓へドラッグしても同じ）", "Add movie files copied in Explorer (or drag them onto the window)"),
        ("Delete", "左の一覧で最後に押した行を消す・外す（確認つき、Ctrl + Z で戻る）", "Delete the row last pressed in the left lists (asked; Ctrl + Z undoes)"),
    ] },
    Group { title: "While Typing", ja: "文字を打っているとき", keys: &[
        ("Esc", "入力をやめる", "Leave the field"),
        ("Enter", "決める", "Set"),
    ] },
];

/// One line a group, for the Screens.
pub fn help_text(japanese: bool) -> String {
    GROUPS.iter().map(|g| format!("[{}] {}", if japanese { g.ja } else { g.title }, g.keys.iter().map(|k| format!("{} {}", k.0, if japanese { k.1 } else { k.2 })).collect::<Vec<_>>().join("   ")))
        .collect::<Vec<_>>().join("\n")
}

pub fn draw(root: &mut Ui, japanese: bool) {
    let t = theme::theme(root.visuals().dark_mode);
    root.painter().rect_filled(root.max_rect(), 0.0, t.panel);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(t.panel).inner_margin(egui::Margin::same(14))).show(root, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for g in GROUPS {
                ui.add_space(6.0);
                // the group's name in the window's language (Akira 2026-12-07: titles stayed English in Japanese)
                ui.label(RichText::new(if japanese { g.ja } else { g.title }).strong());
                // the words wrap within the window, never cut at its right edge
                let words = (ui.available_width() - 150.0).max(160.0);
                egui::Grid::new(g.title).num_columns(2).spacing([16.0, 4.0]).striped(true).min_col_width(130.0).show(ui, |ui| {
                    for k in g.keys {
                        ui.label(RichText::new(k.0).monospace());
                        ui.allocate_ui(egui::vec2(words, 0.0), |ui| { ui.add(egui::Label::new(if japanese { k.1 } else { k.2 }).wrap()); });
                        ui.end_row();
                    }
                });
            }
        });
    });
}

impl App {
    pub fn show_keys(&mut self, el: &ActiveEventLoop) {
        self.want_keys = false;
        let Some(g) = &self.gpu else { return };
        if self.keys_window.is_none() {
            let title = format!("SyncPlayer — {}", self.tr("キー一覧", "Keyboard Shortcuts"));
            match ui::Control::new_window(el, g, &title, (520.0, 640.0), (420.0, 320.0)) {
                Ok(c) => self.keys_window = Some(c),
                Err(e) => return self.notify(e),
            }
        }
        let over = self.any_full();
        if let Some(c) = &mut self.keys_window { c.set_visible(true, over); }
    }

    pub fn keys_event(&mut self, el: &ActiveEventLoop, ev: WindowEvent) {
        let (Some(c), Some(g)) = (&mut self.keys_window, &self.gpu) else { return };
        c.on_event(g, &ev);
        match ev {
            WindowEvent::CloseRequested => c.set_visible(false, false),
            WindowEvent::RedrawRequested => {
                let japanese = self.prefs.japanese;
                c.set_pace(false, true);
                c.paint_ui(g, self.prefs.theme, |ui| draw(ui, japanese));
            }
            WindowEvent::ModifiersChanged(m) => self.take_modifiers(m.state()),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => self.key(el, &event.logical_key, event.repeat),
            _ => {}
        }
    }
}
