import AppKit
import SwiftUI
import UniformTypeIdentifiers
import ServiceManagement
import AVFoundation

/// The check before an exhibition (展示の前の点検) and the detailed status helpers it uses.
/// Moved out of AppModel.swift without changing it (2026-12-04, docs/map.md R-4); stored properties stay in AppModel.
extension AppModel {
    // MARK: the check before an exhibition (展示の前の点検)

    struct CheckItem: Identifiable {
        let id = UUID()
        /// true = fine, false = needs doing, nil = could not be checked from the app.
        let ok: Bool?
        let text: String
        let fix: String
    }
    /// Clear the check results (Akira 2026-11-26: a Clear after checking).
    func clearExhibitCheck() { checks = []; checkedAt = nil }

    func runExhibitCheck() {
        var c: [CheckItem] = []
        func add(_ ok: Bool?, _ text: String, _ fix: String) { c.append(CheckItem(ok: ok, text: text, fix: fix)) }
        add(showFile != nil, L("ショーを保存してある", "The show is saved"), L("上の「別名で保存…」で保存する（再起動のあと、このショーが開く）", "Save with Save As… at the top (it opens after a restart)"))
        add(!show.clips.contains { clipBroken($0.id) }, L("映像が全部開ける", "All clips open"), L("左の Footage で「⚠︎ 開けない」の行を右クリックして「差し替え」", "In Footage, right-click the rows marked ⚠︎ › Replace Footage"))
        let masks = show.outputs.flatMap { $0.layers.compactMap(\.mask) }
        add(!masks.contains { !FileManager.default.fileExists(atPath: $0) || GPU.shared?.maskReady($0) == false },
            L("マスクが全部読める", "All masks are readable"), L("Properties のタブのマスクで画像を選び直す", "Choose the image again under Mask in the Properties tab"))
        add(show.outputs.contains { $0.fullscreen }, L("全画面の Screen がある", "A screen is full screen"), L("左の Screen で「全画面にする（F）」を入れる", "Turn on Full Screen (F) under Screens"))
        add(openAtLogin, L("ログインしたら SyncPlayer を開く", "SyncPlayer opens at login"), L("下の「ログインしたら SyncPlayer を開く」を入れる（全台）", "Turn on Open SyncPlayer at Login below (all Macs)"))
        if isMaster {
            add(exhibitMaster, L("この Mac は展示のマスター", "This Mac is the exhibition master"), L("マスターの Mac なら「起動したらマスターで始める」を入れる（1 台だけ）", "On the master Mac, turn on \"Start as master at launch\" (one Mac only)"))
            // Versions are compared among Macs only: Windows and iOS have their own numbers ("-win", "-ios").
            let macPeers = peers.filter { AppModel.comparesVersion(ver: $0.ver, os: $0.os) }
            let other = macPeers.filter { $0.ver != AppModel.version }.count
            add(macPeers.isEmpty ? nil : other == 0,
                macPeers.isEmpty ? L("フォロワーが見えない（ほかの Mac を開いてから点検すると、版もそろっているか見られる）", "No followers seen (open the other Macs first to also check their versions)")
                    : other == 0 ? L("フォロワーの Mac \(macPeers.count) 台が同じ版（\(AppModel.version)）", "\(macPeers.count) follower Mac(s) on the same version (\(AppModel.version))")
                    : L("フォロワーの Mac \(macPeers.count) 台のうち \(other) 台が別の版か古い版（この Mac は \(AppModel.version)）", "\(other) of \(macPeers.count) follower Mac(s) on another or old version (this Mac: \(AppModel.version))"),
                L("版のちがう Mac に、同じ版の SyncPlayer を入れ直す", "Install the same SyncPlayer version on those Macs"))
        } else {
            add(follower?.masterAlive ?? false, L("マスターが見えている", "The master is seen"), L("マスターの Mac を開く。開いているなら同じネットワークか確かめる", "Open the master Mac. If it is open, check the network"))
            add(follower.flatMap { f in f.masterAlive ? (f.masterVer.map { AppModel.comparesVersion(ver: $0, os: nil) ? $0 == AppModel.version : true } ?? false) : nil },
                L("マスターと同じ版", "Same version as the master"), L("マスターと同じ版の SyncPlayer を全台に入れる（版が分からないときはマスターが古い版）。入手: https://github.com/akiranakayasu-eng/SyncPlayer/releases", "Install the same version as the master on all Macs (unknown means the master is old). Get it: https://github.com/akiranakayasu-eng/SyncPlayer/releases"))
        }
        add(!(exhibitTakenOver && exhibitMaster && master == nil), L("展示のマスターは 1 台だけ", "Only one exhibition master"), L("ほかの Mac の「展示のマスター」を切る", "Turn off Exhibition Master on the other Mac"))
        add(!netBlocked, L("ネットワークに届く", "The network is reachable"), L("システム設定 → プライバシーとセキュリティ → ローカルネットワークで SyncPlayer を入れる", "Turn on SyncPlayer in System Settings → Privacy & Security → Local Network"))
        add(!infoShownNow && !showIdent && !showLabels, L("動作確認の文字と名前の表示（I・N・T）を消してある", "Info text and names (I, N, T) are off"), L("I・N・T を切る", "Turn off I, N and T"))
        add(AppModel.pmsetValue("autorestart").map { $0 == "1" }, L("停電のあと電源が戻ると Mac が起動する", "The Mac starts when power returns"),
            L("ターミナルで sudo pmset -a autorestart 1、またはシステム設定の「停電後に自動的に起動」", "sudo pmset -a autorestart 1 in Terminal, or Start up automatically after a power failure in System Settings"))
        add(AppModel.plist("/Library/Preferences/com.apple.loginwindow.plist").map { $0["autoLoginUser"] != nil },
            L("電源を入れると自動でログインする", "It logs in automatically"), L("システム設定 → ユーザとグループ → 自動ログイン", "System Settings → Users & Groups → Automatic login"))
        let su = AppModel.plist("/Library/Preferences/com.apple.SoftwareUpdate.plist")
        add(su.flatMap { ($0["AutomaticallyInstallMacOSUpdates"] as? Bool).map { !$0 } }, L("macOS が勝手にアップデートしない", "macOS doesn't update by itself"),
            L("システム設定 → 一般 → ソフトウェアアップデート → 自動アップデートで「macOS アップデートをインストール」を切る", "System Settings → General → Software Update → Automatic Updates: turn off Install macOS updates"))
        checks = c
        checkedAt = Date()
    }

