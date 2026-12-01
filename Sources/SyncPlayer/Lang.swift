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
    static let base = dynamic(dark: 0x303030, light: 0xb4b4b4)
    /// What shows between the panels.
    static let gap = dynamic(dark: 0x161616, light: 0x6e6e6e)
    /// Behind lists and the status.
    static let panel = dynamic(dark: 0x262626, light: 0xa6a6a6)
    /// A section's title bar.
    static let header = dynamic(dark: 0x3d3d3d, light: 0xc2c2c2)
    /// Buttons and number boxes.
    static let button = dynamic(dark: 0x545454, light: 0xd9d9d9)
    /// The chosen row, tab or switch: orange, with dark text on it.
    static let select = dynamic(dark: 0xe87d0d, light: 0xf0912a)
    static let selectText = dynamic(dark: 0x151515, light: 0x111111)
    /// Numbers that can be clicked and typed: plain bright text in a rounded box (no longer blue).
    static let editable = dynamic(dark: 0xf2f2f2, light: 0x000000)
    /// State colours for words on the panels: in light the system orange, green and red are too pale on
    /// the grey (Akira 2026-12-01: the orange could not be read), so they are darker there.
    static let warn = dynamic(dark: 0xff9f0a, light: 0x8a3f00)
    static let ok = dynamic(dark: 0x32d74b, light: 0x14631f)
    static let bad = dynamic(dark: 0xff5a52, light: 0x9a1212)
    /// The master's amber: the switch and, in dark, the word. In light the word is a darker amber
    /// so it reads on the light window.
    static let masterText = dynamic(dark: 0xf5b300, light: 0x8c5c00)
}
