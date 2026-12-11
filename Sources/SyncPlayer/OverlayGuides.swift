import Foundation
import CoreGraphics

/// The Preview's composition guides (#383): a centre cross, rule-of-thirds lines and the two safe-area frames
/// (action 93 %, title 90 %). Preview only, never on a Screen; kept per Mac. These are the numbers; EditOverlay draws them.
enum OverlayGuides {
    /// Rule-of-thirds lines (a fraction of the Screen's width / height). Snapping (`;`) also goes to these while they are shown.
    static let thirds: [Double] = [1.0 / 3.0, 2.0 / 3.0]
    static let actionSafe = 0.93
    static let titleSafe = 0.90

    /// A safe-area frame centred on the Screen, in the normalized (0…1) Screen space.
    static func safeFrame(percent: Double) -> CGRect {
        let p = min(1, max(0, percent))
        return CGRect(x: (1 - p) / 2, y: (1 - p) / 2, width: p, height: p)
    }
}