    static func plist(_ path: String) -> [String: Any]? {
        NSDictionary(contentsOfFile: path) as? [String: Any]
    }

    /// A value from `pmset -g` (nil when it cannot be read).
    static func pmsetValue(_ key: String) -> String? {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/bin/pmset")
        p.arguments = ["-g"]
        let pipe = Pipe()
        p.standardOutput = pipe
        p.standardError = FileHandle.nullDevice
        guard (try? p.run()) != nil else { return nil }
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        p.waitUntilExit()
        let text = String(decoding: data, as: UTF8.self)
        for line in text.split(separator: "\n") {
            let parts = line.split(whereSeparator: { $0 == " " || $0 == "\t" })
            if parts.first.map(String.init) == key, parts.count >= 2 { return String(parts[1]) }
        }
        return nil
    }

    /// System Settings at Privacy & Security > Local Network.
    func openLocalNetworkSettings() {
        if let u = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork") {
            NSWorkspace.shared.open(u)
        }
    }

    /// Whether a machine's version is a Mac version to compare with this one. Windows ("0.1.0-win") and
    /// iOS ("-ios") number their own versions, so they are left out (Windows check M2). `os` is what the
    /// ping said; without it the version's ending tells.
    static func comparesVersion(ver: String, os: String?) -> Bool {
        if let os { return os == "mac" }
        return !(ver.contains("-win") || ver.contains("-ios") || ver.contains("-linux"))
    }

    /// The first thing the detailed status warns about, in a few words (nil when all is well).
    func problemNow() -> String? {
        if let mv = follower?.masterVer, AppModel.comparesVersion(ver: mv, os: nil), mv != AppModel.version { return L("版がちがう（マスター \(mv)、この Mac \(AppModel.version)）。マスターと同じ版を入れる", "Version differs (master \(mv), this Mac \(AppModel.version)). Install the master's version") }
        // A master older than v0.3.3 does not send its version: say so rather than look all right.
        if let f = follower, f.masterAlive, f.masterVer == nil { return L("マスターの版が分からない（古い版かも。全台を同じ版にする）", "Master version unknown (maybe old; use one version on all Macs)") }
        if master != nil {
            if let p = peers.first(where: { $0.ver == "?" && AppModel.comparesVersion(ver: $0.ver, os: $0.os) }) { return L("古い版の Mac がある: \(String(p.name.prefix(16)))（全台を同じ版にする）", "A Mac has an old version: \(String(p.name.prefix(16))) (use one version on all Macs)") }
            if let p = peers.first(where: { AppModel.comparesVersion(ver: $0.ver, os: $0.os) && $0.ver != AppModel.version }) { return L("版がちがう Mac がある: \(String(p.name.prefix(16)))（\(p.ver)）", "A Mac has another version: \(String(p.name.prefix(16))) (\(p.ver))") }
            if let p = peers.first(where: { $0.warn != nil }) { return L("\(String(p.name.prefix(16))) に注意: \(p.warn!)", "Check \(String(p.name.prefix(16))): \(p.warn!)") }
        }
        if exhibitTakenOver && exhibitMaster && master == nil { return L("ほかの Mac がマスター（展示のマスターは 1 台だけ）", "Another Mac is master (only one exhibition master)") }
        return ownProblem()
    }

    /// The first problem of this Mac itself (movies, masks, loading, offset, network), without what
    /// it hears from the others. The Seat Map shows it on the master's own card (check 2 N2).
    func ownProblem() -> String? {
        if let s = footageStatus { return s }
        for (id, n) in transport.orderedNodes where missingFiles().contains(n.url.path) {
            return L("素材がない: \(String(clipName(id).prefix(30)))", "Clip missing: \(String(clipName(id).prefix(30)))")
        }
        for (id, n) in transport.orderedNodes {
            if n.items.contains(where: { $0.status == .failed }) || missingFiles().contains(n.url.path) {
                return L("映像が開けない: \(String(clipName(id).prefix(20)))", "Can't open clip: \(String(clipName(id).prefix(20)))")
            }
        }
        for o in show.outputs {
            for l in o.layers {
                guard let m = l.mask else { continue }
                if missingFiles().contains(m) || GPU.shared?.maskReady(m) == false {
                    return L("マスクが読めない: \(String((m as NSString).lastPathComponent.prefix(20)))", "Can't read mask: \(String((m as NSString).lastPathComponent.prefix(20)))")
                }
            }
        }
        for (id, n) in transport.orderedNodes {
            if !n.ready { return L("読み込み中: \(String(clipName(id).prefix(20)))", "Loading: \(String(clipName(id).prefix(20)))") }
            if transport.frames[id]?.gaveUp == true { return L("コマが届かない: \(String(clipName(id).prefix(20)))", "Frames not arriving: \(String(clipName(id).prefix(20)))") }
        }
        if (transport.schedule?.playing ?? false), follower?.stats.ready ?? isMaster,
           abs(transport.maxError) > 0.02 {
            return String(format: L("ずれが大きい %.0f ms", "Large error %.0f ms"), abs(transport.maxError) * 1000)
        }
        // Last, so it does not hide the problems above; and not for a master on its own (one Mac
        // practising without a network is fine — the exhibition tab still shows the warning).
        if netBlocked && !(master != nil && peers.isEmpty) {
            return L("ネットワークに届かない（ローカルネットワークの許可か、つなぎ方を確かめる）", "Can't reach the network (check Local Network permission or the connection)")
        }
        return nil
    }

    func roleLine() -> String {
        String(format: "%@ %@  %@\npos %.3f s  error %+.1f ms  jumps %d",
               isMaster ? "MASTER" : "follower", opts.name, show.fileLabel, transport.displayTime(),
               transport.maxError * 1000, transport.resyncCount)
    }

    func clockLines() -> String {
        var s = ""
        if let c = transport.schedule?.cycle, c > 0 {
            s += String(format: L("\nループ %.3f s（全員いっしょ、短い映像は最後のコマで待つ）", "\nLoop %.3f s (all together; shorter clips hold their last frame)"), c)
        } else if transport.schedule != nil {
            s += L("\nループ: 映像ごとの尺", "\nLoop: each clip's own length")
        }
        if let f = follower {
            let st = f.stats
            s += String(format: "\nmaster %@  clock %@ offset %+.3f ms  rtt %.3f ms",
                        f.masterName.map { "\($0) (\(f.masterHost))" } ?? f.masterHost, st.ready ? "ok" : "learning", st.offset * 1000, st.rtt * 1000)
            if transport.schedule == nil { s += "  (waiting for master)" }
            if let mf = f.masterFile, mf != show.fileLabel { s += L("\n⚠︎ マスターの映像は \(mf)", "\n⚠︎ the master plays \(mf)") }
        } else if let m = master {
            s += m.schedule.playing ? L("\n再生中 — space で停止", "\nPlaying — space to stop") : L("\n停止中 — space で再生", "\nStopped — space to play")
        }
        return s
    }

    /// Text on the output windows.
    func outputInfo() -> String {
        var s = roleLine() + clockLines()
        if editMode != .none, nudgeOverlay != nil {
            s += L("\n編集: ", "\nEditing: ") + (editMode == .corners ? L("四隅", "corner pin") : editMode == .bezier ? "Bezier" : L("曲面メッシュ", "mesh")) + L("  点 ", "  point ") + "\(selectedHandle + 1)/\(nudgeOverlay?.handleCount ?? 0)"
        }
        if hostNow() < messageUntil { s += "\n" + message }
        if showHelp { s += "\n" + AppModel.keyHelp }
        return s
    }

    /// Movies and mask images not found on disk, checked at most every 2 s (a sleeping disk can be slow to answer).
    func missingFiles() -> Set<String> {
        let now = hostNow()
        if now - missingCache.at > 2 {
            let masks = show.outputs.flatMap { $0.layers.compactMap(\.mask) }
            missingCache = (now, Set((transport.orderedNodes.map(\.node.url.path) + masks)
                                        .filter { !FileManager.default.fileExists(atPath: $0) }))
        }
        return missingCache.paths
    }

    /// Rows of the detailed status: each clip's state as well, problems coloured and with what to do.
    func statusLines() -> [StatusLine] {
        var out: [StatusLine] = []
        func add(_ t: String, _ level: Int = 0, _ fix: String? = nil) {
            out.append(StatusLine(id: out.count, text: t, level: level, fix: fix))
        }
        let maxErr = transport.maxError * 1000
        // An important (long) message first and in orange, so it is seen without scrolling; short ones
        // at the end as before, so the rows don't jump each time (check 67 L3).
        let longNow = hostNow() < messageUntil && hostNow() < longUntil
        if longNow { add(message, 2) }
        add(String(format: "%@ %@  %@", isMaster ? "MASTER" : "follower", opts.name, show.fileLabel))
        add(playLoadText, (droppedMinute.last > 300 && playingSince != nil) ? 2 : 0,
            droppedMinute.last > 300 && playingSince != nil ? L("コマ落ちが多い。素材のプレビューを閉じる、操作の窓を隠す（S）、映像の本数か大きさを減らす", "Many dropped frames. Close the footage preview, hide the control window (S), or use fewer or smaller clips") : nil)
        add(String(format: "pos %.3f s  error %+.1f ms  jumps %d", transport.displayTime(), maxErr, transport.resyncCount),
            abs(maxErr) > 40 ? 3 : abs(maxErr) > 8 ? 2 : 0,
            abs(maxErr) > 8 ? L("ずれが大きい。数秒で戻らないときは、映像の本数か大きさを減らす（目安 1080p 以下、H.264/HEVC）", "Large error. If it doesn't settle in a few seconds, use fewer or smaller clips (about 1080p or less, H.264/HEVC)") : nil)
        if exhibitTakenOver && exhibitMaster && master == nil {
            add(L("この Mac は「展示のマスター」ですが、ほかの Mac がマスターです", "This Mac is Exhibition Master, but another Mac is master"), 3,
                L("「展示のマスター」を入れるのは 1 台だけ。ほかの Mac の設定から外す", "Only one Mac may be Exhibition Master. Turn it off on the other Mac"))
        }
        for o in show.outputs {
            for l in o.layers {
                guard let m = l.mask else { continue }
                let name = (m as NSString).lastPathComponent
                if missingFiles().contains(m) {
                    add(L("マスク \(name) が見つかりません（\(o.name)）— マスクなしで映っています", "Mask \(name) not found (\(o.name)) — showing without it"), 3,
                        L("マスク画像の場所が変わっていないか確かめ、レイヤーのマスクを選び直す", "Check whether the mask image moved, and choose it again for the layer"))
                } else if GPU.shared?.maskReady(m) == false {
                    add(L("マスク \(name) を読めません（\(o.name)）— マスクなしで映っています", "Can't read mask \(name) (\(o.name)) — showing without it"), 3,
                        L("PNG か JPEG の白黒画像にして選び直す", "Use a black-and-white PNG or JPEG and choose it again"))
                }
            }
        }
        if let c = transport.schedule?.cycle, c > 0 {
            add(String(format: L("ループ %.3f s（全員いっしょ、短い映像は最後のコマで待つ）", "Loop %.3f s (all together; shorter clips hold their last frame)"), c))
        } else if transport.schedule != nil {
            add(L("ループ: 映像ごとの尺", "Loop: each clip's own length"))
        }
        if let f = follower {
            let st = f.stats
            add(String(format: "master %@  clock %@  offset %+.3f ms  rtt %.3f ms",
                       f.masterName.map { "\($0) (\(f.masterHost))" } ?? f.masterHost, st.ready ? "ok" : "learning",
                       st.offset * 1000, st.rtt * 1000),
                st.ready ? (st.rtt > 0.020 ? 2 : 1) : 2,
                !st.ready ? L("時計を合わせています。数秒で ok になります", "Syncing the clock. It turns ok in a few seconds")
                    : st.rtt > 0.020 ? L("ネットワークが遅い（rtt 20 ms 超）。有線 LAN か、同じルーターにつなぐ", "Slow network (rtt over 20 ms). Use wired LAN or the same router") : nil)
            if transport.schedule == nil {
                add(L("マスター待ち", "Waiting for the master"), 2, L("マスターの Mac で SyncPlayer が開いているか、同じネットワークか、ローカルネットワークの許可を確かめる", "Check that SyncPlayer is open on the master, the network, and Local Network permission"))
            }
            if let mf = f.masterFile, mf != show.fileLabel {
                add(L("マスターの映像は \(mf)", "The master plays \(mf)"), 2, L("マスターと同じショーファイルを開く", "Open the same show file as the master"))
            }
        } else if let m = master {
            add(m.schedule.playing ? L("再生中 — space で停止", "Playing — space to stop") : L("停止中 — space で再生", "Stopped — space to play"), m.schedule.playing ? 1 : 0)
        }
        for (id, n) in transport.orderedNodes {
            let name = clipName(id)
            if n.items.contains(where: { $0.status == .failed }) || missingFiles().contains(n.url.path) {
                add(L("\(name): 開けません", "\(name): can't open"), 3, L("ファイルの場所が変わったか確かめ、Footage の行を右クリックして「差し替え」で選び直す。開けない形式なら H.264/HEVC の mov・mp4 に書き出す", "Check whether the file moved and choose it again with right-click › Replace Footage in Footage. If the format won't open, export H.264/HEVC mov or mp4"))
            } else if !n.ready {
                add(L("\(name): 読み込み中", "\(name): loading"))
            } else {
                var t = String(format: "%@: %.1f s  error %+.2f ms  avg %+.2f ms  jumps %d  loops %d",
                               name, n.duration, n.lastError * 1000, n.errorEMA * 1000, n.resyncCount, n.loopCount)
                var level = 1
                var fix: String? = nil
                let avg = abs(n.errorEMA * 1000)
                if abs(n.lastError) > n.hardLimit { level = 3; fix = L("大きくずれた。続くときは映像を軽くする（解像度を下げる・本数を減らす）", "Large jump. If it continues, lighten the clips (lower resolution, fewer clips)") }
                else if avg > n.softLimit * 1000 { level = 2; fix = L("少しずれている。jumps が増え続けるなら映像を軽くする", "Slightly off. If jumps keep rising, lighten the clips") }
                if let f = transport.frames[id] {
                    t += String(format: "  %dx%d %@  dropped %d",
                                Int(n.videoSize.width), Int(n.videoSize.height), f.format, f.framesDropped)
                    let total = f.framesShown + f.framesDropped
                    if f.gaveUp {
                        t += L("  コマが届かない", "  frames not arriving"); level = 3
                        fix = L("この Mac では表示しきれない。解像度を下げるか本数を減らす", "This Mac can't keep up. Lower the resolution or use fewer clips")
                    } else if f.fellBack {
                        t += L("  形を下げた", "  fell back"); level = max(level, 2)
                        fix = fix ?? L("コマの形を下げて表示中。気になるなら解像度を下げる", "Showing frames in a simpler format. Lower the resolution if it matters")
                    } else if total > 300 && Double(f.framesDropped) / Double(total) > 0.05 {
                        level = max(level, 2)
                        fix = fix ?? L("コマが落ちている（5% 超）。ほかのアプリや画面共有を閉じる、映像を軽くする", "Frames dropping (over 5%). Close other apps or screen sharing, or lighten the clips")
                    }
                }
                add(t, level, fix)
            }
        }
        for o in show.outputs {
            guard let w = outputs[o.id] else { continue }
            let r = w.picture.renderer.drawRate
            add(String(format: L("描画 %@ %.0f fps", "Draw %@ %.0f fps"), o.name, r), r > 0 && r < 50 ? 2 : 0,
                r > 0 && r < 50 ? L("描画が遅い。Screen・レイヤーの数か映像の大きさを減らす", "Drawing is slow. Use fewer screens or layers, or smaller clips") : nil)
        }
        if hostNow() < messageUntil && !longNow { add(message) }
        return out
    }

    func printLog() {
        guard let p = transport.primary else { return }
        let pos = p.position
        var line = String(format: "%.3f\t%@\t%@\tpos=%.3f\terr_ms=%+.2f\tavg_ms=%+.2f\trate=%.4f\tjumps=%d\tloops=%d\tclips=%d\tmaxerr_ms=%+.2f",
                          Date().timeIntervalSince1970, opts.name, master != nil ? "M" : "F",
                          pos.isFinite ? pos : 0, p.lastError * 1000, p.errorEMA * 1000, p.player.rate,
                          transport.resyncCount, p.loopCount, transport.nodes.count, transport.maxError * 1000)
        if let st = follower?.stats {
            line += String(format: "\toffset_ms=%+.3f\trtt_ms=%.3f", st.offset * 1000, st.rtt * 1000)
        }
        // Load check: frames shown / skipped over all clips, and the slowest output's draw rate.
        let fs = Array(transport.frames.values)
        let rates = outputs.values.map { $0.picture.renderer.drawRate }
        line += "\tplayed=" + playedText + String(format: "\tdropped_since_play=%d\tdropped_last_min=%d", max(0, droppedTotal - droppedAtPlay), droppedMinute.last)
        line += String(format: "\tloop_warm=%d\tloop_cold=%d", transport.warmStarts, transport.coldStarts)
        line += String(format: "\tshown=%d\tdropped=%d\tdraw_fps=%.1f\tformats=%@",
                       fs.reduce(0) { $0 + $1.framesShown }, fs.reduce(0) { $0 + $1.framesDropped }, rates.min() ?? 0,
                       Set(fs.map(\.format)).sorted().joined(separator: ","))
        print(line); fflush(stdout)
    }

    func willTerminate() {
        Relaunch.writeMarker()   // this end is on purpose: the reopen check leaves it alone
        saveNow()
        transport.stopAll()
    }
}
