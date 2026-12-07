import AppKit

/// The language of the control window and the messages: English or Japanese (Akira 2026-11-25).
/// Saved per Mac; with nothing saved it follows the Mac's first preferred language.
enum UILang: String, CaseIterable, Identifiable {
    case en, ja
    var id: String { rawValue }
    var label: String { self == .en ? "English" : "日本語" }

    /// Read by L() on every draw; set by AppModel.uiLang before the window redraws.
    static var current: UILang = saved()

    static func saved() -> UILang {
        if let s = UserDefaults.standard.string(forKey: "ui.lang"), let l = UILang(rawValue: s) { return l }
        return (Locale.preferredLanguages.first ?? "en").hasPrefix("ja") ? .ja : .en
    }
}

/// The text in the chosen language: L("日本語", "English").
func L(_ ja: String, _ en: String) -> String {
    UILang.current == .ja ? ja : en
}

/// The control window's colours, after Blender (Akira 2026-12-01: the look chosen for Windows, plan B,
/// for the Mac too): lightish grey surfaces, rounded buttons, the chosen thing in orange, numbers in
/// rounded boxes. The values are the Windows player's (cross/win-player/src/theme.rs, plan B).
/// The layout and the controls stay the Mac's.
enum UIColors {
    private static func dynamic(dark: UInt32, light: UInt32) -> NSColor {
        NSColor(name: nil) { ap in ap.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? rgb(dark) : rgb(light) }
    }
    private static func rgb(_ v: UInt32) -> NSColor {
        NSColor(srgbRed: CGFloat((v >> 16) & 0xff) / 255, green: CGFloat((v >> 8) & 0xff) / 255, blue: CGFloat(v & 0xff) / 255, alpha: 1)
    }
    /// The panels' surface (the left and right columns, the top bar).
    static let base = dynamic(dark: 0x303030, light: 0xd6d6d6)
    /// What shows between the panels.
    static let gap = dynamic(dark: 0x161616, light: 0x9a9a9a)
    /// Behind lists and the status.
    static let panel = dynamic(dark: 0x262626, light: 0xbdbdbd)
    /// Thin outlines (the light buttons have one).
    static let line = dynamic(dark: 0x424242, light: 0xb0b0b0)
    /// A section's title bar.
    static let header = dynamic(dark: 0x3d3d3d, light: 0xc6c6c6)
    /// Buttons and number boxes.
    static let button = dynamic(dark: 0x545454, light: 0xf2f2f2)
    /// The chosen row, tab or switch, with dark text on it: the master is green; a follower uses its seat's label colour
    /// (default Orange; Akira 2026-12-07, reversing 12-06): `themeIndex` is nil on the master, else the index into `labels`.
    static var themeIndex: Int? = nil
    private static let masterSelect = dynamic(dark: 0x4cc97f, light: 0x6fd89a)
    static var select: NSColor {
        guard let i = themeIndex, labels.indices.contains(i) else { return masterSelect }
        return dynamic(dark: labels[i].dark, light: labels[i].light)
    }
    /// After Effects' layer label colours: the follower's theme colour is one of these (default Orange).
    static let defaultLabel = 10
    static let labels: [(ja: String, en: String, dark: UInt32, light: UInt32)] = [
        ("赤", "Red", 0xe8625c, 0xf08a85), ("黄", "Yellow", 0xe6c43a, 0xf1d56a), ("水", "Aqua", 0x5fd0d0, 0x8fe0e0),
        ("桃", "Pink", 0xf08ac0, 0xf5aed4), ("藤", "Lavender", 0xb9a2e8, 0xd0c0f2), ("橙桃", "Peach", 0xf4b08a, 0xf8caaf),
        ("海泡", "Sea Foam", 0x7fd9b0, 0xa6e6c8), ("青", "Blue", 0x5b8fe8, 0x86adf0), ("緑", "Green", 0x4cc97f, 0x6fd89a),
        ("紫", "Purple", 0x9b5fd9, 0xb68ae6), ("橙", "Orange", 0xe87d0d, 0xf5a040), ("茶", "Brown", 0xa8754a, 0xc09468),
        ("赤紫", "Fuchsia", 0xe85ad1, 0xf088de), ("空", "Cyan", 0x3fb9e8, 0x76d0f0), ("砂", "Sandstone", 0xc8b48a, 0xdccaa8),
        ("深緑", "Dark Green", 0x3a9a5a, 0x5fb87c)]
    static func labelSwatch(_ i: Int) -> NSImage {
        let c = labels.indices.contains(i) ? rgb(labels[i].dark) : rgb(0x888888)
        let img = NSImage(size: NSSize(width: 12, height: 12), flipped: false) { r in
            c.setFill(); NSBezierPath(ovalIn: r.insetBy(dx: 1, dy: 1)).fill(); return true }
        img.isTemplate = false
        return img
    }
    static let selectText = dynamic(dark: 0x151515, light: 0x151515)
    /// Editing another seat (badge, band, panel tags, Preview frame): green, so it is not read as a warning's orange.
    /// One place; the Windows player uses the same values (Akira 2026-12-05).
    static let seatEdit = dynamic(dark: 0x4cc97f, light: 0x1c7f46)
    static let seatEditText = dynamic(dark: 0x0b2616, light: 0xffffff)
    /// Numbers that can be clicked and typed: plain bright text in a rounded box (no longer blue).
    static let editable = dynamic(dark: 0xffffff, light: 0x0b0b0b)
    /// State colours for words on the panels: in light the system orange, green and red are too pale on
    /// the grey (Akira 2026-12-01: the orange could not be read), so they are darker there.
    static let warn = dynamic(dark: 0xffa022, light: 0x8a4b00)
    static let ok = dynamic(dark: 0x4cd964, light: 0x146c2e)
    static let bad = dynamic(dark: 0xff5a4f, light: 0xb3140c)
    /// The master's amber: the switch and, in dark, the word. In light the word is a darker amber
    /// so it reads on the light window.
    static let masterText = dynamic(dark: 0xf5b200, light: 0x6e4800)
}
