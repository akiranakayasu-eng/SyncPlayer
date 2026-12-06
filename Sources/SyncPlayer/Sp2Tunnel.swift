import Foundation
import Darwin
import CryptoKit

/// Protocol 2 over TCP (docs/design/sync-onoff-passphrase.md §5): a handshake that proves both sides know the room's
/// key, then ChaCha20-Poly1305 records. The existing show / footage / devices code is unchanged: it talks plain bytes to
/// one end of a socketpair, and two small threads move the bytes between the other end and the real connection.
/// TCP の暗号。今の通信のコードはそのまま、socketpair の片端と平文でやりとりし、中継の 2 本のスレッドが暗号化する。
enum Sp2Tunnel {
    static let maxPlain = 60 * 1024
    static let maxRecord = 64 * 1024 + 16

    /// No session (protocol 1): the socket itself. Server side: nil when the peer fails the handshake (close it).
    static func wrapServer(_ outer: Int32, seconds: Double, session: Sp2Session? = Sp2Session.current) -> Int32? {
        guard let session else { return outer }
        guard let hello = readExact(outer, 28), hello.prefix(4) == Data("SP2T".utf8),
              hello.subdata(in: 4..<12) == session.keys.room else { return nil }
        let c = hello.suffix(16)
        var s = [UInt8](repeating: 0, count: 16)
        for i in 0..<16 { s[i] = UInt8.random(in: 0...255) }
        let sData = Data(s)
        guard writeAll(outer, sData + Sp2.serverProof(session.keys, c: Data(c), s: sData)),
              let proof = readExact(outer, 16), proof == Sp2.clientProof(session.keys, c: Data(c), s: sData) else { return nil }
        return start(outer, key: Sp2.sessionKey(session.keys, c: Data(c), s: sData), sendDir: 1, recvDir: 0, seconds: seconds)
    }

    /// No session: the socket itself. Otherwise the plain end of a tunnel; the caller closes both `outer` and the returned fd.
    static func wrapClient(_ outer: Int32, seconds: Double, session: Sp2Session? = Sp2Session.current) -> Int32? {
        guard let session else { return outer }
        var c = [UInt8](repeating: 0, count: 16)
        for i in 0..<16 { c[i] = UInt8.random(in: 0...255) }
        let cData = Data(c)
        guard writeAll(outer, Data("SP2T".utf8) + session.keys.room + cData),
              let sv = readExact(outer, 32) else { return nil }
        let sData = sv.prefix(16)
        guard sv.suffix(16) == Sp2.serverProof(session.keys, c: cData, s: Data(sData)),
              writeAll(outer, Sp2.clientProof(session.keys, c: cData, s: Data(sData))) else { return nil }
        return start(outer, key: Sp2.sessionKey(session.keys, c: cData, s: Data(sData)), sendDir: 0, recvDir: 1, seconds: seconds)
    }

    private final class Gate {
        let lock = NSLock(); var left = 2; var bDone = false
    }

    private static func start(_ outer: Int32, key: SymmetricKey, sendDir: UInt32, recvDir: UInt32, seconds: Double) -> Int32? {
        var pair: [Int32] = [0, 0]
        guard socketpair(AF_UNIX, SOCK_STREAM, 0, &pair) == 0 else { return nil }
        let (app, relay) = (pair[0], pair[1])
        let o = dup(outer)                      // the relay keeps the connection alive after the caller closes `outer`
        guard o >= 0 else { Darwin.close(app); Darwin.close(relay); return nil }
        var one: Int32 = 1
        for f in [app, relay, o] { setsockopt(f, SOL_SOCKET, SO_NOSIGPIPE, &one, socklen_t(MemoryLayout<Int32>.size)) }
        var tv = timeval(tv_sec: 15, tv_usec: 0)
        setsockopt(o, SOL_SOCKET, SO_RCVTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        setsockopt(o, SOL_SOCKET, SO_SNDTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        var atv = timeval(tv_sec: Int(seconds), tv_usec: 0)
        setsockopt(app, SOL_SOCKET, SO_RCVTIMEO, &atv, socklen_t(MemoryLayout<timeval>.size))
        setsockopt(app, SOL_SOCKET, SO_SNDTIMEO, &atv, socklen_t(MemoryLayout<timeval>.size))
        let gate = Gate()
        func finish() {
            gate.lock.lock(); gate.left -= 1; let last = gate.left == 0; gate.lock.unlock()
            if last { Darwin.close(relay); Darwin.close(o) }
        }
        // outer → app: read records, decrypt, hand the bytes to the app
        Thread.detachNewThread {
            var counter: UInt64 = 0
            loop: while true {
                guard let lenData = readExact(o, 4, idleOK: { gate.lock.lock(); defer { gate.lock.unlock() }; return !gate.bDone }) else { break }
                let len = lenData.reduce(0) { $0 << 8 | Int($1) }
                guard len >= 16, len <= maxRecord, let body = readExact(o, len),
                      let plain = try? Sp2.openRecord(key, counter: counter, direction: recvDir, body) else { break loop }
                counter += 1
                if !writeAll(relay, plain) { break }
            }
            shutdown(relay, SHUT_WR)
            finish()
        }
        // app → outer: read what the app wrote, encrypt, send
        Thread.detachNewThread {
            var counter: UInt64 = 0
            var buf = [UInt8](repeating: 0, count: maxPlain)
            while true {
                let n = recv(relay, &buf, buf.count, 0)
                if n <= 0 { break }
                guard let rec = try? Sp2.sealRecord(key, counter: counter, direction: sendDir, Data(buf[0..<n])) else { break }
                counter += 1
                if !writeAll(o, rec) { break }
            }
            shutdown(o, SHUT_WR)
            gate.lock.lock(); gate.bDone = true; gate.lock.unlock()
            finish()
        }
        return app
    }

    static func readExact(_ fd: Int32, _ n: Int, idleOK: (() -> Bool)? = nil) -> Data? {
        var out = Data(capacity: n)
        var buf = [UInt8](repeating: 0, count: min(n, 16 * 1024))
        while out.count < n {
            let r = recv(fd, &buf, min(buf.count, n - out.count), 0)
            if r > 0 { out.append(contentsOf: buf[0..<r]); continue }
            if r < 0, errno == EINTR { continue }
            if r < 0, (errno == EAGAIN || errno == EWOULDBLOCK), out.isEmpty, let ok = idleOK, ok() { continue }
            return nil
        }
        return out
    }

    static func writeAll(_ fd: Int32, _ d: Data) -> Bool {
        d.withUnsafeBytes { raw in
            var sent = 0
            while sent < d.count {
                let n = send(fd, raw.baseAddress! + sent, d.count - sent, 0)
                if n > 0 { sent += n; continue }
                if n < 0, errno == EINTR { continue }
                return false
            }
            return true
        }
    }
}
