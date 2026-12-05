import Foundation

/// The text in the device's language: L("日本語", "English"). The Mac has its own (Lang.swift, with a
/// language switch); the shared files (Shared/) call L() for their status lines.
func L(_ ja: String, _ en: String) -> String {
    (Locale.preferredLanguages.first ?? "en").hasPrefix("ja") ? ja : en
}
