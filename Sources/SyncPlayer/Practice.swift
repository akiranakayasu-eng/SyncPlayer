import AppKit
import AVFoundation
import ImageIO
import UniformTypeIdentifiers

/// The practice show: the four Runway movies bundled in the app (runway01–04, 4 s, 854×480)
/// and a round mask, copied into the practice folder the first time they are asked for
/// (nothing to download, and nothing is generated). Every Mac gets the same files with the same
/// names. To compare sync across Macs use the zip of test movies instead (see the guide).
enum Practice {
    static var dir: URL { ShowStore.base.appendingPathComponent("practice", isDirectory: true) }
    static let size = CGSize(width: 640, height: 360)
    static let movieNames = ["runway01_ball.mp4", "runway02_clap.mp4", "runway03_drum.mp4", "runway04_metronome.mp4"]

    static func moviePath(_ n: Int) -> String { dir.appendingPathComponent(movieNames[n - 1]).path }
    static var maskPath: String { dir.appendingPathComponent("練習マスク（丸）.png").path }

    /// Where the bundled movies are: the app's Resources/practice, or (running from a build
    /// folder, tests) the repository's samples/.
    static func sourceDir() -> URL? {
        let fm = FileManager.default
        func ok(_ u: URL) -> Bool { movieNames.allSatisfy { fm.fileExists(atPath: u.appendingPathComponent($0).path) } }
        if let r = Bundle.main.resourceURL?.appendingPathComponent("practice"), ok(r) { return r }
        var u = URL(fileURLWithPath: fm.currentDirectoryPath)
        for _ in 0..<8 {
            let c = u.appendingPathComponent("samples")
            if ok(c) { return c }
            u.deleteLastPathComponent()
        }
        var e = (Bundle.main.executableURL ?? URL(fileURLWithPath: "/")).deletingLastPathComponent()
        for _ in 0..<8 {
            let c = e.appendingPathComponent("samples")
            if ok(c) { return c }
            e.deleteLastPathComponent()
        }
        return nil
    }

    /// The sample movies bundled with the app (runway01…runway10, in order): the ones in the same folder as the practice
    /// movies. Empty when the folder can't be found.
    static func sampleNames() -> [String] {
        guard let d = sourceDir(),
              let all = try? FileManager.default.contentsOfDirectory(atPath: d.path) else { return [] }
        return all.filter { $0.hasPrefix("runway") && $0.hasSuffix(".mp4") }.sorted()
    }

    /// Copies the sample movies that are missing into the practice folder (the app's own folder is read only
    /// and a show must keep working after an update) and returns their paths. Same temporary-name copy as the
    /// practice show. Movies that can't be copied are left out.
    static func installSamples() -> [String] {
        let fm = FileManager.default
        guard let src = sourceDir() else { return [] }
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        var out: [String] = []
        for n in sampleNames() {
            let to = dir.appendingPathComponent(n)
            if !fm.fileExists(atPath: to.path) {
                let tmp = URL(fileURLWithPath: to.path + ".part")
                try? fm.removeItem(at: tmp)
                guard (try? fm.copyItem(at: src.appendingPathComponent(n), to: tmp)) != nil,
                      (try? fm.moveItem(at: tmp, to: to)) != nil else { try? fm.removeItem(at: tmp); continue }
            }
            out.append(to.path)
        }
        return out
    }

    /// Movies whose files are gone are matched by file name before the app asks the person to choose them:
    /// (1) the folders given (the show file's folder), (2) the folder each missing movie was in, (3) the practice
    /// folder, (4) the sample movies bundled with the app (copied into the practice folder first, so the show keeps
    /// working after an update). Returns the show with the paths found and how many movies were matched.
    /// Movies with no match keep their old path. `bundled` and `into` are for tests.
    static func relinkByName(_ show: Show, folders: [URL] = [], bundled: URL? = sourceDir(), into: URL = dir) -> (show: Show, count: Int) {
        let fm = FileManager.default
        var out = show
        var count = 0
        for i in out.clips.indices where !fm.fileExists(atPath: out.clips[i].path) {
            let name = out.clips[i].name
            let old = URL(fileURLWithPath: out.clips[i].path).deletingLastPathComponent()
            var found: String?
            for f in folders + [old, into] {
                let c = f.appendingPathComponent(name)
                if fm.fileExists(atPath: c.path) { found = c.path; break }
            }
            if found == nil, let b = bundled {
                let src = b.appendingPathComponent(name)
                if fm.fileExists(atPath: src.path) {
                    try? fm.createDirectory(at: into, withIntermediateDirectories: true)
                    let to = into.appendingPathComponent(name)
                    let tmp = URL(fileURLWithPath: to.path + ".part")
                    try? fm.removeItem(at: tmp)
                    if (try? fm.copyItem(at: src, to: tmp)) != nil, (try? fm.moveItem(at: tmp, to: to)) != nil {
                        found = to.path
                    } else { try? fm.removeItem(at: tmp) }
                }
            }
            if let f = found { out.clips[i].path = f; count += 1 }
        }
        return (out, count)
    }

    /// Copies the movies that are missing and returns the show: one Screen, the four movies in
    /// a 2×2 grid, the round mask on the fourth (front) layer. nil when the movies can't be found.
    static func makeShow() -> Show? {
        let fm = FileManager.default
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        for n in 1...4 where !fm.fileExists(atPath: moviePath(n)) {
            guard let src = sourceDir()?.appendingPathComponent(movieNames[n - 1]) else { return nil }
            // Copied under a temporary name and renamed when complete, so a half-copied movie
            // (the app quit meanwhile) is not taken for a finished one next time.
            let tmp = URL(fileURLWithPath: moviePath(n) + ".part")
            try? fm.removeItem(at: tmp)
            guard (try? fm.copyItem(at: src, to: tmp)) != nil,
                  (try? fm.moveItem(at: tmp, to: URL(fileURLWithPath: moviePath(n)))) != nil else {
                try? fm.removeItem(at: tmp)
                return nil
            }
        }
        if !fm.fileExists(atPath: maskPath) { _ = writeMask(to: URL(fileURLWithPath: maskPath)) }
        var s = Show.make(paths: (1...4).map(moviePath))
        if let last = s.outputs[0].layers.indices.last, fm.fileExists(atPath: maskPath) {
            s.outputs[0].layers[last].mask = maskPath
        }
        s.outputs[0].name = "練習の Screen"
        return s
    }

    /// Black with a white ellipse: the movie shows only inside the circle.
    private static func writeMask(to url: URL) -> Bool {
        guard let ctx = CGContext(data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8,
                                  bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
        ctx.setFillColor(red: 0, green: 0, blue: 0, alpha: 1)
        ctx.fill(CGRect(origin: .zero, size: size))
        ctx.setFillColor(red: 1, green: 1, blue: 1, alpha: 1)
        ctx.fillEllipse(in: CGRect(origin: .zero, size: size).insetBy(dx: 40, dy: 20))
        guard let img = ctx.makeImage(),
              let dst = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else { return false }
        CGImageDestinationAddImage(dst, img, nil)
        return CGImageDestinationFinalize(dst)
    }
}
