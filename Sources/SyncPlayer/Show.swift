import Foundation
import UniformTypeIdentifiers

/// A movie file used by the show. All clips play on one shared timeline (same schedule);
/// each loops by its own length.
/// A folder in the Footage or the Layers list (Akira 2026-12-04). Footage and Layers folders are
/// separate: they are not linked. One level only (no folder inside a folder).
struct Folder: Codable, Equatable, Identifiable {
    var id = UUID().uuidString
    var name: String
    /// Shown open (its items listed) or closed.
    var open = true
}

struct Clip: Codable, Equatable, Identifiable {
    var id: String
    var path: String
    /// The Footage folder this movie is in (nil = not in a folder).
    var folder: String?
    /// Legacy: older shows kept a movie's Cut here. Read only: opening a show moves every Cut onto the layer
    /// that showed it (Show.migrateCutsToLayers) and this is empty afterwards; it is never written.
    var cuts: [Cut] = []
    var name: String { (path as NSString).lastPathComponent }

    init(id: String, path: String, cuts: [Cut] = []) {
        self.id = id; self.path = path; self.cuts = cuts
    }

    enum CodingKeys: String, CodingKey { case id, path, cuts, folder }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        path = try c.decode(String.self, forKey: .path)
        folder = try c.decodeIfPresent(String.self, forKey: .folder)
        cuts = try c.decodeIfPresent([Cut].self, forKey: .cuts) ?? []
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(path, forKey: .path)
        // `cuts` is not written any more: a Cut belongs to its layer (Akira 2026-12-05).
        try c.encodeIfPresent(folder, forKey: .folder)
    }
}

/// One picture on an output: which clip, and how it is placed (transform, crop, blend, warp).
/// Layers of an output are drawn in array order: the first is at the back.
struct Layer: Codable, Equatable, Identifiable {
    var id = UUID().uuidString
    var clipID: String
    var visible = true
    var opacity = 1.0
    var look = DisplaySettings()
    /// Mask image (path): white shows the picture, black hides it, grey fades. It covers the
    /// whole movie frame (before cropping) and moves with the layer. nil = no mask.
    var mask: String?
    /// Swap white and black of the mask.
    var maskInvert = false
    /// The layer's own name (nil = shown by its movie's name).
    var name: String?
    /// Shows only this part of the movie (nil = the whole movie). The Cut belongs to the layer, like its position
    /// and corners: deleting the layer deletes it, a layer added from Footage starts without one (Akira 2026-12-05).
    var cut: Cut?
    /// Only while reading an older file: the id of the Cut in `Clip.cuts` this layer showed. Never written.
    var legacyCutID: String?
    var cutID: String? { cut?.id }
    /// The Layers folder (of its Screen) this layer is in (nil = not in a folder).
    var folder: String?
    /// Locked in the Preview: it cannot be picked there, moved or deleted (the Layers list still picks it and Properties show it).
    /// nil = not locked; written only when locked, so older files and versions are unaffected (Akira 2026-12-07).
    var locked: Bool?
    var isLocked: Bool { locked == true }

    init(clipID: String, look: DisplaySettings = DisplaySettings()) {
        self.clipID = clipID
        self.look = look
    }

    enum CodingKeys: String, CodingKey { case id, clipID, visible, opacity, look, mask, maskInvert, name, cut, folder, locked }
    private enum LegacyKeys: String, CodingKey { case cutID }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        clipID = try c.decode(String.self, forKey: .clipID)
        cut = try c.decodeIfPresent(Cut.self, forKey: .cut)
        legacyCutID = try decoder.container(keyedBy: LegacyKeys.self).decodeIfPresent(String.self, forKey: .cutID)
        visible = try c.decodeIfPresent(Bool.self, forKey: .visible) ?? true
        opacity = try c.decodeIfPresent(Double.self, forKey: .opacity) ?? 1
        look = try c.decodeIfPresent(DisplaySettings.self, forKey: .look) ?? DisplaySettings()
        mask = try c.decodeIfPresent(String.self, forKey: .mask)
        maskInvert = try c.decodeIfPresent(Bool.self, forKey: .maskInvert) ?? false
        name = try c.decodeIfPresent(String.self, forKey: .name)
        folder = try c.decodeIfPresent(String.self, forKey: .folder)
        locked = try c.decodeIfPresent(Bool.self, forKey: .locked)
    }
}

/// Edge blend of a Screen: its edges fade to black where two projectors overlap (fraction of the
/// Screen's width / height) and the gamma of that fade. It belongs to the Screen, not to a layer
/// (Akira 2026-11-26), and applies to every layer drawn on it.
struct EdgeBlend: Codable, Equatable {
    var l = 0.0, r = 0.0, t = 0.0, b = 0.0
    var gamma = 2.2

    init(l: Double = 0, r: Double = 0, t: Double = 0, b: Double = 0, gamma: Double = 2.2) {
        self.l = l; self.r = r; self.t = t; self.b = b; self.gamma = gamma
    }
    /// A missing value reads as its default (a file edited by hand still opens; check 63 L3).
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        l = try c.decodeIfPresent(Double.self, forKey: .l) ?? 0
        r = try c.decodeIfPresent(Double.self, forKey: .r) ?? 0
        t = try c.decodeIfPresent(Double.self, forKey: .t) ?? 0
        b = try c.decodeIfPresent(Double.self, forKey: .b) ?? 0
        gamma = try c.decodeIfPresent(Double.self, forKey: .gamma) ?? 2.2
    }
}

/// One output window (a Screen): the display or projector it goes to and the layers drawn on it.
struct OutputConfig: Codable, Equatable, Identifiable {
    var id = UUID().uuidString
    var name: String
    var screen = 0
    var fullscreen = false
    /// The Screen's window is hidden (the eye in the Screens list); the Screen, its Layers and playback stay (Akira 2026-12-07).
    var hidden = false
    var layers: [Layer] = []
    /// The Layers folders of this Screen (a layer's `folder` is one of these ids). Separate from the
    /// Footage folders. The layers of a folder always sit together in the stack.
    var layerFolders: [Folder] = []
    var blend = EdgeBlend()

