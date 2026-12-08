import SwiftUI
import AVFoundation

/// Footage as a grid of named thumbnails (Akira 2026-12-07: "list / icon view, the icon view with a thumbnail
/// scale"). The list stays as it was; this is only another container for the same clips.
enum FootageGrid {
    static let sizeRange: ClosedRange<Double> = 56...200
    static let defaultSize = 96.0
    static let spacing: CGFloat = 8

    /// How many thumbnails fit across `width` points at thumbnail size `size` (at least 1).
    static func columns(width: CGFloat, size: Double) -> Int {
        let s = CGFloat(min(max(size, sizeRange.lowerBound), sizeRange.upperBound))
        guard width > 0 else { return 1 }
        return max(1, Int(((width + spacing) / (s + spacing)).rounded(.down)))
    }
    /// Runs of clip rows between folder rows, so a folder's heading stays full width above its own grid.
    static func runs(_ rows: [FootageRow]) -> [Run] {
        var out: [Run] = []
        for r in rows {
            switch r {
            case .folder(let f, let n): out.append(.folder(f, n))
            case .clip(let c, let inFolder):
                if case .clips(let l, let fl)? = out.last, fl == inFolder { out[out.count - 1] = .clips(l + [c], fl) }
                else { out.append(.clips([c], inFolder)) }
            }
        }
        return out
    }
    enum Run { case folder(Folder, Int), clips([Clip], Bool) }
}

/// First frames, read once on a background queue and kept (a cell scrolling in again does not read again).
/// Nothing is read while the show plays (a reader beside the show costs dropped frames, see ClipStill).
final class ThumbCache {
    static let shared = ThumbCache()
    private let cache = NSCache<NSString, NSImage>()
    private var loads = 0
    /// How many frames were read from a file (the test checks a second ask comes from the cache).
    var fileReads: Int { loads }
    func cached(_ path: String) -> NSImage? { cache.object(forKey: path as NSString) }
    func store(_ img: NSImage, _ path: String) { cache.setObject(img, forKey: path as NSString) }
    func load(_ path: String) async -> NSImage? {
        if let c = cached(path) { return c }
        let g = AVAssetImageGenerator(asset: AVURLAsset(url: URL(fileURLWithPath: path)))
        g.appliesPreferredTrackTransform = true
        g.maximumSize = CGSize(width: 400, height: 400)
        guard let cg = try? await g.image(at: CMTime(seconds: 0.5, preferredTimescale: 600)).image else { return nil }
        let img = NSImage(cgImage: cg, size: NSSize(width: cg.width, height: cg.height))
        loads += 1
        store(img, path)
        return img
    }
}

/// One thumbnail with its name under it. Selected = a frame in the selection colour.
struct FootageThumb: View {
    let clip: Clip
    let size: CGFloat
    let selected: Bool
    let broken: Bool
    let playing: Bool
    var size: Double = LayerThumbs.defaultSize
    @State private var image: NSImage?

    var body: some View {
        VStack(spacing: 2) {
            ZStack {
                Color.black
                if let image { Image(nsImage: image).resizable().aspectRatio(contentMode: .fit) }
                else { Image(systemName: broken ? "exclamationmark.triangle" : "film").foregroundColor(.secondary) }
            }
            .frame(width: size, height: size * 9 / 16)
            .clipShape(RoundedRectangle(cornerRadius: 3))
            .overlay(RoundedRectangle(cornerRadius: 3).stroke(selected ? Color(nsColor: UIColors.select) : Color.clear, lineWidth: 2))
            Text(clip.name).font(.caption2).lineLimit(1).truncationMode(.middle)
                .frame(width: size)
                .foregroundColor(selected ? Color(nsColor: UIColors.select) : .primary)
        }
        .task(id: clip.path) {
            if image == nil { image = ThumbCache.shared.cached(clip.path) }
            guard image == nil, !playing else { return }
            image = await ThumbCache.shared.load(clip.path)
        }
        .onChange(of: playing) { p in
            if !p, image == nil { Task { image = await ThumbCache.shared.load(clip.path) } }
        }
    }
}

/// The Layers rows' small thumbnail (24 pt tall) and the row heights with and without it.
enum LayerThumbs {
    /// Picture height range (pt) set by the slider beside the thumbnail switch (Akira 2026-12-08: "サイズスケールできるように、限界は決めて").
    static let sizeRange: ClosedRange<Double> = 16...64
    static let defaultSize: Double = 24
    static func clamp(_ v: Double) -> CGFloat { CGFloat(min(max(v, sizeRange.lowerBound), sizeRange.upperBound)) }
    static func width(_ size: Double = defaultSize) -> CGFloat { clamp(size) * 16 / 9 }
    static func rowHeight(_ thumbs: Bool, size: Double = defaultSize) -> CGFloat { thumbs ? max(28, clamp(size) + 8) : 28 }
}

struct FootageThumbSmall: View {
    let path: String
    let playing: Bool
    @State private var image: NSImage?
    var body: some View {
        ZStack {
            Color.black
            if let image { Image(nsImage: image).resizable().aspectRatio(contentMode: .fit) }
            else { Image(systemName: "film").font(.system(size: 9)).foregroundColor(.secondary) }
        }
        .frame(width: LayerThumbs.width(size), height: LayerThumbs.clamp(size))
        .clipShape(RoundedRectangle(cornerRadius: 2))
        .task(id: path) {
            if image == nil { image = ThumbCache.shared.cached(path) }
            guard image == nil, !playing, !path.isEmpty else { return }
            image = await ThumbCache.shared.load(path)
        }
        .onChange(of: playing) { p in
            if !p, image == nil, !path.isEmpty { Task { image = await ThumbCache.shared.load(path) } }
        }
    }
}
