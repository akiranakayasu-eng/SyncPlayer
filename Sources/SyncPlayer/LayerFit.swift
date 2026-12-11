import Foundation
import simd

/// Fit / Fill / Centre and Flip of one layer (Akira 2026-12-07; issues #386 and #387), as pure functions of the settings.
/// Only position, scale and the four corners change (no new field in DisplaySettings: Windows and iOS read the same file).
enum PlaceAction { case fit, fill, centre }

extension Warp {
    /// The box (size and middle, in Screen widths / heights) around where the four corners land.
    static func placedBox(_ s: DisplaySettings, viewAspect: Double, videoAspect: Double) -> (w: Double, h: Double, mid: SIMD2<Double>)? {
        let q = placedCorners(s, viewAspect: viewAspect, videoAspect: videoAspect)
        guard q.count == 4 else { return nil }
        let xs = q.map(\.x), ys = q.map(\.y)
        guard let x0 = xs.min(), let x1 = xs.max(), let y0 = ys.min(), let y1 = ys.max() else { return nil }
        return (x1 - x0, y1 - y0, SIMD2((x0 + x1) / 2, (y0 + y1) / 2))
    }

    /// Fit: the largest size that fits inside the Screen; Fill: the smallest that covers it (nothing is cut, only the size
    /// changes); Centre: the middle of the layer on the middle of the Screen, size as it is. Fit and Fill also centre.
    /// Corners and mesh are kept (position, scale and rotation move the whole layer); rotation is kept.
    static func fitted(_ s: DisplaySettings, _ a: PlaceAction, viewAspect: Double, videoAspect: Double) -> DisplaySettings {
        var t = s
        t.posX = 0; t.posY = 0
        if a != .centre {
            var u = t; u.scale = 1
            guard let b = placedBox(u, viewAspect: viewAspect, videoAspect: videoAspect), b.w > 1e-9, b.h > 1e-9 else { return s }
            let f = a == .fit ? min(1 / b.w, 1 / b.h) : max(1 / b.w, 1 / b.h)
            t.scale = max(0.01, f)
        }
        guard let b = placedBox(t, viewAspect: viewAspect, videoAspect: videoAspect) else { return s }
        t.posX = 0.5 - b.mid.x; t.posY = 0.5 - b.mid.y
        return t
    }

    /// Flip left-right or top-bottom by swapping the corners (BL, BR, TR, TL); pressing again restores them.
    static func flipped(_ s: DisplaySettings, horizontal: Bool, viewAspect: Double, videoAspect: Double) -> DisplaySettings {
        let q = corners(s, viewAspect: viewAspect, videoAspect: videoAspect)
        guard q.count == 8 else { return s }
        // The corners are BL, BR, TR, TL: left-right swaps BL / BR and TL / TR, top-bottom swaps BL / TL and BR / TR.
        let order: [Int] = horizontal ? [1, 0, 3, 2] : [3, 2, 1, 0]
        var out: [Double] = []
        for i in order {
            out.append(q[i * 2])
            out.append(q[i * 2 + 1])
        }
        var t = s
        t.corners = out
        t.pivot = nil
        return t
    }
}