    init(name: String, screen: Int = 0, fullscreen: Bool = false, layers: [Layer] = []) {
        self.name = name
        self.screen = screen
        self.fullscreen = fullscreen
        self.layers = layers
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? "Screen"
        // The default names of 0.3.4 and before ("出力 2", "Output 2", "出力", "練習の出力") read as
        // Screen (Akira 2026-11-26: one word, Screen). Only files of those versions (no "blend" key
        // on the Screen yet), so a name typed in this version stays as typed.
        if !c.contains(.blend) {
            for old in ["出力 ", "Output "] where name.hasPrefix(old) && Int(name.dropFirst(old.count)) != nil {
                name = "Screen " + name.dropFirst(old.count)
            }
            if name == "出力" || name == "Output" { name = "Screen" }
            if name == "練習の出力" { name = "練習の Screen" }
        }
        screen = try c.decodeIfPresent(Int.self, forKey: .screen) ?? 0
        fullscreen = try c.decodeIfPresent(Bool.self, forKey: .fullscreen) ?? false
        hidden = try c.decodeIfPresent(Bool.self, forKey: .hidden) ?? false
        layers = try c.decodeIfPresent([Layer].self, forKey: .layers) ?? []
        layerFolders = try c.decodeIfPresent([Folder].self, forKey: .layerFolders) ?? []
        let fids = Set(layerFolders.map(\.id))
        for i in layers.indices { if let f = layers[i].folder, !fids.contains(f) { layers[i].folder = nil } }
        regroupLayers()
        if let b = try c.decodeIfPresent(EdgeBlend.self, forKey: .blend) {
            blend = b
        } else {
            // 0.3.4 and before kept the edge blend on each layer: the Screen takes the widest of each side.
            let looks = layers.map(\.look)
            blend.l = looks.map(\.blendL).max() ?? 0
            blend.r = looks.map(\.blendR).max() ?? 0
            blend.t = looks.map(\.blendT).max() ?? 0
            blend.b = looks.map(\.blendB).max() ?? 0
            if let g = looks.first(where: { $0.blendL + $0.blendR + $0.blendT + $0.blendB > 0 })?.blendGamma { blend.gamma = g }
        }
        blend.gamma = min(4, max(0.5, blend.gamma))
    }
}

extension OutputConfig {
    /// Keeps the layers of each folder together in the stack: a folder's layers sit where its
    /// frontmost one is, in their own order; the others do not move.
    mutating func regroupLayers() {
        guard !layerFolders.isEmpty, layers.contains(where: { $0.folder != nil }) else { return }
        var out: [Layer] = []
        var done = Set<String>()
        for l in layers.reversed() {   // front first
            guard let f = l.folder else { out.append(l); continue }
            if done.insert(f).inserted { out += layers.reversed().filter { $0.folder == f } }
        }
        let regrouped = Array(out.reversed())
        if regrouped.map(\.id) != layers.map(\.id) { layers = regrouped }
    }
}

/// One place in the exhibition: a Mac and the projectors / displays it drives. Each seat has its
/// own outputs (and their layers) and its own sound. Every Mac opens the same show file and
/// remembers which seat it is.
struct Seat: Codable, Equatable, Identifiable {
    var id = UUID().uuidString
    var name: String
    /// The follower's theme colour: an index into UIColors.labels (After Effects' label colours); nil = Green. Added 0.4.4.
    var color: Int?
    var outputs: [OutputConfig] = []
    /// The clip whose sound this seat plays (nil = the first clip it uses).
    var audioClip: String?
    /// This seat plays sound (nil = not set: only a Mac started as master).
    var audioOn: Bool?
    /// Sound volume of this seat, 0...1 (nil = 1, full). Added 0.4.0; older versions ignore it.
    var audioVolume: Double?
    /// Where this seat's sound goes: the unique ID of an audio output device on the machine (nil =
    /// the system's default output). Names are per machine; a machine without that device uses its default.
    var audioDevice: String?
    /// The sounds this seat plays, one row per movie, each with its own volume, output and mute (added 0.4.2).
    /// nil = not set: the single sound above. Once set, the first row is also written to audioClip /
    /// audioVolume / audioDevice so older versions still play it. A row whose movie is on none of the seat's layers is not played.
    var sounds: [SeatSound]?

    init(name: String, outputs: [OutputConfig] = [], audioClip: String? = nil, audioOn: Bool? = nil,
         audioVolume: Double? = nil, audioDevice: String? = nil) {
        self.name = name
        self.outputs = outputs
        self.audioClip = audioClip
        self.audioOn = audioOn
        self.audioVolume = audioVolume
        self.audioDevice = audioDevice
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? "A"
        outputs = try c.decodeIfPresent([OutputConfig].self, forKey: .outputs) ?? []
        audioClip = try c.decodeIfPresent(String.self, forKey: .audioClip)
        audioOn = try c.decodeIfPresent(Bool.self, forKey: .audioOn)
        audioVolume = (try c.decodeIfPresent(Double.self, forKey: .audioVolume)).map { min(1, max(0, $0)) }
        audioDevice = try c.decodeIfPresent(String.self, forKey: .audioDevice)
        sounds = (try c.decodeIfPresent([SeatSound].self, forKey: .sounds)).map(SeatSound.cleaned)
    }
}

