import SwiftUI
import AppKit

/// Sync ▸ Sync Settings…: the one place where this Mac's Sync / No-Sync is changed
/// (docs/design/sync-onoff-passphrase.md; Akira 2026-12-06: not a power-button-like switch on the screen,
/// a menu with a settings window, and a confirmation so it cannot change by a slip). The screens only show the state.
struct SyncSettingsView: View {
    @ObservedObject var model: AppModel
    @State private var pick: Bool

    init(model: AppModel) {
        self.model = model
        _pick = State(initialValue: model.syncEnabled)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(L("今の状態", "Current state")).font(.headline)
            Text(model.syncEnabled ? L("Sync（ほかの機器とつながっている）", "Sync (connected to other devices)")
                                   : L("No-Sync（この Mac だけで再生。ネットワークに何も出さない）", "No-Sync (plays on this Mac only; nothing goes on the network)"))
                .foregroundColor(model.syncEnabled ? .green : .secondary)
            Divider()
            Text(L("変える", "Change")).font(.headline)
            HStack(spacing: 10) {
                choice("No-Sync", on: !pick) { pick = false }
                choice("Sync", on: pick) { pick = true }
            }
            Text(L("No-Sync: ポートも Bonjour も開かず、何も送らず、何も聞かない。大学などの共有ネットワークではこちら（標準）。\nSync: 展示の閉じたネットワークで、つなぐ全台に入れる。",
                   "No-Sync: opens no port or Bonjour and sends and hears nothing. Use this on shared networks such as a university (default).\nSync: for a closed exhibition network, on every Mac that takes part."))
                .font(.caption).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
            HStack {
                Spacer()
                Button(L("変更する…", "Change…")) { apply() }
                    .disabled(pick == model.syncEnabled)
            }
            Divider()
            Text(L("合言葉", "Passphrase")).font(.headline)
            Text(L("合言葉は次の版で、この画面に追加されます（今の版は合言葉なしで、同じネットワークの Sync の機器どうしがつながります）。",
                   "The passphrase will be added to this window in the next version (this version has none: Sync machines on one network connect to each other)."))
                .font(.caption).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(20).frame(width: 440)
        .onChange(of: model.syncEnabled) { pick = $0 }
    }

    /// One of the two choices: the chosen one is a solid accent-colour block with white text and a check mark,
    /// the other a plain outline (Akira 2026-12-06: it was hard to tell which was pressed).
    private func choice(_ title: String, on: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 6) {
                Image(systemName: on ? "checkmark.circle.fill" : "circle")
                Text(title).fontWeight(on ? .bold : .regular)
            }
            .frame(width: 130, height: 34)
            .foregroundColor(on ? .white : .primary)
            .background(RoundedRectangle(cornerRadius: 8).fill(on ? Color.accentColor : Color.clear))
            .overlay(RoundedRectangle(cornerRadius: 8).stroke(on ? Color.accentColor : Color.secondary, lineWidth: on ? 2 : 1))
        }
        .buttonStyle(.plain)
    }

    private func apply() {
        let on = pick
        let a = NSAlert()
        a.alertStyle = .warning
        a.messageText = on ? L("Sync に変えますか？", "Switch to Sync?") : L("No-Sync に変えますか？", "Switch to No-Sync?")
        a.informativeText = on
            ? L("この Mac は同じネットワークの機器と自動でつながり、マスターの命令・素材の配信・設定の変更を受け付けます。大学などの共有ネットワークでは、No-Sync のままにしてください。",
                "This Mac will connect to machines on the same network by itself and accept the master's commands, footage and settings. On shared networks such as a university, stay on No-Sync.")
            : L("この Mac は、ほかの機器とのつながりを切り、この Mac だけで再生します。展示では、全台が止まったように見えることがあります。",
                "This Mac will drop its connection to other devices and play alone. In an exhibition it may look as if this Mac left the show.")
        a.addButton(withTitle: on ? L("Sync にする", "Switch to Sync") : L("No-Sync にする", "Switch to No-Sync"))
        a.addButton(withTitle: L("やめる", "Cancel"))
        if a.runModal() == .alertFirstButtonReturn { model.setSyncEnabled(on) } else { pick = model.syncEnabled }
    }
}

extension AppModel {
    /// Menu bar ▸ Sync ▸ Sync Settings…
    func showSyncSettingsWindow() {
        let w = syncSettingsWindow ?? {
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 440, height: 340),
                             styleMask: [.titled, .closable], backing: .buffered, defer: false)
            w.isReleasedWhenClosed = false
            syncSettingsWindow = w
            return w
        }()
        w.contentView = NSHostingView(rootView: SyncSettingsView(model: self))   // fresh: the choice starts at the current state
        w.title = L("Sync 設定", "Sync Settings")
        w.center()
        raisePanel(w)
        w.makeKeyAndOrderFront(nil)
    }
}
