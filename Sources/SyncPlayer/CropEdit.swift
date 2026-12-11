import Foundation
import simd

/// Dragging the crop frame on the Preview (#391): the handle that is dragged and the picture point (u, v) it is dragged to give
/// new `cropL / cropR / cropT / cropB`. Pure, so it is tested without a window.
/// Handles: 0 bottom-left, 1 bottom-right, 2 top-right, 3 top-left, 4 bottom, 5 right, 6 top, 7 left.
enum CropEdit {
    /// The crop sliders' range; a crop never leaves less than `minSide` of the picture.
    static let maxCrop = 0.5
    static let minSide = 0.02

    static func movesLeft(_ k: Int) -> Bool { k == 0 || k == 3 || k == 7 }
    static func movesRight(_ k: Int) -> Bool { k == 1 || k == 2 || k == 5 }
    static func movesBottom(_ k: Int) -> Bool { k == 0 || k == 1 || k == 4 }
    static func movesTop(_ k: Int) -> Bool { k == 2 || k == 3 || k == 6 }

    /// The picture point (u, v of the whole picture, v up) of each handle for the given crop.
    static func handleUV(_ s: DisplaySettings) -> [SIMD2<Double>] {
        let l = s.cropL, r = 1 - s.cropR, b = s.cropB, t = 1 - s.cropT
        let mx = (l + r) / 2, my = (b + t) / 2
        return [SIMD2(l, b), SIMD2(r, b), SIMD2(r, t), SIMD2(l, t), SIMD2(mx, b), SIMD2(r, my), SIMD2(mx, t), SIMD2(l, my)]
    }

    /// `start` is the look when the drag began, `uv` where the pointer is on the picture now.
    /// `keepRatio` (⇧, corners only): the visible part keeps its shape (`videoAspect` = the picture's width / height).
    /// `fromCentre` (⌥): the opposite side moves the same distance the other way, about the visible part's middle.
    static func apply(handle k: Int, uv: SIMD2<Double>, start s: DisplaySettings, keepRatio: Bool, fromCentre: Bool, videoAspect: Double) -> DisplaySettings {
        var t = s
        let cx = (s.cropL + (1 - s.cropR)) / 2, cy = (s.cropB + (1 - s.cropT)) / 2
        var u0 = s.cropL, u1 = 1 - s.cropR, v0 = s.cropB, v1 = 1 - s.cropT
        if movesLeft(k) { u0 = uv.x; if fromCentre { u1 = 2 * cx - uv.x } }
        if movesRight(k) { u1 = uv.x; if fromCentre { u0 = 2 * cx - uv.x } }
        if movesBottom(k) { v0 = uv.y; if fromCentre { v1 = 2 * cy - uv.y } }
        if movesTop(k) { v1 = uv.y; if fromCentre { v0 = 2 * cy - uv.y } }
        if keepRatio, k < 4, videoAspect > 0 {
            let w0 = (1 - s.cropL - s.cropR) * videoAspect, h0 = 1 - s.cropT - s.cropB
            if h0 > 1e-9 {
                let ratio = w0 / h0
                let h = max(minSide, (u1 - u0) * videoAspect / ratio)
                if fromCentre { v0 = cy - h / 2; v1 = cy + h / 2 }
                else if movesBottom(k) { v0 = v1 - h } else { v1 = v0 + h }
            }
        }
        t.cropL = clampCrop(u0)
        t.cropR = clampCrop(1 - u1)
        t.cropB = clampCrop(v0)
        t.cropT = clampCrop(1 - v1)
        // Never less than minSide of the picture is left.
        if 1 - t.cropL - t.cropR < minSide { if movesLeft(k) { t.cropL = 1 - t.cropR - minSide } else { t.cropR = 1 - t.cropL - minSide } }
        if 1 - t.cropB - t.cropT < minSide { if movesBottom(k) { t.cropB = 1 - t.cropT - minSide } else { t.cropT = 1 - t.cropB - minSide } }
        return t
    }

    private static func clampCrop(_ x: Double) -> Double { min(maxCrop, max(0, x)) }
}