/// One sound a seat plays: a movie's sound with its own volume (0...1, nil = 1), output device (the
/// CoreAudio unique ID on the machine, nil = the system's default) and mute.
struct SeatSound: Codable, Equatable, Identifiable {
    var clip: String
    /// Volume, and the output device, of the left channel (of both channels while volumeR / deviceR are nil).
    var volume: Double?
    var device: String?
    var muted: Bool?
    /// The right channel's own volume and output device (added 0.5.5; Akira 2026-12-09). nil = the same as the left.
    /// An older version does not know them and plays both channels with `volume` / `device`.
    var volumeR: Double?
    var deviceR: String?
    var id: String { clip }
    /// deviceR for "the system's output" when the left has a device of its own (nil would mean "same as the left").
    /// No Mac has a device with this ID, so it resolves to the default output.
    static let systemOutput = "system-default"
    var level: Double { volume ?? 1 }
    /// The right channel's volume (the left's when it has none of its own).
    var levelR: Double { volumeR ?? level }
    /// The right channel has its own volume (the L / R link is open).
    var splitVolume: Bool { volumeR != nil }

    init(clip: String, volume: Double? = nil, device: String? = nil, muted: Bool? = nil, volumeR: Double? = nil, deviceR: String? = nil) {
        self.clip = clip; self.volume = volume; self.device = device; self.muted = muted
        self.volumeR = volumeR; self.deviceR = deviceR
    }

    /// A saved list made safe: no empty movie ids, one row per movie (the first wins), volumes inside 0...1.
    static func cleaned(_ list: [SeatSound]) -> [SeatSound] {
        var seen = Set<String>(), out: [SeatSound] = []
        for var s in list where !s.clip.isEmpty && seen.insert(s.clip).inserted {
            s.volume = s.volume.map { min(1, max(0, $0)) }
            s.volumeR = s.volumeR.map { min(1, max(0, $0)) }
            if s.device?.isEmpty == true { s.device = nil }
            if s.deviceR?.isEmpty == true { s.deviceR = nil }
            if s.muted == false { s.muted = nil }
            out.append(s)
        }
        return out
    }
}

/// The whole exhibition: the clips (shared by all seats), the seats with their outputs and layers,
/// and the loop. Saved as one .syncshow file (JSON) that every Mac opens.
/// outputs / audioClip / audioOn are those of the seat this Mac is (seatID, kept per Mac, not in the file).
struct Show: Codable, Equatable {
    /// 3 since 0.3.5: position / scale / rotation move the whole layer (before: the picture inside it).
    var version = 3
    /// Layers of this Mac's seat that moved, scaled or turned their picture in a file of version 2 or
    /// older: they look different since 0.3.5 (check 63 M2). 0 for a file of this version.
    var oldTransforms: Int {
        guard version < 3 else { return 0 }
        let d = DisplaySettings()
        return outputs.flatMap(\.layers).filter {
            $0.look.posX != d.posX || $0.look.posY != d.posY || $0.look.scale != d.scale || $0.look.rotation != d.rotation
        }.count
    }
    /// Identifies the exhibition, so each Mac can remember its seat in it (also after copying the file).
    var id = UUID().uuidString
    var clips: [Clip] = []
    /// Footage folders (a clip's `folder` is one of these ids).
    var footageFolders: [Folder] = []
    var seats: [Seat] = [Seat(name: "A")]
    /// The seat this Mac is (not saved in the file).
    var seatID = ""
    /// Loop all clips on all Macs together (a shorter clip holds its last frame). Used on the master.
    var loopTogether = true
    /// Loop length in seconds when looping together; 0 = the longest clip on any Mac.
    var loopLength = 0.0
    /// The clip the loop length follows (nil = the typed length, or the longest clip when 0).
    /// loopLength holds that clip's length too, so older versions and followers loop the same.
    var loopClip: String? = nil

    var seatIndex: Int {
        seats.firstIndex(where: { $0.id == seatID }) ?? 0
    }
    var seat: Seat { seats.isEmpty ? Seat(name: "A") : seats[seatIndex] }

    /// This Mac's outputs (those of its seat).
    var outputs: [OutputConfig] {
        get { seat.outputs }
        set { ensureSeat(); seats[seatIndex].outputs = newValue }
    }
    /// The clip whose sound is played on this Mac (nil = the first clip its seat uses).
    var audioClip: String? {
        get { seat.audioClip }
        set { ensureSeat(); seats[seatIndex].audioClip = newValue }
    }
    /// This Mac plays sound (nil = not set: only a Mac started with --master).
    var audioOn: Bool? {
        get { seat.audioOn }
        set { ensureSeat(); seats[seatIndex].audioOn = newValue }
    }
    /// This Mac's sound volume (0...1, nil = full).
    var audioVolume: Double? {
        get { seat.audioVolume }
        set { ensureSeat(); seats[seatIndex].audioVolume = newValue }
    }
    /// This Mac's sound output device (unique ID; nil = the system's default).
    var audioDevice: String? {
        get { seat.audioDevice }
        set { ensureSeat(); seats[seatIndex].audioDevice = newValue }
    }
    private mutating func ensureSeat() { if seats.isEmpty { seats = [Seat(name: "A")]; seatID = seats[0].id } }

