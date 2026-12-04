//! Click a warning to see what happened and how to fix it, one click at a time (Akira 2026-12-04;
//! the Mac's WarningHelp.swift). The kind is found from the warning's own words (Japanese or
//! English), so a warning that came from another machine is explained too.

use egui::{RichText, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind { Mask, ClipMissing, ClipCantOpen, Loading, Frames, Error, Network, Version, AnotherMaster, SeatClash, Generic }

pub struct Help { pub title: &'static str, pub what: &'static str, pub steps: &'static [&'static str] }

pub fn kind_of(text: &str) -> Kind {
    let t = text.to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| t.contains(&w.to_lowercase()));
    if has(&["missing mask"]) { return Kind::Mask; }
    if has(&["missing movie", "missing clip"]) { return Kind::ClipMissing; }
    if t.starts_with("version ") { return Kind::Version; }
    if has(&["マスクが読め", "can't read mask"]) { Kind::Mask }
    else if has(&["素材がない", "clip missing"]) { Kind::ClipMissing }
    else if has(&["映像が開けない", "開けない", "can't open"]) { Kind::ClipCantOpen }
    else if has(&["読み込み中", "loading"]) { Kind::Loading }
    else if has(&["コマが届かない", "frames not arriving"]) { Kind::Frames }
    else if has(&["ずれが大きい", "large error"]) { Kind::Error }
    else if has(&["ネットワークに届", "can't reach the network", "can't reach"]) { Kind::Network }
    else if has(&["版がちがう", "版が分からない", "古い版", "old version", "another version", "version differs", "version unknown", "版 "]) { Kind::Version }
    else if has(&["ほかの mac がマスター", "another mac is master"]) { Kind::AnotherMaster }
    else if has(&["同じ seat", "two in one seat", "same seat"]) { Kind::SeatClash }
    else { Kind::Generic }
}

pub fn help(kind: Kind, japanese: bool) -> Help {
    let (ja, en) = match kind {
        Kind::Mask => (
            Help { title: "マスクが読めない", what: "レイヤーに付けたマスクの画像が、この PC で見つからないか、開けません。そのレイヤーはマスクなしで出ます。",
                steps: &["左の Layers でそのレイヤーを選ぶ", "右の Properties で Mask を開き、画像を選び直す", "画像が別の PC にしかないときは、この PC にコピーしてから、前の手順をやり直す", "マスクが要らないときは、Mask の「外す」を押す"] },
            Help { title: "A mask can't be read", what: "The mask image set on a layer is missing on this PC or can't be opened. That layer plays without the mask.",
                steps: &["Select that layer in Layers on the left", "In Properties on the right, open Mask and choose the image again", "If the image is only on another PC, copy it here first, then redo the previous step", "If you don't need the mask, press Remove in Mask"] }),
        Kind::ClipMissing => (
            Help { title: "素材のファイルがない", what: "ショーが使う映像・画像のファイルが、この PC の決まった場所にありません。",
                steps: &["左の Footage タブを開く（⚠ の付いた行が対象）", "その行を右クリックして「差し替え」を選ぶ", "元のファイルを選ぶ"] },
            Help { title: "A footage file is missing", what: "A video or image the show uses is not where this PC expects it.",
                steps: &["Open the Footage tab on the left (rows marked ⚠)", "Right-click the row and choose Replace", "Pick the original file"] }),
        Kind::ClipCantOpen => (
            Help { title: "映像が開けない", what: "ファイルはありますが、この PC で開けません（壊れている、形式が合わない、など）。",
                steps: &["左の Footage タブで ⚠ の行を選ぶ", "下の「差し替え」ボタンで別のファイル（H.264 の mp4 / mov など）を選ぶ"] },
            Help { title: "A clip can't be opened", what: "The file exists but this PC can't open it (damaged, or an unsupported format).",
                steps: &["Select the ⚠ row in the Footage tab on the left", "Use the Replace button below and pick another file (for example H.264 mp4 / mov)"] }),
        Kind::Loading => (
            Help { title: "読み込み中", what: "映像を読み込んでいる途中です。大きい映像では少し待ちます。",
                steps: &["そのまま 10〜30 秒待つ", "消えないときは Debug タブで、どの映像か確かめる", "それでも消えないときは Footage の行を選んで「差し替え」"] },
            Help { title: "Still loading", what: "A clip is still loading. Large clips take a while.",
                steps: &["Wait 10–30 seconds", "If it stays, open the Debug tab to see which clip", "Still there: select the row in Footage and press Replace"] }),
        Kind::Frames => (
            Help { title: "コマが届かない", what: "マスターから映像のコマが届いていません（ネットワークが遅い・切れている）。",
                steps: &["この PC とマスターが同じネットワークにつながっているか確かめる", "Wi-Fi が弱いときは有線 LAN につなぎ直す", "直らないときは、この PC に映像を置く（Footage › 差し替え）"] },
            Help { title: "Frames are not arriving", what: "Frames from the master are not arriving (slow or broken network).",
                steps: &["Check that this PC and the master are on the same network", "Use wired LAN if Wi-Fi is weak", "If it stays, put the clip on this PC (Footage › Replace)"] }),
        Kind::Error => (
            Help { title: "再生のずれが大きい", what: "この PC の再生位置が、マスターとの基準からずれています。",
                steps: &["マスターで停止 → 再生をやり直す", "続くときは Debug タブで jumps・dropped が増えていないか見る", "Wi-Fi なら有線 LAN にする"] },
            Help { title: "Playback error is large", what: "This PC's playback position is off from the master's reference.",
                steps: &["On the master, stop and play again", "If it continues, check jumps and dropped in the Debug tab", "Use wired LAN instead of Wi-Fi"] }),
        Kind::Network => (
            Help { title: "ネットワークに届かない", what: "この PC から、ほかの機器へ通信できません。ファイアウォールが止めているか、つながっていません。",
                steps: &["Wi-Fi か LAN ケーブルが、マスターと同じネットワークか確かめる", "「Windows セキュリティ」を開き、「ファイアウォール & ネットワーク保護」→「ファイアウォールによるアプリケーションの許可」→「設定の変更」", "一覧の SyncPlayer にチェックを入れて「OK」（一覧に無いときは「別のアプリを許可する」で SyncPlayer.exe を選ぶ）", "ノートンなど、ほかのソフトがファイアウォールを受け持つ PC では、そのソフトの画面で SyncPlayer を許可する", "SyncPlayer を終了して開き直す"] },
            Help { title: "Can't reach the network", what: "This PC can't talk to other devices. The firewall is blocking it, or it isn't connected.",
                steps: &["Check that Wi-Fi or the LAN cable is on the master's network", "Open Windows Security, then Firewall & network protection, Allow an app through firewall, Change settings", "Tick SyncPlayer and press OK (not listed: Allow another app, and choose SyncPlayer.exe)", "Where another program is the firewall (Norton and the like), allow SyncPlayer there", "Quit and reopen SyncPlayer"] }),
        Kind::Version => (
            Help { title: "版がそろっていない", what: "つないだ機器の SyncPlayer の版が違います。版が違うと同期や表示が合わないことがあります。",
                steps: &["全部の機器で SyncPlayer を同じ版にする（最新版を入れ直す）", "入れ替えたら SyncPlayer を開き直す", "版は Seat Map の Version の列で確かめる"] },
            Help { title: "Versions differ", what: "The connected machines run different SyncPlayer versions, which can break sync or display.",
                steps: &["Install the same, latest version on every machine", "Reopen SyncPlayer after updating", "Check versions in the Seat Map Version column"] }),
        Kind::AnotherMaster => (
            Help { title: "マスターが 2 台ある", what: "展示のマスターは 1 台だけです。ほかの機器がすでにマスターです。",
                steps: &["この PC の役割をフォロワーにする", "この PC をマスターにしたいときは、先にもう一方をフォロワーにする"] },
            Help { title: "Two masters", what: "An exhibition has one master. Another machine is already master.",
                steps: &["Switch this PC to Follower", "To make this PC master, set the other one to Follower first"] }),
        Kind::SeatClash => (
            Help { title: "同じ Seat に 2 台", what: "1 つの Seat に機器が 2 台あります。予備機なら問題ありません。そうでなければ Seat の選び間違いです。",
                steps: &["Seat Map でその Seat の機器を確かめる", "違う方の機器で、正しい Seat に切り替える"] },
            Help { title: "Two machines in one seat", what: "Two machines are in one seat. Fine for a spare; otherwise a seat was chosen wrongly.",
                steps: &["Open Seat Map and look at that seat", "On the wrong machine, switch to the right seat"] }),
        Kind::Generic => (
            Help { title: "お知らせ", what: "全文は下の Debug タブにあります。",
                steps: &["下のタブの Debug を開く", "全文をコピーして報告に貼る"] },
            Help { title: "Notice", what: "The full text is in the Debug tab.",
                steps: &["Open the Debug tab under the preview", "Copy the text and paste it in a report"] }),
    };
    if japanese { ja } else { en }
}

