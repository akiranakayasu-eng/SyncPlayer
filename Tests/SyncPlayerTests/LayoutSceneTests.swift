import XCTest
import SwiftUI
import AppKit
@testable import SyncPlayer

/// Scene images of the movable layout (docs/design/ui-check-plan.md, layer 3): every workspace at several
/// window sizes in Light and Dark is drawn off screen. Each area's picture is checked (not empty), and the
/// pictures are written to SCENES_OUT (CI keeps them as artifacts, so a person or Claude can look).
@MainActor
final class LayoutSceneTests: XCTestCase {
    private struct Stat { var mean: Double; var spread: Double }

    private func stat(_ img: CGImage, _ r: LayoutRect) -> Stat? {
        let box = CGRect(x: r.x.rounded(.down), y: r.y.rounded(.down), width: r.width.rounded(.down), height: r.height.rounded(.down))
            .intersection(CGRect(x: 0, y: 0, width: img.width, height: img.height))
        guard box.width >= 1, box.height >= 1, let crop = img.cropping(to: box),
              let data = crop.dataProvider?.data, let p = CFDataGetBytePtr(data) else { return nil }
        let bpp = crop.bitsPerPixel / 8, bpr = crop.bytesPerRow
        var sum = 0.0, sum2 = 0.0, n = 0.0
        for y in stride(from: 0, to: crop.height, by: 2) { for x in stride(from: 0, to: crop.width, by: 2) {
            let o = y * bpr + x * bpp
            let l = 0.299 * Double(p[o]) + 0.587 * Double(p[o + 1]) + 0.114 * Double(p[o + 2])
            sum += l; sum2 += l * l; n += 1
        } }
        guard n > 0 else { return nil }
        let mean = sum / n
        return Stat(mean: mean, spread: max(0, sum2 / n - mean * mean).squareRoot())
    }

    /// The real AppKit drawing of a SwiftUI view (ImageRenderer draws a "no entry" sign for lists, scroll views
    /// and other AppKit-backed controls, so it cannot be used for the panels).
    private func snapshot<V: View>(_ view: V, width: Double, height: Double, dark: Bool) -> CGImage? {
        let host = NSHostingView(rootView: view.frame(width: width, height: height).environment(\.colorScheme, dark ? .dark : .light))
        let frame = NSRect(x: 0, y: 0, width: width, height: height)
        host.frame = frame
        let win = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
        win.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        win.contentView = host
        host.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.25))      // let SwiftUI and the lists settle
        host.layoutSubtreeIfNeeded()
        guard let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { return nil }
        host.cacheDisplay(in: host.bounds, to: rep)
        return rep.cgImage
    }

    private func write(_ img: CGImage, _ name: String) {
        guard let dir = ProcessInfo.processInfo.environment["SCENES_OUT"] else { return }
        try? FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        if let png = NSBitmapImageRep(cgImage: img).representation(using: .png, properties: [:]) {
            try? png.write(to: URL(fileURLWithPath: dir).appendingPathComponent(name + ".png"))
            // SCENES_B64=edit-1174x680,show-: also print those pictures into the log (as base64), for when
            // the artifact cannot be downloaded
            if let want = ProcessInfo.processInfo.environment["SCENES_B64"], want.split(separator: ",").contains(where: { name.contains($0) }) {
                let b = png.base64EncodedString(); var i = b.startIndex
                while i < b.endIndex { let j = b.index(i, offsetBy: 180, limitedBy: b.endIndex) ?? b.endIndex; print("B64 \(name) \(b[i..<j])"); i = j }
            }
        }
    }

    // G-7 Every workspace x window size x Light/Dark is drawn: the picture is not blank, and each shown area
    // has something in it. (Preview is a Metal view and is blank here: it is only listed.)
    func testEveryWorkspaceDrawsInEverySizeAndScheme() throws {
        let suite = "LayoutSceneTests.\(UUID().uuidString)"
        let d = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { d.removePersistentDomain(forName: suite) }
        let model = AppModel(opts: Options(["SyncPlayer"]))
        model.show = Fixtures.richShow()                 // movies, layers, folders and two Screens to draw
        model.selectedOutput = model.show.seats[0].outputs[0].id
        let status = StatusModel()
        var rows: [String] = []
        for ws in WorkspaceSet.presets {
            for (w, h) in [(894.0, 480.0), (1174.0, 680.0), (2000.0, 1100.0)] {
                for scheme in [ColorScheme.light, .dark] {
                    let store = LayoutStore(defaults: d)
                    _ = store.current(width: w, height: h)
                    store.adopt()
                    store.select(ws.id)
                    let name = "\(ws.id)-\(Int(w))x\(Int(h))-\(scheme == .dark ? "dark" : "light")"
                    guard let img = snapshot(LayoutRoot(model: model, store: store, status: status), width: w, height: h, dark: scheme == .dark)
                    else { XCTFail("no picture: \(name)"); continue }
                    let k = Double(img.width) / w                 // pixels per point
                    write(img, name)
                    let whole = stat(img, LayoutRect(x: 0, y: 0, width: w * k, height: h * k))
                    XCTAssertGreaterThan(whole?.spread ?? 0, 3, "blank picture: \(name)")
                    let drawn = store.current(width: w, height: h).drawn(width: w, height: h)
                    for a in drawn.areas where !a.hidden && a.strip == nil {
                        let area = store.current(width: w, height: h).area(at: a.path)
                        let kinds = area?.tabs.map(\.rawValue).joined(separator: "+") ?? "?"
                        let s = stat(img, LayoutRect(x: a.rect.x * k, y: a.rect.y * k, width: a.rect.width * k, height: a.rect.height * k))
                        // Preview is a Metal view (blank here); every other area shows its panel (header, rows, buttons).
                        if !(a.rect.width < 1) && !(area?.tabs.contains(.preview) ?? false) {
                            XCTAssertGreaterThan(s?.spread ?? 0, 4, "empty-looking area \(a.path) (\(kinds)) in \(name)")
                        }
                        rows.append("SCENE \(name) \(a.path.isEmpty ? "/" : a.path) \(kinds) w=\(Int(a.rect.width)) h=\(Int(a.rect.height)) spread=\(Int(s?.spread ?? -1))")
                    }
                }
            }
        }
        print(rows.joined(separator: "\n"))
    }
}