    /// The sound clip actually played for a seat: its chosen clip while a layer of the seat uses it, else the first
    /// clip on its layers, else none (sound comes only from what is on a layer, Akira 2026-12-05).
    static func soundClip(of seat: Seat) -> String? {
        let ids = layerClipIDs(of: seat)
        if let a = seat.audioClip, ids.contains(a) { return a }
        return ids.first
    }
    /// The sounds a seat plays: its list, limited to movies on its layers; before a list was set, the one chosen sound.
    static func sounds(of seat: Seat) -> [SeatSound] {
        guard let list = seat.sounds else {
            guard let c = soundClip(of: seat) else { return [] }
            return [SeatSound(clip: c, volume: seat.audioVolume, device: seat.audioDevice)]
        }
        let ids = Set(layerClipIDs(of: seat))
        return list.filter { ids.contains($0.clip) }
    }
    /// Sound only comes from Layers (Akira 2026-12-07): adding a Layer adds its movie's sound (OFF at first), and a movie
    /// that no Layer of the seat shows any more loses its sound row. `old` is the show before the change. Seats
    /// are matched by id; a seat whose Layers did not change is left alone (a show opened or undone is applied
    /// with the flag set by the caller and never reaches here). Returns true when a seat's sounds changed.
    mutating func syncSoundsToLayers(from old: Show) -> Bool {
        guard seats.map(\.id) == old.seats.map(\.id) else { return false }
        var changed = false
        for i in seats.indices {
            let now = Show.layerClipIDs(of: seats[i])
            let before = Set(Show.layerClipIDs(of: old.seats[i]))
            let added = now.filter { !before.contains($0) }
            let gone = before.filter { !now.contains($0) }
            if added.isEmpty && gone.isEmpty { continue }
            var list = Show.sounds(of: old.seats[i])      // the old seat's own list (an older show's single sound too)
            list.removeAll { gone.contains($0.clip) || !now.contains($0.clip) }
            for c in added where !list.contains(where: { $0.clip == c }) { list.append(SeatSound(clip: c, muted: true)) }   // OFF at first (Akira 2026-12-07): not every Layer sounds at once
            list = SeatSound.cleaned(list)
            if seats[i].sounds != list {
                seats[i].sounds = list
                seats[i].audioClip = list.first?.clip
                seats[i].audioVolume = list.first?.volume
                seats[i].audioDevice = list.first?.device
                changed = true
            }
        }
        return changed
    }

    /// Clips on a seat's layers, in order, without repeats.
    static func layerClipIDs(of seat: Seat) -> [String] {
        var out: [String] = []
        for id in seat.outputs.flatMap({ $0.layers.map(\.clipID) }) where !out.contains(id) { out.append(id) }
        return out
    }

    /// The clips this Mac plays: those on its seat's layers and its sound clip (the first clip when
    /// the seat uses none yet, so there is still a length and a clock to follow).
    var seatClips: [Clip] {
        var used = Set(outputs.flatMap { $0.layers.map(\.clipID) })
        if let a = audioClip { used.insert(a) }
        let c = clips.filter { used.contains($0.id) }
        return c.isEmpty ? Array(clips.prefix(1)) : c
    }

    init(clips: [Clip] = [], outputs: [OutputConfig] = [], audioClip: String? = nil) {
        self.clips = clips
        self.seats = [Seat(name: "A", outputs: outputs, audioClip: audioClip)]
        self.seatID = seats[0].id
    }

