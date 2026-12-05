import AVFoundation
import SwiftUI

/// First frames of clips, made once and kept (a small picture for a Screen's thumbnail).
enum PosterCache {
    private static var images: [String: NSImage] = [:]
    private static var pending: Set<String> = []
    static func image(path: String, done: @escaping () -> Void) -> NSImage? {
        if let i = images[path] { return i }
        guard !pending.contains(path) else { return nil }
        pending.insert(path)
        DispatchQueue.global(qos: .utility).async {
            let g = AVAssetImageGenerator(asset: AVURLAsset(url: URL(fileURLWithPath: path)))
            g.appliesPreferredTrackTransform = true
            g.maximumSize = CGSize(width: 320, height: 180)
            let cg = try? g.copyCGImage(at: .zero, actualTime: nil)
            DispatchQueue.main.async {
                if let cg = cg { images[path] = NSImage(cgImage: cg, size: .zero) }
                pending.remove(path)
                done()
            }
        }
        return nil
    }
}

/// A small picture of a Screen: the first frame of each visible layer, stacked back to front (approximate:
/// each picture fills the box and keeps its shape; position, crop and warp are not applied).
struct ScreenThumb: View {
    let output: OutputConfig
    let clips: [Clip]
    var width: CGFloat = 96
    @State private var tick = 0

    var body: some View {
        let _ = tick
        ZStack {
            Color.black
            ForEach(output.layers.filter { $0.visible }) { l in
                if let c = clips.first(where: { $0.id == l.clipID }),
                   let img = PosterCache.image(path: c.path, done: { tick += 1 }) {
                    Image(nsImage: img).resizable().aspectRatio(contentMode: .fit).opacity(l.opacity)
                }
            }
            if output.layers.filter({ $0.visible }).isEmpty {
                Text(L("空", "empty")).font(.system(size: 9)).foregroundColor(.gray)
            }
        }
        .frame(width: width, height: width * 9 / 16)
        .clipShape(RoundedRectangle(cornerRadius: 3))
        .overlay(RoundedRectangle(cornerRadius: 3).stroke(Color.gray.opacity(0.6), lineWidth: 1))
    }
}
