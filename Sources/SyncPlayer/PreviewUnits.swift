import Foundation
import CoreGraphics

/// Units for the Preview's rulers, guide values and grid spacing (#393): % of the Screen, px of the Screen's output,
/// or mm on the display that carries the Screen. Only the shown number changes; every stored value stays a fraction of the
/// Screen's width (or height), so the show file, the grid setting and the guides are untouched.
enum PreviewUnit: String, CaseIterable, Identifiable {
    case percent, px, mm
    var id: String { rawValue }
    var symbol: String {
        switch self {
        case .percent: return "%"
        case .px: return "px"
        case .mm: return "mm"
        }
    }
}

/// How big the Screen is in each unit. `widthMM` / `heightMM` are nil when the display does not report its size.
struct ScreenExtent: Equatable {
    var widthPx: Double
    var heightPx: Double
    var widthMM: Double? = nil
    var heightMM: Double? = nil

    /// mm needs the display's real size; the others are always there.
    func has(_ u: PreviewUnit) -> Bool { u != .mm || (widthMM != nil && heightMM != nil) }

    private func whole(_ u: PreviewUnit, vertical: Bool) -> Double? {
        switch u {
        case .percent: return 100
        case .px: return vertical ? heightPx : widthPx
        case .mm: return vertical ? heightMM : widthMM
        }
    }
    /// A fraction of the Screen's width (height when `vertical`) in `u`; nil when the unit is not available.
    func value(_ fraction: Double, _ u: PreviewUnit, vertical: Bool) -> Double? { whole(u, vertical: vertical).map { fraction * $0 } }
    /// The other way round: a number typed in `u` as a fraction.
    func fraction(_ v: Double, _ u: PreviewUnit, vertical: Bool) -> Double? {
        guard let n = whole(u, vertical: vertical), n > 0 else { return nil }
        return v / n
    }

    /// A number as it is shown: % with up to two decimals, px whole, mm with one decimal (no trailing zeros).
    static func text(_ v: Double, _ u: PreviewUnit) -> String {
        func trimmed(_ x: Double, _ places: Double) -> String {
            let r = (x * places).rounded() / places
            return r == r.rounded() ? String(Int(r)) : String(r)
        }
        switch u {
        case .percent: return trimmed(v, 100)
        case .px: return String(Int(v.rounded()))
        case .mm: return trimmed(v, 10)
        }
    }
    /// The shown number with its unit sign.
    func label(_ fraction: Double, _ u: PreviewUnit, vertical: Bool) -> String {
        guard let v = value(fraction, u, vertical: vertical) else { return "" }
        return Self.text(v, u) + (u == .percent ? " %" : " " + u.symbol)
    }
}