    enum CodingKeys: String, CodingKey {
        case version, id, clips, footageFolders, seats, loopTogether, loopLength, loopClip
        case outputs, audioClip, audioOn   // this seat's, also written so older versions can open the file
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        version = try c.decodeIfPresent(Int.self, forKey: .version) ?? 1
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        clips = try c.decode([Clip].self, forKey: .clips)          // required: tells a show from an old preset
        footageFolders = try c.decodeIfPresent([Folder].self, forKey: .footageFolders) ?? []
        // A clip in a folder that is gone (hand-edited file) is not in a folder.
        let fids = Set(footageFolders.map(\.id))
        for i in clips.indices { if let f = clips[i].folder, !fids.contains(f) { clips[i].folder = nil } }
        if let ss = try c.decodeIfPresent([Seat].self, forKey: .seats), !ss.isEmpty {
            seats = ss
        } else {
            // A show from before seats: one seat with its outputs and sound.
            let outs = try c.decode([OutputConfig].self, forKey: .outputs)
            seats = [Seat(name: "A", outputs: outs,
                          audioClip: try c.decodeIfPresent(String.self, forKey: .audioClip),
                          audioOn: try c.decodeIfPresent(Bool.self, forKey: .audioOn))]
        }
        // Two seats with the same id (hand-edited file) would be one seat: give the later one a new id.
        var seen = Set<String>()
        for i in seats.indices { if !seen.insert(seats[i].id).inserted { seats[i].id = UUID().uuidString } }
        // The same for Screens and layers (a hand-edited file or an old duplicate): selection and drag go by id.
        var seenOutputs = Set<String>(), seenLayers = Set<String>()
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                if !seenOutputs.insert(seats[k].outputs[o].id).inserted { seats[k].outputs[o].id = UUID().uuidString }
                for l in seats[k].outputs[o].layers.indices
                where !seenLayers.insert(seats[k].outputs[o].layers[l].id).inserted {
                    seats[k].outputs[o].layers[l].id = UUID().uuidString
                }
            }
        }
        seatID = seats[0].id
        loopTogether = try c.decodeIfPresent(Bool.self, forKey: .loopTogether) ?? true
        loopLength = max(0, try c.decodeIfPresent(Double.self, forKey: .loopLength) ?? 0)
        if loopLength > 0 && loopLength < Show.minLoop { loopLength = Show.minLoop }
        loopClip = try c.decodeIfPresent(String.self, forKey: .loopClip)
        if let l = loopClip, !clips.contains(where: { $0.id == l }) { loopClip = nil }
        migrateCutsToLayers()
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(3, forKey: .version)
        try c.encode(id, forKey: .id)
        try c.encode(clips, forKey: .clips)
        if !footageFolders.isEmpty { try c.encode(footageFolders, forKey: .footageFolders) }
        try c.encode(seats, forKey: .seats)
        try c.encode(loopTogether, forKey: .loopTogether)
        try c.encode(loopLength, forKey: .loopLength)
        try c.encodeIfPresent(loopClip, forKey: .loopClip)
        try c.encode(outputs, forKey: .outputs)
        try c.encodeIfPresent(audioClip, forKey: .audioClip)
        try c.encodeIfPresent(audioOn, forKey: .audioOn)
    }

    /// The same exhibition as saved in the file (this Mac's seat choice left out), for comparing.
    var fileContent: Show { var s = self; s.seatID = ""; return s }

    /// A name for a new seat: the next free letter (A, B, C …), then numbers.
    func newSeatName() -> String {
        let names = Set(seats.map(\.name))
        for u in 65...90 {
            let n = String(Character(UnicodeScalar(UInt8(u))))
            if !names.contains(n) { return n }
        }
        var k = seats.count + 1
        while names.contains("\(k)") { k += 1 }
        return "\(k)"
    }

    func clip(_ id: String) -> Clip? { clips.first { $0.id == id } }

    /// The Cut a layer shows (nil = the whole movie, or the Cut is gone).
    func cut(of l: Layer) -> Cut? {
        l.cut
    }

    /// Show another movie on a layer. Only the source changes: position, scale, corners, mesh, opacity and the
    /// layer's own Cut all stay (Akira 2026-12-05: the Cut is a property of the layer). Returns false when the
    /// layer or the movie is not there.
    @discardableResult
    mutating func replaceLayerClip(_ layerID: String, with clipID: String) -> Bool {
        guard clips.contains(where: { $0.id == clipID }) else { return false }
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                guard let l = seats[k].outputs[o].layers.firstIndex(where: { $0.id == layerID }) else { continue }
                seats[k].outputs[o].layers[l].clipID = clipID
                return true
            }
        }
        return false
    }

    /// Where a layer is (seat, screen, layer index), whichever seat it is in.
    func layerPosition(_ layerID: String) -> (k: Int, o: Int, l: Int)? {
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                if let l = seats[k].outputs[o].layers.firstIndex(where: { $0.id == layerID }) { return (k, o, l) }
            }
        }
        return nil
    }

    /// Where the layer that owns the Cut with this id is.
    func layerPosition(cutID: String) -> (k: Int, o: Int, l: Int)? {
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                if let l = seats[k].outputs[o].layers.firstIndex(where: { $0.cut?.id == cutID }) { return (k, o, l) }
            }
        }
        return nil
    }

    /// An id no layer's Cut has (every Cut has its own, so the editor can find its layer by it).
    func newCutID() -> String {
        let taken = Set(seats.flatMap(\.outputs).flatMap(\.layers).compactMap { $0.cut?.id })
        var n = 1
        while taken.contains("k\(n)") { n += 1 }
        return "k\(n)"
    }

    /// Opening an older show: a Cut used to belong to its movie (`Clip.cuts`, a layer pointing at it by id). Now it
    /// belongs to the layer: every layer that showed a Cut gets its own copy (a movie's layers become independent),
    /// the movies' lists are emptied, and nothing looks different. Layers that showed the whole movie stay so.
    mutating func migrateCutsToLayers() {
        var used = Set(seats.flatMap(\.outputs).flatMap(\.layers).compactMap { $0.cut?.id })
        var seenInline = Set<String>()
        var n = 1
        func fresh() -> String { while used.contains("k\(n)") { n += 1 }; used.insert("k\(n)"); return "k\(n)" }
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                for l in seats[k].outputs[o].layers.indices {
                    let layer = seats[k].outputs[o].layers[l]
                    defer { seats[k].outputs[o].layers[l].legacyCutID = nil }
                    if var cut = layer.cut {
                        if !seenInline.insert(cut.id).inserted {
                            cut.id = fresh()
                            seats[k].outputs[o].layers[l].cut = cut
                        }
                        continue
                    }
                    guard let key = layer.legacyCutID,
                          var cut = clip(layer.clipID)?.cuts.first(where: { $0.id == key }) else { continue }
                    cut.id = fresh()
                    seats[k].outputs[o].layers[l].cut = cut
                }
            }
        }
        for i in clips.indices { clips[i].cuts = [] }
    }

    /// The Footage entry for a file: one entry per file (Akira 2026-12-05). The entry is reused;
    /// a new one is made only when the file is not there yet (a Cut belongs to its layer, never to the entry).
    mutating func clipReusing(path: String) -> String {
        let k = Show.fileKey(path)
        if let c = clips.first(where: { Show.fileKey($0.path) == k }) { return c.id }
        let c = Clip(id: newClipID(), path: path)
        clips.append(c)
        return c.id
    }

    /// What makes two paths "the same movie": the real path (./, .., symlinks and Unicode forms resolved); a file
    /// that exists is also the same as another of the same name and size (a copy of it). Cached: it runs on every change.
    private static var keyCache: [String: String] = [:]
    static func fileKey(_ path: String) -> String {
        if let k = keyCache[path] { return k }
        let url = URL(fileURLWithPath: path).standardizedFileURL.resolvingSymlinksInPath()
        var key = url.path.precomposedStringWithCanonicalMapping
        if let size = (try? FileManager.default.attributesOfItem(atPath: url.path))?[.size] as? NSNumber {
            key = "\(size)|" + url.lastPathComponent.precomposedStringWithCanonicalMapping
        }
        if keyCache.count > 2000 { keyCache = [:] }
        keyCache[path] = key
        return key
    }

    /// Opening a show that has the same file twice in Footage: entries with the same path become one (layers,
    /// the audio and the loop clip follow). A Cut belongs to its layer, so nothing is lost.
    /// Returns true when something was merged.
    @discardableResult
    mutating func mergeDuplicateClips() -> Bool {
        var keep: [String: String] = [:]   // path -> id kept
        var remap: [String: String] = [:]
        var firstIDs = Set<String>()
        var keptClips: [Clip] = []
        for c in clips {
            // References to a repeated id resolve to its first entry, as in clip(_:).
            let firstID = firstIDs.insert(c.id).inserted
            let key = Show.fileKey(c.path)
            if let keptID = keep[key] {
                if firstID && c.id != keptID { remap[c.id] = keptID }
            } else {
                keep[key] = c.id
                keptClips.append(c)
            }
        }
        guard keptClips.count < clips.count else { return false }
        clips = keptClips
        for k in seats.indices {
            if let a = seats[k].audioClip, let n = remap[a] { seats[k].audioClip = n }
            for o in seats[k].outputs.indices {
                for l in seats[k].outputs[o].layers.indices {
                    if let n = remap[seats[k].outputs[o].layers[l].clipID] { seats[k].outputs[o].layers[l].clipID = n }
                }
            }
        }
        if let l = loopClip, let n = remap[l] { loopClip = n }
        return true
    }

    /// Movie names, as the master announces them (followers warn when theirs differ).
    /// Kept under ~400 bytes so the announcement fits one packet; long lists become a count,
    /// the start of the names and a short hash (the same on every Mac with the same clips).
    var fileLabel: String {
        // In name order, so sorting Footage on one Mac doesn't look like another show (check 67 M2).
        let full = clips.map(\.name).sorted().joined(separator: " + ").precomposedStringWithCanonicalMapping
        guard full.utf8.count > 400 else { return full }
        var h: UInt32 = 2_166_136_261
        for b in full.utf8 { h = (h ^ UInt32(b)) &* 16_777_619 }
        return "\(clips.count) 本（\(String(full.prefix(60)))… #\(String(h, radix: 16))）"
    }

    /// Shortest fixed loop length (s); shorter ones would keep restarting.
    static let minLoop = Master.minLoop

    func newClipID() -> String {
        var n = clips.count + 1
        while clips.contains(where: { $0.id == "c\(n)" }) { n += 1 }
        return "c\(n)"
    }

    /// Place the given layers of an output in a grid (front layer top-left), each filling its cell.
    static func gridCorners(count n: Int) -> [[Double]] {
        guard n > 0 else { return [] }
        let cols = Int(ceil(sqrt(Double(n))))
        let rows = Int(ceil(Double(n) / Double(cols)))
        return (0..<n).map { k in
            let c = k % cols, r = k / cols
            let x0 = Double(c) / Double(cols), x1 = Double(c + 1) / Double(cols)
            let yT = 1 - Double(r) / Double(rows), yB = 1 - Double(r + 1) / Double(rows)
            return [x0, yB, x1, yB, x1, yT, x0, yT]
        }
    }

    /// A new show: these movies, one output, one layer per movie (in a grid when more than one).
    static func make(paths: [String], look: DisplaySettings = DisplaySettings()) -> Show {
        var show = Show()
        for p in paths { show.clips.append(Clip(id: show.newClipID(), path: p)) }
        var out = OutputConfig(name: "Screen 1", screen: look.screen, fullscreen: look.fullscreen)
        out.layers = show.clips.map { Layer(clipID: $0.id, look: look) }
        out.blend = EdgeBlend(l: look.blendL, r: look.blendR, t: look.blendT, b: look.blendB, gamma: look.blendGamma)
        show.outputs = [out]
        if out.layers.count > 1 { show.arrangeGrid(output: 0) }
        return show
    }

    mutating func arrangeGrid(output o: Int) {
        guard outputs.indices.contains(o) else { return }
        let n = outputs[o].layers.count
        let cells = Show.gridCorners(count: n)
        // The list shows the front layer (last in the array) first; give it the first cell.
        for (k, li) in outputs[o].layers.indices.reversed().enumerated() {
            outputs[o].layers[li].look.corners = cells[k]
            outputs[o].layers[li].look.resetMesh()
        }
    }
}

