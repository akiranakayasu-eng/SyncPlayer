import Foundation

// Layout commands of the command port (docs guide §12). They let a script (tools/ui-smoke.sh, Claude) do what a
// person does with the corners, the panel menu and the workspace tabs, and read the result back from /status.
//   POST /workspace?id=edit | ?n=2 | ?step=1
//   POST /layout?op=split&path=a&axis=h&ratio=0.4&kind=slice
//   POST /layout?op=join&keep=ba&remove=bb      op=swap&a=&b=      op=moveTab&from=&tab=&to=&index=
//   POST /layout?op=resize&path=&ratio=         op=collapse&path=&on=1      op=close&path=      op=maximize[&path=]
// A refused change answers 409 and changes nothing. Status shows "workspace", "workspaces", "areas", "maximized".

extension AppModel {
    func layoutStatus() -> [String: Any] {
        let s = layoutStore
        var b: [String: Any] = ["workspace": s.workspaces?.current ?? ""]
        b["workspaces"] = (s.workspaces?.list ?? []).map(\.id)
        b["locked"] = s.locked
        b["maximized"] = s.maximized ?? ""
        b["areas"] = (s.layout?.root.areas() ?? []).map { a -> [String: Any] in
            ["path": a.path, "tabs": a.area.tabs.map(\.rawValue), "active": a.area.active, "collapsed": a.area.collapsed]
        }
        return b
    }

    func layoutCommand(_ path: String, _ q: [String: String]) -> ControlPort.Reply? {
        let s = layoutStore
        switch path {
        case "/workspace":
            s.adopt()
            if let id = q["id"] {
                guard s.workspaces?.list.contains(where: { $0.id == id }) == true else { return ControlPort.Reply.error(404, "no workspace \(id)") }
                s.select(id)
            } else if let n = q["n"].flatMap(Int.init) {
                guard let list = s.workspaces?.list, list.indices.contains(n - 1) else { return ControlPort.Reply.error(404, "no workspace number \(n)") }
                s.select(index: n - 1)
            } else if let step = q["step"].flatMap(Int.init) {
                s.step(step)
            } else { return ControlPort.Reply.error(400, "workspace needs id=, n= or step=") }
            return nil
        case "/layout":
            s.adopt()
            guard let op = q["op"], let l = s.layout else { return ControlPort.Reply.error(400, "layout needs op=") }
            func p(_ k: String) -> String { q[k] ?? "" }
            let next: PanelLayout?
            switch op {
            case "split":
                guard let ax = LayoutAxis(rawValue: p("axis")), let kind = PanelKind(rawValue: p("kind")), let r = q["ratio"].flatMap(Double.init)
                else { return ControlPort.Reply.error(400, "split needs path= axis=h|v ratio= kind=") }
                next = l.split(p("path"), axis: ax, ratio: r, kind: kind)
            case "join": next = l.join(keep: p("keep"), remove: p("remove"))
            case "swap": next = l.swap(p("a"), p("b"))
            case "moveTab":
                guard let tab = q["tab"].flatMap(Int.init), let index = q["index"].flatMap(Int.init) else { return ControlPort.Reply.error(400, "moveTab needs from= tab= to= index=") }
                next = l.moveTab(from: p("from"), tab: tab, to: p("to"), index: index)
            case "resize":
                guard let r = q["ratio"].flatMap(Double.init) else { return ControlPort.Reply.error(400, "resize needs path= ratio=") }
                next = l.resize(p("path"), ratio: r)
            case "collapse": next = l.setCollapsed(p("path"), ["1", "true", "on"].contains(q["on"]?.lowercased() ?? ""))
            case "close": next = l.close(p("path"))
            case "maximize":
                s.toggleMaximized(q["path"])
                return nil
            default: return ControlPort.Reply.error(400, "unknown layout op \(op)")
            }
            guard let n = next else { return ControlPort.Reply.error(409, "refused: \(op) is not allowed here") }
            if s.locked { return ControlPort.Reply.error(409, "the workspace is locked") }
            s.set(n)
            return nil
        default: return nil
        }
    }
}
