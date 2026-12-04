import XCTest
@testable import SyncPlayer

/// Shows used by the checks. See docs/check-items.md (IDs like S-1 point at its rows).
enum Fixtures {
    static func rect(_ id: String = "k1") -> Cut {
        Cut(id: id, name: "Cut", x: 0.1, y: 0.1, w: 0.5, h: 0.5)
    }

    /// A circle-like outline of `n` corner points inside the unit square of the cut.
    static func roundShape(_ n: Int = 12) -> [CutPoint] {
        (0..<n).map { i in
            let a = 2 * Double.pi * Double(i) / Double(n)
            return CutPoint(0.5 + 0.45 * cos(a), 0.5 + 0.45 * sin(a))
        }
    }

    /// A deep U (a C turned sideways): one 4-sided lattice cannot cover it.
    static func deepU() -> [CutPoint] {
        [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.7, 1.0), (0.7, 0.2), (0.3, 0.2), (0.3, 1.0), (0.0, 1.0)]
            .map { CutPoint($0.0, $0.1) }
    }

    /// A show with 3 movies (one in a folder, one with a Cut), 2 seats, 2 Screens on seat A, folders, loops.
    static func richShow() -> Show {
        var show = Show()
        show.id = "show-1"
        show.footageFolders = [Folder(id: "ff1", name: "Intro")]
        var c1 = Clip(id: "c1", path: "/m/a.mov"); c1.folder = "ff1"
        var c2 = Clip(id: "c2", path: "/m/b.mov")
        var k = rect("k1"); k.shape = roundShape(); c2.cuts = [k]
        let c3 = Clip(id: "c3", path: "/m/c.mov")
        show.clips = [c1, c2, c3]
        var l1 = Layer(clipID: "c1"); l1.id = "l1"; l1.opacity = 0.5
        var l2 = Layer(clipID: "c2"); l2.id = "l2"; l2.cutID = "k1"
        l2.look.corners = [0, 0, 1, 0, 1, 1, 0, 1]
        l2.look.setMeshSize(3); l2.look.mesh = Array(repeating: 0.01, count: l2.look.meshPointCount * 2)
        var o1 = OutputConfig(name: "Screen 1", screen: 0, fullscreen: false, layers: [l1, l2])
        o1.id = "o1"
        o1.layerFolders = [Folder(id: "lf1", name: "Front")]
        o1.layers[1].folder = "lf1"
        o1.blend = EdgeBlend(l: 0.1, r: 0.1, t: 0, b: 0, gamma: 2.0)
        var l3 = Layer(clipID: "c3"); l3.id = "l3"
        var o2 = OutputConfig(name: "Screen 2", screen: 1, layers: [l3]); o2.id = "o2"
        var a = Seat(name: "A", outputs: [o1, o2], audioClip: "c1", audioOn: true, audioVolume: 0.8)
        a.id = "sA"
        var l4 = Layer(clipID: "c3"); l4.id = "l4"
        var o3 = OutputConfig(name: "Screen 1", layers: [l4]); o3.id = "o3"
        var b = Seat(name: "B", outputs: [o3]); b.id = "sB"
        show.seats = [a, b]
        show.seatID = "sA"
        show.loopTogether = true
        show.loopLength = 20
        show.loopClip = "c2"
        return show
    }

    static func decode(_ json: String) throws -> Show {
        try JSONDecoder().decode(Show.self, from: Data(json.utf8))
    }

    /// The rules every show must keep after it is opened or edited. Returns what is broken (empty = fine).
    static func problems(_ s: Show) -> [String] {
        var out: [String] = []
        func dups(_ ids: [String], _ what: String) {
            let d = Dictionary(grouping: ids, by: { $0 }).filter { $0.value.count > 1 }.keys.sorted()
            if !d.isEmpty { out.append("duplicate \(what) id: \(d.joined(separator: ","))") }
        }
        dups(s.clips.map(\.id), "clip")
        dups(s.footageFolders.map(\.id), "footage folder")
        dups(s.seats.map(\.id), "seat")
        dups(s.seats.flatMap(\.outputs).map(\.id), "screen")
        dups(s.seats.flatMap(\.outputs).flatMap(\.layers).map(\.id), "layer")
        dups(s.clips.flatMap { $0.cuts.map(\.id) }, "cut")
        let clipIDs = Set(s.clips.map(\.id))
        let ffIDs = Set(s.footageFolders.map(\.id))
        for c in s.clips {
            if let f = c.folder, !ffIDs.contains(f) { out.append("clip \(c.id) in missing folder \(f)") }
            if c.cuts.count > 1 { out.append("clip \(c.id) has \(c.cuts.count) cuts") }
        }
        if let l = s.loopClip, !clipIDs.contains(l) { out.append("loopClip \(l) is not a clip") }
        for st in s.seats {
            if let a = st.audioClip, !clipIDs.contains(a) { out.append("seat \(st.name) audioClip \(a) missing") }
            for o in st.outputs {
                let lf = Set(o.layerFolders.map(\.id))
                for l in o.layers {
                    if !clipIDs.contains(l.clipID) { out.append("layer \(l.id) shows missing clip \(l.clipID)") }
                    if let f = l.folder, !lf.contains(f) { out.append("layer \(l.id) in missing folder \(f)") }
                    if let k = l.cutID, s.clip(l.clipID)?.cuts.contains(where: { $0.id == k }) != true {
                        out.append("layer \(l.id) shows missing cut \(k)")
                    }
                    if let cut = s.clip(l.clipID)?.cuts.first, l.cutID != cut.id {
                        out.append("layer \(l.id) does not show its movie's cut")
                    }
                    if let c = l.look.corners, c.count != 8 { out.append("layer \(l.id) corners count \(c.count)") }
                    if !l.look.mesh.isEmpty, l.look.mesh.count != l.look.meshPointCount * 2 { out.append("layer \(l.id) mesh size") }
                    if !(0...1).contains(l.opacity) { out.append("layer \(l.id) opacity \(l.opacity)") }
                }
                // The layers of one folder sit together.
                var seen = Set<String>()
                var prev: String? = nil
                for l in o.layers {
                    if let f = l.folder, f != prev, seen.contains(f) { out.append("folder \(f) layers are apart in \(o.name)") }
                    if let f = l.folder { seen.insert(f) }
                    prev = l.folder
                }
            }
        }
        return out
    }
}
