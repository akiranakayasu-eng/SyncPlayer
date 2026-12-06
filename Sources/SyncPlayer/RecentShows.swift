import AppKit

/// The shows opened or saved lately, with the time of it, newest first (File ▸ Open Recent Show). Kept per Mac.
/// The row shows "name — 2026-12-06 12:30", so shows with one name are told apart by their time (Akira 2026-12-06).
enum RecentShows {
    struct Entry: Equatable { var path: String; var at: Date }
    private static let key = "recentShows"
    static let limit = 20

    static func load() -> [Entry] {
        let raw = UserDefaults.standard.array(forKey: key) as? [[String: Any]] ?? []
        return raw.compactMap { d in
            guard let p = d["path"] as? String, let t = d["at"] as? Double else { return nil }
            return Entry(path: p, at: Date(timeIntervalSince1970: t))
        }
    }

    /// Puts a show on top (opened or saved now); the same file moves up instead of being listed twice.
    static func note(_ path: String, at: Date = Date()) -> [Entry] {
        var all = load().filter { $0.path != path }
        all.insert(Entry(path: path, at: at), at: 0)
        all = Array(all.prefix(limit))
        UserDefaults.standard.set(all.map { ["path": $0.path, "at": $0.at.timeIntervalSince1970] }, forKey: key)
        return all
    }

    static func stamp(_ d: Date) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd HH:mm"
        return f.string(from: d)
    }

    /// Menu titles for entries, newest first: "name — time", with the folder added when two rows share a name and a minute.
    static func titles(_ entries: [Entry]) -> [String] {
        let base = entries.map { (($0.path as NSString).lastPathComponent as NSString).deletingPathExtension + " — " + stamp($0.at) }
        return zip(entries, base).map { e, b in
            base.filter { $0 == b }.count > 1
                ? b + " (" + ((e.path as NSString).deletingLastPathComponent as NSString).lastPathComponent + ")" : b
        }
    }
}

/// File ▸ Open Recent Show, rebuilt each time it opens: the shows opened or saved lately (newest first), then the
/// automatic copy kept before the last changes of each show file (opened detached, so saving never touches the copy).
final class RecentShowsMenu: NSObject, NSMenuDelegate {
    private weak var model: AppModel?
    private var actions: [MenuAction] = []
    init(_ model: AppModel) { self.model = model }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems(); actions.removeAll()
        guard let m = model else { return }
        let fm = FileManager.default
        let recent = RecentShows.load().filter { fm.fileExists(atPath: $0.path) }
        let titles = RecentShows.titles(recent)
        if recent.isEmpty {
            let none = NSMenuItem(title: L("（まだありません）", "(none yet)"), action: nil, keyEquivalent: "")
            none.isEnabled = false
            menu.addItem(none)
        }
        for (e, t) in zip(recent, titles) {
            let a = MenuAction { m.openShow(at: URL(fileURLWithPath: e.path)) }
            actions.append(a)
            let i = NSMenuItem(title: t, action: #selector(MenuAction.fire(_:)), keyEquivalent: "")
            i.target = a
            i.toolTip = e.path
            i.state = m.showFile == e.path ? .on : .off
            menu.addItem(i)
        }
        // The copies kept before a show file's first change of a run (one per file name).
        let dir = ShowStore.base.appendingPathComponent("backups", isDirectory: true)
        let files = ((try? fm.contentsOfDirectory(at: dir, includingPropertiesForKeys: [.contentModificationDateKey])) ?? [])
            .filter { $0.pathExtension == "syncshow" }
            .compactMap { u -> (URL, Date)? in
                guard let d = (try? u.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate else { return nil }
                return (u, d)
            }
            .sorted { $0.1 > $1.1 }
        if !files.isEmpty {
            menu.addItem(.separator())
            let head = NSMenuItem(title: L("以前の保存（自動バックアップ）", "Earlier saves (automatic backups)"), action: nil, keyEquivalent: "")
            head.isEnabled = false
            menu.addItem(head)
            for (u, d) in files {
                let a = MenuAction { m.openBackup(at: u) }
                actions.append(a)
                let i = NSMenuItem(title: u.deletingPathExtension().lastPathComponent + " — " + RecentShows.stamp(d), action: #selector(MenuAction.fire(_:)), keyEquivalent: "")
                i.target = a
                i.toolTip = L("コピーとして開く（保存しても、このバックアップは変わらない）", "Opens as a copy (saving never changes this backup)")
                menu.addItem(i)
            }
        }
    }
}
