import Foundation

/// Just the parts of a Mac .syncshow (version 3) that stage 2 of the iOS follower uses: clips, the
/// seats, and each seat's first output's layers (order, visible, opacity) and sound. Everything else
/// (warp, crop, mask, edge blend, loop settings) is ignored for now.
struct ShowFile {
    struct Clip { var id: String; var path: String }
    struct Layer { var id = ""; var clipID: String; var visible: Bool; var opacity: Double; var name: String?; var cut: Cut? = nil
                 var look = DisplaySettings(); var mask: String? = nil; var maskInvert = false }
    /// A Slice (docs/protocol.md "Slices"): the rectangle x, y, w, h of the movie (fractions, 0,0 top left) and
    /// its closed paths (fractions of that rectangle). Only closed paths cut; none = the whole rectangle.
    struct Cut: Equatable {
        struct P: Equatable { var x, y: Double; var ox, oy, ix, iy: Double? }
        var x = 0.0, y = 0.0, w = 1.0, h = 1.0
        var paths: [[P]] = []
        var invert = false

        static func parse(_ j: [String: Any]) -> Cut {
            func num(_ k: String, _ d: Double) -> Double { (j[k] as? NSNumber)?.doubleValue ?? d }
            func pts(_ a: Any?) -> [P] {
                ((a as? [[String: Any]]) ?? []).compactMap { p in
                    guard let x = (p["x"] as? NSNumber)?.doubleValue, let y = (p["y"] as? NSNumber)?.doubleValue else { return nil }
                    func o(_ k: String) -> Double? { (p[k] as? NSNumber)?.doubleValue }
                    return P(x: x, y: y, ox: o("ox"), oy: o("oy"), ix: o("ix"), iy: o("iy"))
                }
            }
            var c = Cut()
            c.x = min(max(num("x", 0), 0), 1); c.y = min(max(num("y", 0), 0), 1)
            c.w = min(max(num("w", 1), 0.001), 1 - c.x); c.h = min(max(num("h", 1), 0.001), 1 - c.y)
            c.invert = (j["invert"] as? Bool) ?? false
            let first = pts(j["shape"])
            if (j["open"] as? Bool) != true, first.count >= 3 { c.paths.append(first) }
            for p in (j["paths"] as? [[String: Any]]) ?? [] where (p["open"] as? Bool) != true {
                let q = pts(p["points"]); if q.count >= 3 { c.paths.append(q) }
            }
            return c
        }
    }
    /// The Screen's edge blend (fractions of each side, and the gamma).
    struct Blend: Equatable { var l = 0.0, r = 0.0, t = 0.0, b = 0.0, gamma = 2.2
        var isOn: Bool { l + r + t + b > 0 } }
    struct Output { var id: String; var name: String; var layers: [Layer]; var blend = Blend() }
    struct Seat { var id: String; var name: String; var outputs: [Output]; var audioClip: String?; var audioOn: Bool? }
    var id: String
    /// The .syncshow file itself (handed out as it is, paths cut to names, when this device is the master).
    var url: URL
    var folder: URL
    var title: String
    var clips: [Clip]
    var seats: [Seat]

    func clipURL(_ id: String) -> URL? {
        guard let c = clips.first(where: { $0.id == id }) else { return nil }
        let fm = FileManager.default
        let name = (c.path as NSString).lastPathComponent
        // Paths of a Collect Files folder are relative; others are Mac paths: look next to the show.
        var cands: [URL] = []
        if !c.path.hasPrefix("/") { cands.append(folder.appendingPathComponent(c.path)) }
        cands += [folder.appendingPathComponent(name), folder.appendingPathComponent("movies").appendingPathComponent(name)]
        if let f = ShowFile.footageDir { cands.append(f.appendingPathComponent(name)) }
        return cands.first { fm.fileExists(atPath: $0.path) }
    }

    /// An image of the show (a mask) by its file name: next to the show, in its folders, or in Documents/footage.
    func assetURL(_ path: String) -> URL? {
        let name = (path as NSString).lastPathComponent
        let fm = FileManager.default
        var cands = [folder.appendingPathComponent(name), folder.appendingPathComponent("masks").appendingPathComponent(name),
                     folder.appendingPathComponent("movies").appendingPathComponent(name)]
        if let f = ShowFile.footageDir { cands.append(f.appendingPathComponent(name)) }
        return cands.first { fm.fileExists(atPath: $0.path) }
    }