/// Files in ~/Library/Application Support/SyncPlayer/:
///   current.syncshow — the show in use, saved on every change
/// (presets/ from v0.3 and older is no longer used and is left as it is.)
enum ShowStore {
    /// Where the app keeps its own files: the folder chosen in File ▸ Storage Location, else the standard one.
    static var base: URL {
        if let t = isolated { return t }
        return resolveBase(custom: UserDefaults.standard.string(forKey: dataFolderKey), standard: standardBase)
    }
    static var standardBase: URL {
        if let t = isolated { return t }
        let u = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("SyncPlayer", isDirectory: true)
        try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
        return u
    }

    // MARK: a folder of its own for tests (2026-12-09: a test run replaced the real current.syncshow)

    /// While XCTest runs, or when SYNCPLAYER_DATA_DIR names a folder, the app's files (the show, backups, the
    /// reopen marker, practice movies) live there and never in ~/Library/Application Support/SyncPlayer or the
    /// folder chosen in File ▸ Storage Location. Tests get a new folder in the temporary directory per run.
    static let isolated: URL? = {
        let env = ProcessInfo.processInfo.environment
        let fm = FileManager.default
        if let d = env["SYNCPLAYER_DATA_DIR"], !d.isEmpty {
            let u = URL(fileURLWithPath: (d as NSString).expandingTildeInPath, isDirectory: true)
            try? fm.createDirectory(at: u, withIntermediateDirectories: true)
            return u
        }
        guard env["XCTestConfigurationFilePath"] != nil || env["XCTestBundlePath"] != nil || NSClassFromString("XCTestCase") != nil
        else { return nil }
        let u = fm.temporaryDirectory.appendingPathComponent("SyncPlayer-test-\(ProcessInfo.processInfo.processIdentifier)", isDirectory: true)
        try? fm.createDirectory(at: u, withIntermediateDirectories: true)
        return u
    }()

    // MARK: the chosen storage folder (kept per Mac)

    static let dataFolderKey = "dataFolder"
    /// What the app writes in its folder (and takes along when the folder changes).
    static let dataItems = ["current.syncshow", "current.prev.syncshow", "backups", "received", "practice", "footage"]
    static var customBase: String? {
        UserDefaults.standard.string(forKey: dataFolderKey).flatMap { $0.isEmpty ? nil : $0 }
    }

    /// The chosen folder while it is there; a missing one (a disk not plugged in) is not made again.
    static func resolveBase(custom: String?, standard: URL) -> URL {
        var isDir: ObjCBool = false
        guard let c = custom, !c.isEmpty, FileManager.default.fileExists(atPath: c, isDirectory: &isDir), isDir.boolValue
        else { return standard }
        return URL(fileURLWithPath: c, isDirectory: true)
    }

