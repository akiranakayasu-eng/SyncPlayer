import Foundation

/// Rulers and guide lines on the Preview (#382). Guides are fractions of the Screen's width (vertical lines) and height
/// (horizontal lines); they are kept per Mac and per Screen (UserDefaults), never in the show file, and never drawn on a Screen.
struct Guides: Codable, Equatable {
    /// Vertical guides: x as a fraction of the Screen's width.
    var v: [Double] = []
    /// Horizontal guides: y as a fraction of the Screen's height (0 = bottom).
    var h: [Double] = []

    var isEmpty: Bool { v.isEmpty && h.isEmpty }

    /// Guides are kept inside the Screen.
    static func clamp(_ x: Double) -> Double { min(1, max(0, x)) }

    mutating func add(vertical: Bool, at x: Double) {
        if vertical { v.append(Guides.clamp(x)) } else { h.append(Guides.clamp(x)) }
    }
    mutating func move(vertical: Bool, index: Int, to x: Double) {
        if vertical { if v.indices.contains(index) { v[index] = Guides.clamp(x) } }
        else if h.indices.contains(index) { h[index] = Guides.clamp(x) }
    }
    mutating func remove(vertical: Bool, index: Int) {
        if vertical { if v.indices.contains(index) { v.remove(at: index) } }
        else if h.indices.contains(index) { h.remove(at: index) }
    }
    /// The index of the line nearest to `x` within `tol`, nil when none is that near.
    static func nearest(_ lines: [Double], to x: Double, tol: Double) -> Int? {
        var best: Int?
        for (i, l) in lines.enumerated() where abs(l - x) <= tol {
            if best == nil || abs(l - x) < abs(lines[best!] - x) { best = i }
        }
        return best
    }

    /// The value shown and typed for a guide: percent of the Screen's width / height, with up to two decimals.
    static func percentText(_ x: Double) -> String {
        let p = (x * 10000).rounded() / 100
        return p == p.rounded() ? String(Int(p)) : String(p)
    }
    /// A typed percent back to a fraction (nil when it is not a number).
    static func fraction(fromPercent text: String) -> Double? {
        let t = text.replacingOccurrences(of: "%", with: "").trimmingCharacters(in: .whitespaces)
        guard let p = Double(t) else { return nil }
        return clamp(p / 100)
    }

    // Kept per Mac and per Screen.
    private static func key(_ outputID: String) -> String { "ui.guides." + outputID }
    static func load(_ outputID: String, defaults: UserDefaults = .standard) -> Guides {
        guard let d = defaults.data(forKey: key(outputID)), let g = try? JSONDecoder().decode(Guides.self, from: d) else { return Guides() }
        return g
    }
    static func save(_ g: Guides, for outputID: String, defaults: UserDefaults = .standard) {
        if g.isEmpty { defaults.removeObject(forKey: key(outputID)); return }
        if let d = try? JSONEncoder().encode(g) { defaults.set(d, forKey: key(outputID)) }
    }
}
