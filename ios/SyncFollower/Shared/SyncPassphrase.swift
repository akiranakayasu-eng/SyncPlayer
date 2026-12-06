import Foundation
import Security

/// The room's passphrase, kept in this Mac's Keychain (docs/design/sync-onoff-passphrase.md §3).
/// 合言葉は、この Mac のキーチェーンに保存する。
enum SyncPassphrase {
    private static let service = "SyncPlayer.passphrase"
    /// 32 symbols without look-alikes (no 0, 1, I, O).
    private static let alphabet = Array("23456789ABCDEFGHJKLMNPQRSTUVWXYZ")

    /// 10 characters shown as XXXX-XXXX-XX (about 50 bits).
    static func generate() -> String {
        var out = ""
        for i in 0..<10 {
            if i == 4 || i == 8 { out += "-" }
            out.append(alphabet[Int.random(in: 0..<alphabet.count)])
        }
        return out
    }

    /// True when `s` is 10 letters/digits after removing hyphens and spaces.
    static func isValid(_ s: String) -> Bool {
        let n = Sp2.normalize(s)
        return n.count == 10 && n.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber) }
    }

    static func load() -> String? {
        let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
                                kSecReturnData as String: true, kSecMatchLimit as String: kSecMatchLimitOne]
        var r: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &r) == errSecSuccess, let d = r as? Data else { return nil }
        return String(data: d, encoding: .utf8)
    }

    @discardableResult static func save(_ pass: String) -> Bool {
        delete()
        let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
                                kSecValueData as String: Data(Sp2.normalize(pass).utf8)]
        return SecItemAdd(q as CFDictionary, nil) == errSecSuccess
    }

    static func delete() {
        SecItemDelete([kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service] as CFDictionary)
    }

    /// "K7QM-4XNP-R2"
    static func display(_ normalized: String) -> String {
        let a = Array(normalized)
        guard a.count == 10 else { return normalized }
        return String(a[0..<4]) + "-" + String(a[4..<8]) + "-" + String(a[8..<10])
    }
}
