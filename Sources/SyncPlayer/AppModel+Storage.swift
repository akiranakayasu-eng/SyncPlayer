import AppKit

/// File ▸ Storage Location (Akira 2026-12-05): where this Mac keeps the app's own files.
extension AppModel {
    func storageMenuItem() -> NSMenuItem {
        let item = NSMenuItem(title: L("保存場所", "Storage Location"), action: nil, keyEquivalent: "")
        let menu = NSMenu(title: item.title)
        menu.autoenablesItems = false
        let now = NSMenuItem(title: (ShowStore.base.path as NSString).abbreviatingWithTildeInPath, action: nil, keyEquivalent: "")
        now.isEnabled = false
        menu.addItem(now)
        menu.addItem(.separator())
        menu.addItem(MenuAction.item(L("フォルダを選ぶ…", "Choose Folder…"), key: "") { [weak self] in self?.chooseDataFolder() })
        menu.addItem(MenuAction.item(L("Finder で開く", "Show in Finder"), key: "") { NSWorkspace.shared.open(ShowStore.base) })
        let back = MenuAction.item(L("標準の場所に戻す", "Use the Standard Location"), key: "") { [weak self] in self?.setDataFolder(nil) }
        back.isEnabled = ShowStore.customBase != nil
        menu.addItem(back)
        item.submenu = menu
        return item
    }

    func chooseDataFolder() {
        let p = NSOpenPanel()
        p.canChooseDirectories = true
        p.canChooseFiles = false
        p.canCreateDirectories = true
        p.directoryURL = ShowStore.base
        p.prompt = L("ここに保存する", "Save Here")
        p.message = L("自動保存のショー・控え・受け取ったショーと映像・練習用の素材を置くフォルダ（いまの中身は写し、元は消しません）",
                      "Folder for the autosaved show, backups, received shows and movies, and practice files (the current ones are copied; nothing is deleted)")
        guard runPanel(p) == .OK, let u = p.url else { return }
        setDataFolder(u)
    }

    /// Where Open and Save As start: the show's own folder, else the chosen storage folder (nil = as macOS likes).
    var panelFolder: URL? {
        if let f = showFile { return URL(fileURLWithPath: f).deletingLastPathComponent() }
        return ShowStore.customBase == nil ? nil : ShowStore.base
    }

    func tellMissingDataFolder() {
        guard let c = ShowStore.customBase, ShowStore.base.path != URL(fileURLWithPath: c).path else { return }
        print("storage folder not found: \(c)")
        notify(L("保存場所が見つからないので、標準の場所を使います: \(c)", "Storage location not found, using the standard one: \(c)"))
    }
}
