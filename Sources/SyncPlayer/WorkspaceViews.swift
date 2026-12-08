import SwiftUI
import AppKit
import UniformTypeIdentifiers

/// The workspaces as icons in the top bar: the shown one highlighted, the names in the tooltips.
struct WorkspaceTabs: View {
    let model: AppModel
    @ObservedObject var store: LayoutStore

    var body: some View {
        let list = store.workspaces?.list ?? WorkspaceSet.presets
        let current = store.workspaces?.current ?? "edit"
        // When the window is too narrow for all the icons: one menu.
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 2) {
                ForEach(Array(list.enumerated()), id: \.element.id) { i, w in
                    Button { store.select(w.id) } label: { Image(systemName: w.icon).frame(width: 18, height: 16) }
                        .buttonStyle(BlenderButtonStyle(selected: w.id == current))
                        .help(WorkspaceSet.title(w) + (i < 6 ? "（⌘\(i + 1)）" : "") + (w.locked ? L("・ロック中", " (locked)") : ""))
                        .contextMenu { WorkspaceCommands(model: model, store: store, id: w.id) }
                }
            }
            Menu {
                ForEach(list, id: \.id) { w in
                    Button { store.select(w.id) } label: { Label(WorkspaceSet.title(w), systemImage: w.icon) }
                }
            } label: {
                Image(systemName: list.first { $0.id == current }?.icon ?? "square.grid.2x2")
            }
            .fixedSize()
            .help(L("ワークスペースを選ぶ", "Choose a workspace"))
        }
    }
}

/// Right-click on a workspace's icon: that workspace is shown, then the command acts on it.
struct WorkspaceCommands: View {
    let model: AppModel
    let store: LayoutStore
    let id: String

    var body: some View {
        Button(L("名前を変える…", "Rename…")) { store.select(id); WorkspaceDialogs.rename(store) }
        Button(L("複製", "Duplicate")) { store.select(id); store.duplicate() }
        Button(L("削除…", "Delete…")) { store.select(id); WorkspaceDialogs.delete(store) }
        Divider()
        Button(L("この配置を既定に戻す", "Reset This Layout")) { store.select(id); store.reset() }
        Button(L("ロックの切り替え", "Lock / Unlock")) { store.select(id); store.setLocked(!store.locked) }
    }
}

/// The questions asked about workspaces.
enum WorkspaceDialogs {
    private static func ask(_ title: String, _ value: String) -> String? {
        let a = NSAlert()
        a.messageText = title
        let field = NSTextField(string: value)
        field.frame = NSRect(x: 0, y: 0, width: 260, height: 24)
        a.accessoryView = field
        a.addButton(withTitle: "OK")
        a.addButton(withTitle: L("キャンセル", "Cancel"))
        a.window.initialFirstResponder = field
        return a.runModal() == .alertFirstButtonReturn ? field.stringValue : nil
    }

    private static func confirm(_ title: String, _ button: String) -> Bool {
        let a = NSAlert()
        a.messageText = title
        a.addButton(withTitle: button)
        a.addButton(withTitle: L("キャンセル", "Cancel"))
        return a.runModal() == .alertFirstButtonReturn
    }

    static func add(_ store: LayoutStore) {
        if let name = ask(L("いまの配置を新しいワークスペースとして保存", "Save the current layout as a new workspace"), "") { store.add(name: name) }
    }

    static func rename(_ store: LayoutStore) {
        guard let w = store.workspaces?.shown else { return }
        if let name = ask(L("ワークスペースの名前", "Workspace name"), WorkspaceSet.title(w)) { store.rename(name) }
    }

    static func delete(_ store: LayoutStore) {
        guard let set = store.workspaces, set.list.count > 1 else { return }
        if confirm(L("ワークスペース「\(WorkspaceSet.title(set.shown))」を削除しますか？", "Delete the workspace \"\(WorkspaceSet.title(set.shown))\"?"), L("削除", "Delete")) {
            store.remove()
        }
    }

    static func resetAll(_ store: LayoutStore) {
        if confirm(L("ワークスペースをすべて初期に戻しますか？追加したものは消えます。", "Reset all workspaces? The ones you added are removed."), L("初期に戻す", "Reset")) {
            store.resetAll()
        }
    }

    static func export(_ store: LayoutStore) {
        store.adopt()
        guard let data = store.workspaces?.json() else { return }
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.json]
        panel.nameFieldStringValue = "SyncPlayer-workspaces.json"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do { try data.write(to: url, options: .atomic) } catch { NSAlert(error: error).runModal() }
    }

    static func importFile(_ store: LayoutStore) {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.json]
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
        let added = size < 1_000_000 ? (try? Data(contentsOf: url)).map { store.take($0) } ?? 0 : 0
        if added == 0 {
            let a = NSAlert()
            a.messageText = L("読み込むワークスペースがありませんでした", "There was no workspace to import")
            a.runModal()
        }
    }
}

/// View ▸ Workspace. Built again each time it opens, as the list changes.
final class WorkspaceMenu: NSObject, NSMenuDelegate {
    private weak var model: AppModel?

    func menu(for model: AppModel) -> NSMenu {
        self.model = model
        let menu = NSMenu(title: L("ワークスペース", "Workspace"))
        menu.delegate = self
        menuNeedsUpdate(menu)
        return menu
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        guard let store = model?.layoutStore else { return }
        menu.removeAllItems()
        let list = store.workspaces?.list ?? WorkspaceSet.presets
        let current = store.workspaces?.current ?? "edit"
        for (i, w) in list.enumerated() {
            let item = MenuAction.item(WorkspaceSet.title(w), key: i < 6 ? "\(i + 1)" : "") { store.select(w.id) }
            item.state = w.id == current ? .on : .off
            item.image = NSImage(systemSymbolName: w.icon, accessibilityDescription: nil)
            menu.addItem(item)
        }
        func add(_ title: String, _ key: String = "", mask: NSEvent.ModifierFlags = .command, _ run: @escaping () -> Void) -> NSMenuItem {
            let item = MenuAction.item(title, key: key, run)
            item.keyEquivalentModifierMask = mask
            menu.addItem(item)
            return item
        }
        menu.addItem(.separator())
        _ = add(L("前のワークスペース", "Previous Workspace"), String(UnicodeScalar(NSLeftArrowFunctionKey)!), mask: [.command, .option]) { store.step(-1) }
        _ = add(L("次のワークスペース", "Next Workspace"), String(UnicodeScalar(NSRightArrowFunctionKey)!), mask: [.command, .option]) { store.step(1) }
        menu.addItem(.separator())
        _ = add(L("いまの配置を新しいワークスペースとして保存…", "Save Current Layout as New Workspace…")) { WorkspaceDialogs.add(store) }
        _ = add(L("名前を変える…", "Rename…")) { WorkspaceDialogs.rename(store) }
        _ = add(L("複製", "Duplicate")) { store.duplicate() }
        _ = add(L("削除…", "Delete…")) { WorkspaceDialogs.delete(store) }
        menu.addItem(.separator())
        _ = add(L("この配置を既定に戻す", "Reset This Layout")) { store.reset() }
        _ = add(L("すべて初期に戻す…", "Reset All…")) { WorkspaceDialogs.resetAll(store) }
        add(L("配置をロック", "Lock Layout")) { store.setLocked(!store.locked) }.state = store.locked ? .on : .off
        menu.addItem(.separator())
        _ = add(L("書き出す…", "Export…")) { WorkspaceDialogs.export(store) }
        _ = add(L("読み込む…", "Import…")) { WorkspaceDialogs.importFile(store) }
    }
}