    /// One folder is inside the other (copying between them would copy into itself).
    static func nested(_ a: URL, _ b: URL) -> Bool {
        let x = a.resolvingSymlinksInPath().standardizedFileURL.path + "/"
        let y = b.resolvingSymlinksInPath().standardizedFileURL.path + "/"
        return x != y && (x.hasPrefix(y) || y.hasPrefix(x))
    }

    /// Copy the app's files to a new storage folder. Nothing is deleted at the old place and no file
    /// at the new place is overwritten; a current.syncshow already there is kept beside as
    /// current.before-switch.syncshow (the show in use is saved over it next).
    static func copyData(from: URL, to: URL) throws {
        let fm = FileManager.default
        try fm.createDirectory(at: to, withIntermediateDirectories: true)
        let there = to.appendingPathComponent("current.syncshow")
        if fm.fileExists(atPath: there.path) {
            let aside = to.appendingPathComponent("current.before-switch.syncshow")
            if fm.fileExists(atPath: aside.path) { try fm.removeItem(at: aside) }
            try fm.moveItem(at: there, to: aside)
        }
        func merge(_ src: URL, _ dst: URL) throws {
            var isDir: ObjCBool = false
            guard fm.fileExists(atPath: src.path, isDirectory: &isDir) else { return }
            if isDir.boolValue {
                try fm.createDirectory(at: dst, withIntermediateDirectories: true)
                for n in try fm.contentsOfDirectory(atPath: src.path) {
                    try merge(src.appendingPathComponent(n), dst.appendingPathComponent(n))
                }
            } else if !fm.fileExists(atPath: dst.path) {
                try fm.copyItem(at: src, to: dst)
            }
        }
        for n in dataItems { try merge(from.appendingPathComponent(n), to.appendingPathComponent(n)) }
    }
    static var currentURL: URL { base.appendingPathComponent("current.syncshow") }
    static let fileType = UTType("com.nakayasu.syncshow") ?? UTType(filenameExtension: "syncshow", conformingTo: .json) ?? .json

    static func encode(_ show: Show) -> Data? {
        let enc = JSONEncoder()
        enc.outputFormatting = [.prettyPrinted, .sortedKeys]
        return try? enc.encode(show)
    }

    static func write(_ show: Show, to url: URL) -> Bool {
        guard let d = encode(show) else { return false }
        return (try? d.write(to: url, options: .atomic)) != nil
    }

    /// Reads a show. Paths may be relative to the show file (a collected folder). A movie or mask
    /// that is not at its saved path is looked for next to the show file and in its movies/ and
    /// masks/ folders (so a folder with the show and its files can be copied to another Mac).
    static func read(_ url: URL) -> Show? {
        guard let d = try? Data(contentsOf: url), var s = try? JSONDecoder().decode(Show.self, from: d) else { return nil }
        s.mergeDuplicateClips()
        let folder = url.deletingLastPathComponent()
        let fm = FileManager.default
        func find(_ p: String, _ sub: String) -> String {
            if p.hasPrefix("/") && fm.fileExists(atPath: p) { return p }
            if !p.hasPrefix("/") {
                let rel = folder.appendingPathComponent(p).standardizedFileURL.path
                if fm.fileExists(atPath: rel) { return rel }
            }
            let name = (p as NSString).lastPathComponent
            for cand in [folder.appendingPathComponent(name), folder.appendingPathComponent(sub).appendingPathComponent(name)]
            where fm.fileExists(atPath: cand.path) { return cand.path }
            // Not found: keep it (absolute when it was relative, so it reads the same later).
            return p.hasPrefix("/") ? p : folder.appendingPathComponent(p).standardizedFileURL.path
        }
        for i in s.clips.indices { s.clips[i].path = find(s.clips[i].path, "movies") }
        for k in s.seats.indices {
            for o in s.seats[k].outputs.indices {
                for l in s.seats[k].outputs[o].layers.indices {
                    if let m = s.seats[k].outputs[o].layers[l].mask { s.seats[k].outputs[o].layers[l].mask = find(m, "masks") }
                }
            }
        }
        return s
    }

    /// The show in use last time; on the first v0.3 start, made from v0.2's movie and settings.
    static func loadCurrent() -> Show? {
        if let s = read(currentURL) { return s }
        guard let movie = UserDefaults.standard.string(forKey: "lastMovie"),
              FileManager.default.fileExists(atPath: movie) else { return nil }
        var look = DisplaySettings()
        if let d = try? Data(contentsOf: base.appendingPathComponent("last.json")),
           let s = try? JSONDecoder().decode(DisplaySettings.self, from: d) { look = s }
        return Show.make(paths: [movie], look: look)
    }

    // MARK: this Mac's seat (kept per Mac, by the exhibition's id)

    static func rememberedSeat(_ show: Show) -> String? {
        (UserDefaults.standard.dictionary(forKey: "seats") as? [String: String])?[show.id]
    }

    static func rememberSeat(_ seatID: String, for show: Show) {
        var d = (UserDefaults.standard.dictionary(forKey: "seats") as? [String: String]) ?? [:]
        d[show.id] = seatID
        UserDefaults.standard.set(d, forKey: "seats")
    }
}

/// "Collect Files" (like After Effects): the show and every movie and mask it uses, copied into one
/// folder (or zip) with paths relative to the show, so the folder can be carried to any Mac.
enum Collect {
    struct Item: Identifiable, Equatable {
        var id: String { kind + ":" + path }
        var kind: String          // "movie" or "mask"
        var path: String
        var seats: [String]       // seat names that use it ("" for a clip no seat uses)
        var size: Int64?          // nil = not found
        var name: String { (path as NSString).lastPathComponent }
    }

    /// The show to write: every seat, or only the given seat (and only the clips it uses).
    static func scoped(_ show: Show, seat: String?) -> Show {
        guard let sid = seat, let st = show.seats.first(where: { $0.id == sid }) else { return show }
        var s = show
        s.seats = [st]; s.seatID = st.id
        let used = Set(st.outputs.flatMap { $0.layers.map(\.clipID) } + [st.audioClip].compactMap { $0 })
        s.clips = show.clips.filter { used.contains($0.id) }
        return s
    }

