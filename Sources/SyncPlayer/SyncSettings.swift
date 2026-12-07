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
            TimelineView(.periodic(from: .now, by: 2)) { _ in
                let n = model.syncEnabled ? model.presenceDevices.count : 0
                Text(model.syncEnabled
                     ? (n > 0 ? L("Sync（\(n) 台と通信中）", "Sync (\(n) device(s) in contact)")
                              : L("Sync（待ち受け中。ほかの機器は見えていません）", "Sync (listening. No other device is visible yet)"))
                     : model.syncWanted ? (model.passphraseProblem.map { L("No-Sync（Sync を選んでいますが、合言葉が使えないので何も出していません）\n", "No-Sync (Sync is chosen, but the passphrase cannot be used, so nothing goes on the network)\n") + $0 }
                                           ?? L("No-Sync（Sync を選んでいますが、合言葉がないので何も出していません）", "No-Sync (Sync is chosen, but there is no passphrase, so nothing goes on the network)"))
                                        : L("No-Sync（この Mac だけで再生。ネットワークに何も出さない）", "No-Sync (plays on this Mac only; nothing goes on the network)"))
                    .foregroundColor(model.syncEnabled ? (n > 0 ? .green : .orange) : (model.syncWanted && model.passphraseProblem != nil ? .red : .secondary))
            }
            if model.syncEnabled {
                Text(L("同じネットワークに、ブロードキャスト（UDP）と Bonjour（マルチキャスト DNS）で存在を知らせ、ほかの機器の素材取得用に TCP の口を開きます。通信は合言葉で暗号化・認証されますが、機器の存在はネットワーク上の人に分かります。共有ネットワークでは No-Sync にしてください。",
                       "This Mac announces itself on the network by UDP broadcast and Bonjour (multicast DNS), and opens a TCP port for other devices to fetch footage. Traffic is encrypted and authenticated with the passphrase, but anyone on the network can see that this device exists. Use No-Sync on shared networks."))
                    .font(.caption).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            Divider()
            Text(L("変える", "Change")).font(.headline)
            SyncSlideSwitch(on: $pick)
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
            Text(model.hasPassphrase ? L("設定済み（この Mac のキーチェーンに保存）", "Set (kept in this Mac's Keychain)")
                                     : L("未設定。Sync には合言葉が要ります", "Not set. Sync needs a passphrase"))
                .foregroundColor(model.hasPassphrase ? .green : .orange)
            HStack {
                Button(L("新しい部屋を作る…", "Create a room…")) { createRoom() }
                Button(L("合言葉を入れる…", "Enter a passphrase…")) { enterPassphrase() }
                Button(L("合言葉を見る…", "Show passphrase…")) { showPassphrase() }.disabled(!model.hasPassphrase)
            }
            Button(L("箱の設定…", "Box setup…")) { model.showBoxSetupWindow() }
                .help(L("Pi の箱を設定待ち（電源を入れてから 10 分）にして、画面の 6 桁の数字で、Sync と合言葉を送る", "Send Sync and the passphrase to a Pi box in setup mode (10 minutes after power-up), with the 6-digit number on its screen"))
            Text(L("同じ部屋の全台に、同じ合言葉を入れる（1 台で「新しい部屋を作る」→ 出た合言葉をほかの機器に入れる）。合言葉が違う機器とは、同じネットワークでもつながらず、何も聞こえない。合言葉は保存するとすぐ効く（開き直し不要）。",
                   "Every machine in one room needs the same passphrase (create a room on one machine, then enter the passphrase on the others). Machines with another passphrase do not connect and hear nothing, even on the same network. A new passphrase takes effect at once (no reopening)."))
                .font(.caption).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(20).frame(width: 440)
        .onChange(of: model.syncEnabled) { pick = $0 }
    }

    private func showText(_ title: String, _ info: String, _ value: String) {
        let a = NSAlert()
        a.messageText = title
        a.informativeText = info
        let f = NSTextField(labelWithString: value)
        f.font = .monospacedSystemFont(ofSize: 24, weight: .semibold)
        f.isSelectable = true
        f.frame = NSRect(x: 0, y: 0, width: 300, height: 34)
        a.accessoryView = f
        a.addButton(withTitle: L("コピーして閉じる", "Copy and close"))
        a.addButton(withTitle: L("閉じる", "Close"))
        if a.runModal() == .alertFirstButtonReturn {
            NSPasteboard.general.clearContents(); NSPasteboard.general.setString(value, forType: .string)
        }
    }

    private func createRoom() {
        if model.hasPassphrase {
            let c = NSAlert()
            c.alertStyle = .warning
            c.messageText = L("新しい部屋を作りますか？", "Create a new room?")
            c.informativeText = L("今の合言葉は消えます。同じ部屋だったほかの機器とは、新しい合言葉を入れるまでつながりません。", "The current passphrase is replaced. Other machines of the old room do not connect until they get the new passphrase.")
            c.addButton(withTitle: L("作る", "Create")); c.addButton(withTitle: L("やめる", "Cancel"))
            guard c.runModal() == .alertFirstButtonReturn else { return }
        }
        let p = SyncPassphrase.generate()
        guard model.savePassphrase(p) else { return }
        showText(L("新しい部屋の合言葉", "Passphrase of the new room"),
                 L("ほかの機器の Sync 設定に、この合言葉を入れてください。すぐ効きます。", "Enter this passphrase in Sync Settings on the other machines. It takes effect at once."), p)
    }

    private func showPassphrase() {
        guard let p = SyncPassphrase.load() else { return }
        showText(L("合言葉", "Passphrase"), L("同じ部屋に入れる機器に、この合言葉を入れます。", "Enter it on the machines that join this room."), SyncPassphrase.display(p))
    }

    private func enterPassphrase() {
        let a = NSAlert()
        a.messageText = L("合言葉を入れる", "Enter the passphrase")
        a.informativeText = L("10 文字（例 K7QM-4XNP-R2）。大文字小文字とハイフンは気にしません。すぐ効きます。", "10 characters (like K7QM-4XNP-R2). Case and hyphens do not matter. It takes effect at once.")
        let f = NSTextField(frame: NSRect(x: 0, y: 0, width: 300, height: 26))
        f.placeholderString = "XXXX-XXXX-XX"
        a.accessoryView = f
        a.addButton(withTitle: L("保存", "Save")); a.addButton(withTitle: L("やめる", "Cancel"))
        guard a.runModal() == .alertFirstButtonReturn else { return }
        if !model.savePassphrase(f.stringValue) {
            let e = NSAlert()
            e.messageText = L("合言葉が正しくありません", "That passphrase is not valid")
            e.informativeText = L("英数字 10 文字で入れてください。", "Enter 10 letters or digits.")
            e.runModal()
        }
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
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 440, height: 520),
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

/// A slide switch inside the Sync Settings window: No-Sync on the left, Sync on the right. Click or drag the knob.
/// The side that is chosen is a solid accent-colour track and a bold label (Akira 2026-12-06).
struct SyncSlideSwitch: View {
    @Binding var on: Bool
    var body: some View {
        HStack(spacing: 12) {
            Text("No-Sync").fontWeight(on ? .regular : .bold).foregroundColor(on ? .secondary : .primary)
            ZStack(alignment: on ? .trailing : .leading) {
                Capsule().fill(on ? Color.accentColor : Color.gray.opacity(0.55)).frame(width: 68, height: 34)
                Circle().fill(Color.white).shadow(radius: 1).frame(width: 28, height: 28).padding(3)
            }
            .contentShape(Capsule())
            .animation(.easeInOut(duration: 0.15), value: on)
            .gesture(DragGesture(minimumDistance: 0).onEnded { v in
                on = abs(v.translation.width) > 8 ? v.translation.width > 0 : !on
            })
            Text("Sync").fontWeight(on ? .bold : .regular).foregroundColor(on ? .primary : .secondary)
        }
    }
}