    /// Where movies fetched from the master go (Documents/footage), when the device does not have them.
    static var footageDir: URL? {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first?.appendingPathComponent("footage", isDirectory: true)
    }

    /// The local file for each movie of the show, for fetching from the master: where it is now, else Documents/footage.
    func footageWants() -> [FootageFetcher.Want] {
        clips.compactMap { c in
            let name = (c.path as NSString).lastPathComponent
            guard !name.isEmpty, let to = clipURL(c.id) ?? ShowFile.footageDir?.appendingPathComponent(name) else { return nil }
            return FootageFetcher.Want(name: name, path: to.path)
        }
    }

    static func read(_ url: URL) -> ShowFile? {
        guard let d = try? Data(contentsOf: url),
              let j = try? JSONSerialization.jsonObject(with: d) as? [String: Any],
              let clipsJ = j["clips"] as? [[String: Any]] else { return nil }
        // Older files keep Slices on the movie (clips[].cuts) and name them from the layer (cutID).
        var oldCuts: [String: Cut] = [:]
        for c in clipsJ { for k in (c["cuts"] as? [[String: Any]]) ?? [] { if let id = k["id"] as? String { oldCuts[id] = Cut.parse(k) } } }
        let clips = clipsJ.compactMap { c -> Clip? in
            guard let id = c["id"] as? String, let p = c["path"] as? String else { return nil }
            return Clip(id: id, path: p)
        }
        var seats: [Seat] = []
        for (k, s) in ((j["seats"] as? [[String: Any]]) ?? []).enumerated() {
            let outs = ((s["outputs"] as? [[String: Any]]) ?? []).map { o -> Output in
                let layers = ((o["layers"] as? [[String: Any]]) ?? []).compactMap { l -> Layer? in
                    guard let cid = l["clipID"] as? String else { return nil }
                    let cut = (l["cut"] as? [String: Any]).map(Cut.parse) ?? (l["cutID"] as? String).flatMap { oldCuts[$0] }
                    var look = DisplaySettings()
                    if let lj = l["look"], JSONSerialization.isValidJSONObject(lj),
                       let d = try? JSONSerialization.data(withJSONObject: lj),
                       let v = try? JSONDecoder().decode(DisplaySettings.self, from: d) { look = v }
                    return Layer(id: (l["id"] as? String) ?? "", clipID: cid, visible: (l["visible"] as? Bool) ?? true,
                                 opacity: (l["opacity"] as? Double) ?? 1, name: l["name"] as? String, cut: cut,
                                 look: look, mask: l["mask"] as? String, maskInvert: (l["maskInvert"] as? Bool) ?? false)
                }
                var blend = Blend()
                if let b = o["blend"] as? [String: Any] {
                    func n(_ k: String, _ d: Double) -> Double { (b[k] as? NSNumber)?.doubleValue ?? d }
                    blend = Blend(l: n("l", 0), r: n("r", 0), t: n("t", 0), b: n("b", 0), gamma: min(4, max(0.5, n("gamma", 2.2))))
                }
                return Output(id: (o["id"] as? String) ?? "", name: (o["name"] as? String) ?? "Screen", layers: layers, blend: blend)
            }
            seats.append(Seat(id: (s["id"] as? String) ?? "seat\(k)", name: (s["name"] as? String) ?? "A",
                              outputs: outs, audioClip: s["audioClip"] as? String, audioOn: s["audioOn"] as? Bool))
        }
        if seats.isEmpty { return nil }
        return ShowFile(id: (j["id"] as? String) ?? url.path, url: url, folder: url.deletingLastPathComponent(),
                        title: url.deletingPathExtension().lastPathComponent, clips: clips, seats: seats)
    }

    /// Shows found in Documents (a .syncshow there, or in a folder one level down, e.g. Documents/shows/<name>/).
    static func scanDocuments() -> [URL] {
        let fm = FileManager.default
        guard let docs = fm.urls(for: .documentDirectory, in: .userDomainMask).first else { return [] }
        var out: [URL] = []
        func look(_ dir: URL, depth: Int) {
            for u in (try? fm.contentsOfDirectory(at: dir, includingPropertiesForKeys: [.isDirectoryKey])) ?? [] {
                if u.pathExtension == "syncshow" { out.append(u) }
                else if depth > 0, (try? u.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) == true { look(u, depth: depth - 1) }
            }
        }
        look(docs, depth: 2)
        return out.sorted { $0.path < $1.path }
    }
}