    /// Every file the show uses, with the seats that use it and its size.
    static func items(_ show: Show) -> [Item] {
        let fm = FileManager.default
        func size(_ p: String) -> Int64? {
            guard fm.fileExists(atPath: p) else { return nil }
            return (try? fm.attributesOfItem(atPath: p)[.size] as? NSNumber)?.int64Value ?? 0
        }
        var out: [Item] = []
        for c in show.clips {
            let names = show.seats.filter { st in
                st.audioClip == c.id || st.outputs.contains { $0.layers.contains { $0.clipID == c.id } }
            }.map(\.name)
            out.append(Item(kind: "movie", path: c.path, seats: names, size: size(c.path)))
        }
        var masks: [String: [String]] = [:]
        var order: [String] = []
        for st in show.seats {
            for o in st.outputs { for l in o.layers { if let m = l.mask {
                if masks[m] == nil { order.append(m); masks[m] = [] }
                if !masks[m]!.contains(st.name) { masks[m]!.append(st.name) }
            } } }
        }
        for m in order { out.append(Item(kind: "mask", path: m, seats: masks[m]!, size: size(m))) }
        return out
    }

    struct Result { var folder: URL; var copied: Int; var missing: [String] }

    /// Copies into dest (a new folder named after it): <name>.syncshow, movies/, masks/, report.txt.
    /// zip: makes dest.zip instead and leaves no folder. Runs the copying on the caller's thread.
    static func run(_ show: Show, to dest: URL, zip: Bool) throws -> Result {
        let fm = FileManager.default
        let showName = dest.deletingPathExtension().lastPathComponent
        let work: URL
        if zip {
            work = fm.temporaryDirectory.appendingPathComponent("SyncPlayer-collect-\(UUID().uuidString)")
                .appendingPathComponent(showName, isDirectory: true)
        } else {
            work = dest
            if fm.fileExists(atPath: work.path) {
                throw NSError(domain: "Collect", code: 1, userInfo: [NSLocalizedDescriptionKey:
                    L("「\(work.lastPathComponent)」はもうあります。別の名前にしてください", "“\(work.lastPathComponent)” already exists. Please choose another name")])
            }
        }
        try fm.createDirectory(at: work.appendingPathComponent("movies"), withIntermediateDirectories: true)
        // A failure part way (disk full …) leaves nothing behind, so the same name can be used again.
        var finished = false
        defer { if !finished { try? fm.removeItem(at: zip ? work.deletingLastPathComponent() : work) } }
        var s = show
        var copied = 0
        var missing: [String] = []
        var taken: Set<String> = []
        var done: [String: String] = [:]   // source path -> relative path in the folder
        func place(_ src: String, _ sub: String) throws -> String? {
            if let r = done[src] { return r }
            guard fm.fileExists(atPath: src) else { missing.append(src); return nil }
            let n = (src as NSString).lastPathComponent
            let base = (n as NSString).deletingPathExtension, ext = (n as NSString).pathExtension
            var name = n, k = 2
            while taken.contains(sub + "/" + name.lowercased()) {
                name = ext.isEmpty ? "\(base)-\(k)" : "\(base)-\(k).\(ext)"; k += 1
            }
            taken.insert(sub + "/" + name.lowercased())
            let dir = work.appendingPathComponent(sub, isDirectory: true)
            try fm.createDirectory(at: dir, withIntermediateDirectories: true)
            try fm.copyItem(at: URL(fileURLWithPath: src), to: dir.appendingPathComponent(name))
            copied += 1
            let rel = sub + "/" + name
            done[src] = rel
            return rel
        }
        for i in s.clips.indices { if let r = try place(s.clips[i].path, "movies") { s.clips[i].path = r } }
        for k in s.seats.indices {
            for o in s.seats[k].outputs.indices {
                for l in s.seats[k].outputs[o].layers.indices {
                    if let m = s.seats[k].outputs[o].layers[l].mask, let r = try place(m, "masks") {
                        s.seats[k].outputs[o].layers[l].mask = r
                    }
                }
            }
        }
        guard ShowStore.write(s, to: work.appendingPathComponent(showName + ".syncshow")) else {
            throw NSError(domain: "Collect", code: 2, userInfo: [NSLocalizedDescriptionKey: L("ショーを書けませんでした", "Couldn't write the show")])
        }
        var report = "SyncPlayer \(AppModel.version)  \(Date())\n"
        report += "\(showName).syncshow  seats: \(s.seats.map(\.name).joined(separator: ", "))\n\n"
        report += "copied (\(copied)):\n" + done.values.sorted().map { "  " + $0 }.joined(separator: "\n") + "\n"
        if !missing.isEmpty { report += "\nnot found (\(missing.count)):\n" + missing.map { "  " + $0 }.joined(separator: "\n") + "\n" }
        try report.write(to: work.appendingPathComponent("report.txt"), atomically: true, encoding: .utf8)
        if zip {
            let z = dest.pathExtension.lowercased() == "zip" ? dest : dest.appendingPathExtension("zip")
            try? fm.removeItem(at: z)
            let p = Process()
            p.executableURL = URL(fileURLWithPath: "/usr/bin/ditto")
            p.arguments = ["-c", "-k", "--sequesterRsrc", "--keepParent", work.path, z.path]
            try p.run(); p.waitUntilExit()
            try? fm.removeItem(at: work.deletingLastPathComponent())
            guard p.terminationStatus == 0 else {
                throw NSError(domain: "Collect", code: 3, userInfo: [NSLocalizedDescriptionKey: L("zip を作れませんでした", "Couldn't make the zip")])
            }
            finished = true
            return Result(folder: z, copied: copied, missing: missing)
        }
        finished = true
        return Result(folder: work, copied: copied, missing: missing)
    }
}
