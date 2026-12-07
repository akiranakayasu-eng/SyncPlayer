import AppKit

/// The menu bar's "Screens" menu: pick a Screen of the seat shown, send the selected Screen to a display, or gather
/// every Screen on one display. Rebuilt each time it opens, so it follows the seat, the Screens and the displays now.
final class ScreensMenu: NSObject, NSMenuDelegate {
    private weak var model: AppModel?
    private var actions: [MenuAction] = []
    init(_ model: AppModel) { self.model = model }

    private func item(_ title: String, key: String = "", mask: NSEvent.ModifierFlags = [], checked: Bool = false, enabled: Bool = true, _ run: @escaping () -> Void) -> NSMenuItem {
        let a = MenuAction(run)
        actions.append(a)
        let i = NSMenuItem(title: title, action: enabled ? #selector(MenuAction.fire(_:)) : nil, keyEquivalent: key)
        i.target = a
        if !key.isEmpty { i.keyEquivalentModifierMask = mask }
        i.state = checked ? .on : .off
        return i
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        actions.removeAll()
        guard let m = model else { return }
        let outs = m.viewSeatOutputs
        let head = NSMenuItem(title: m.show.seats.count > 1 ? "Seat " + m.viewSeatName : L("Screen を選ぶ", "Select Screen"), action: nil, keyEquivalent: "")
        head.isEnabled = false
        menu.addItem(head)
        for (n, o) in outs.enumerated() {
            menu.addItem(item(o.name, key: n < 9 ? String(n + 1) : "", mask: .control, checked: m.selectedOutput == o.id) { m.selectedOutput = o.id })
        }
        menu.addItem(.separator())
        let canSend = !m.isViewingOtherSeat
        let count = max(m.screenShort.count, 1)
        func name(_ i: Int) -> String { i < m.screenShort.count ? m.screenShort[i] : "Display \(i + 1)" }
        let sendItem = NSMenuItem(title: L("選んだ Screen をディスプレイへ移動", "Send Selected Screen to Display"), action: nil, keyEquivalent: "")
        let send = NSMenu()
        let cur = m.selectedOutputConfig?.screen
        for i in 0..<count {
            send.addItem(item(name(i), checked: cur == i, enabled: canSend && m.selectedOutput != nil) {
                if let id = m.selectedOutput { m.sendOutputs([id], toDisplay: i) }
            })
        }
        sendItem.submenu = send
        sendItem.isEnabled = canSend
        menu.addItem(sendItem)
        let gatherItem = NSMenuItem(title: L("すべての Screen をディスプレイに集める", "Gather All Screens on Display"), action: nil, keyEquivalent: "")
        let gather = NSMenu()
        for i in 0..<count {
            gather.addItem(item(name(i), enabled: canSend) { m.sendOutputs(toDisplay: i) })
        }
        gatherItem.submenu = gather
        gatherItem.isEnabled = canSend
        menu.addItem(gatherItem)
        menu.addItem(.separator())
        menu.addItem(item(m.allFullscreen ? L("すべての Screen の全画面を戻す", "Leave Full Screen on All Screens") : L("すべての Screen を全画面にする", "All Screens Full Screen"), enabled: canSend) { m.setAllFullscreen(!m.allFullscreen) })
        if !canSend {
            let note = NSMenuItem(title: L("別の Seat を見ているときは、その Seat の Mac で行う", "While viewing another seat, do this on that seat's Mac"), action: nil, keyEquivalent: "")
            note.isEnabled = false
            menu.addItem(note)
        }
    }
}