/// A warning's text that opens the explanation when clicked.
pub fn warning(ui: &mut Ui, text: RichText, words: &str, color: egui::Color32, japanese: bool) -> egui::Response {
    let r = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
    let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let h = help(kind_of(words), japanese);
        ui.set_max_width(340.0);
        ui.label(RichText::new(format!("⚠ {}", h.title)).strong().color(color));
        ui.label(RichText::new(words).small().weak());
        ui.add_space(4.0);
        ui.label(RichText::new(if japanese { "何が起きたか" } else { "What happened" }).strong().small());
        ui.label(h.what);
        ui.add_space(4.0);
        ui.label(RichText::new(if japanese { "直し方" } else { "How to fix" }).strong().small());
        for (i, s) in h.steps.iter().enumerate() { ui.label(format!("{}. {s}", i + 1)); }
    });
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_kind_comes_from_the_words_in_either_language() {
        assert_eq!(kind_of("マスクが読めない: a.png"), Kind::Mask);
        assert_eq!(kind_of("Can't read mask: a.png"), Kind::Mask);
        assert_eq!(kind_of("版がちがう Mac がある: X（0.3.8）"), Kind::Version);
        assert_eq!(kind_of("同じ Seat に 2 台（予備機なら問題なし）"), Kind::SeatClash);
        assert_eq!(kind_of("something else"), Kind::Generic);
    }
    #[test]
    fn every_kind_has_steps_in_both_languages() {
        for k in [Kind::Mask, Kind::ClipMissing, Kind::ClipCantOpen, Kind::Loading, Kind::Frames, Kind::Error, Kind::Network, Kind::Version, Kind::AnotherMaster, Kind::SeatClash, Kind::Generic] {
            for ja in [true, false] { let h = help(k, ja); assert!(!h.title.is_empty() && !h.what.is_empty() && !h.steps.is_empty()); }
        }
    }
}
