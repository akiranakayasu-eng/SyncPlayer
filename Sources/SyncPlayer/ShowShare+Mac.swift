import Foundation

// The part of show sharing that needs the Mac's show model; the rest of ShowShare.swift needs only
// Foundation and Darwin, so iOS can use it as it is.
extension ShowShare {
    /// The show as served: every movie and mask path cut to its file name (no home folder names leave
    /// this Mac; the follower looks the files up by name). nil when it cannot be served (no clips, over 1 MB).
    static func payload(for show: Show) -> Payload? {
        guard !show.clips.isEmpty else { return nil }
        var s = show
        func cut(_ p: String) -> String { (p as NSString).lastPathComponent }
        for i in s.clips.indices { s.clips[i].path = cut(s.clips[i].path) }
        for k in s.seats.indices {
            for o in s.seats[k].outputs.indices {
                for l in s.seats[k].outputs[o].layers.indices {
                    if let m = s.seats[k].outputs[o].layers[l].mask { s.seats[k].outputs[o].layers[l].mask = cut(m) }
                }
            }
        }
        guard let d = ShowStore.encode(s), d.count <= maxBytes else { return nil }
        return Payload(ref: ShowRef(id: show.id, rev: rev(of: d), size: d.count, port: Int(port)), data: d)
    }
}
