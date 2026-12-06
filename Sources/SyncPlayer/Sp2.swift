// Sp2.swift — protocol 2 (passphrase) crypto parts. Parts only: not wired into Net/Master yet.
// プロトコル 2（合言葉）の暗号部品。部品だけで、通信にはまだ組み込まない。
// Spec: docs/design/sync-onoff-passphrase.md §3–5. Vectors: docs/design/sync2-vectors.json.
import Foundation
import CryptoKit
import CommonCrypto

public enum Sp2 {
    public struct Keys {
        public let kAuth: SymmetricKey
        public let kAead: SymmetricKey
        public let room: Data   // 8 bytes
    }

    public static func normalize(_ p: String) -> String {
        String(p.uppercased().filter { $0 != "-" && $0 != " " })
    }

    static func hkdf(_ key: Data, info: String, count: Int = 32) -> Data {
        let k = HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: key),
                                       salt: Data(count: 32), info: Data(info.utf8), outputByteCount: count)
        return k.withUnsafeBytes { Data($0) }
    }

    public static func pbkdf2(_ passphrase: String, iterations: Int = 600_000) -> Data {
        let pw = Array(normalize(passphrase).utf8), salt = Array("syncplayer-v2".utf8)
        var out = [UInt8](repeating: 0, count: 32)
        _ = pw.withUnsafeBufferPointer { p in
            CCKeyDerivationPBKDF(CCPBKDFAlgorithm(kCCPBKDF2),
                                 UnsafeRawPointer(p.baseAddress!).assumingMemoryBound(to: Int8.self), pw.count,
                                 salt, salt.count, CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256),
                                 UInt32(iterations), &out, out.count)
        }
        return Data(out)
    }

    public static func derive(_ passphrase: String, iterations: Int = 600_000) -> Keys {
        let k = pbkdf2(passphrase, iterations: iterations)
        return Keys(kAuth: SymmetricKey(data: hkdf(k, info: "auth")),
                    kAead: SymmetricKey(data: hkdf(k, info: "aead")),
                    room: hkdf(k, info: "room", count: 8))
    }

    static func hmac16(_ key: SymmetricKey, _ data: Data) -> Data {
        Data(HMAC<SHA256>.authenticationCode(for: data, using: key)).prefix(16)
    }

    // MARK: UDP  "SP2" ‖ room(8) ‖ sender(8) ‖ n(8, BE) ‖ tag(16) ‖ body
    public static func seal(_ k: Keys, sender: Data, n: UInt64, body: Data) -> Data {
        var head = Data("SP2".utf8); head += k.room; head += sender
        var be = n.bigEndian; head += Data(bytes: &be, count: 8)
        return head + hmac16(k.kAuth, head + body) + body
    }

    public struct Opened { public let sender: Data; public let n: UInt64; public let body: Data }

    /// nil when the datagram is malformed, for another room, or the tag does not match.
    /// Caller keeps the per-sender last `n` and drops n <= last.
    public static func open(_ k: Keys, _ d: Data) -> Opened? {
        let d = Data(d)
        guard d.count >= 3 + 8 + 8 + 8 + 16, d.prefix(3) == Data("SP2".utf8), d.subdata(in: 3..<11) == k.room else { return nil }
        let head = d.prefix(27), tag = d.subdata(in: 27..<43), body = d.suffix(from: 43)
        guard hmac16(k.kAuth, head + body) == tag else { return nil }
        let n = d.subdata(in: 19..<27).reduce(UInt64(0)) { $0 << 8 | UInt64($1) }
        return Opened(sender: d.subdata(in: 11..<19), n: n, body: Data(body))
    }

    // MARK: TCP handshake proofs and session key
    public static func serverProof(_ k: Keys, c: Data, s: Data) -> Data { hmac16(k.kAuth, Data("srv".utf8) + c + s) }
    public static func clientProof(_ k: Keys, c: Data, s: Data) -> Data { hmac16(k.kAuth, Data("cli".utf8) + c + s) }
    public static func sessionKey(_ k: Keys, c: Data, s: Data) -> SymmetricKey {
        let key = k.kAead.withUnsafeBytes { Data($0) }
        let prk = HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: key), salt: Data(count: 32),
                                         info: c + s, outputByteCount: 32)
        return prk
    }

    /// Record = 4-byte BE length of (ciphertext+tag) ‖ ciphertext ‖ tag. nonce = 4 zero bytes ‖ 8-byte BE counter.
    public static func sealRecord(_ key: SymmetricKey, counter: UInt64, _ plain: Data) throws -> Data {
        var be = counter.bigEndian
        let nonce = try ChaChaPoly.Nonce(data: Data(count: 4) + Data(bytes: &be, count: 8))
        let box = try ChaChaPoly.seal(plain, using: key, nonce: nonce)
        let body = box.ciphertext + box.tag
        var len = UInt32(body.count).bigEndian
        return Data(bytes: &len, count: 4) + body
    }

    public static func openRecord(_ key: SymmetricKey, counter: UInt64, _ body: Data) throws -> Data {
        var be = counter.bigEndian
        let nonce = try ChaChaPoly.Nonce(data: Data(count: 4) + Data(bytes: &be, count: 8))
        let b = Data(body)
        let box = try ChaChaPoly.SealedBox(nonce: nonce, ciphertext: b.dropLast(16), tag: b.suffix(16))
        return try ChaChaPoly.open(box, using: key)
    }
}
