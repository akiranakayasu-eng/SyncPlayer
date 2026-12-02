import Foundation
import Darwin
import CryptoKit

/// Footage sharing (docs/protocol.md "Footage sharing"): the master hands the movies and mask images of
/// its open show to every follower over the same read-only TCP service as the show (port 47802):
/// `GET /footage` lists them (name, size, SHA-256), `GET /footage/<name>` sends one, with `Range`.
enum FootageShare {
    /// Footage downloads at once (the service has room for more connections, so `/show` and `/devices` still answer).
    static let maxConnections = 4
    /// A send that makes no progress for this long ends the connection (a big file may take many minutes in all).
    static let sendStallSeconds = 10.0
    static let chunk = 256 * 1024

    struct Item: Codable, Equatable {
        var name: String
        var size: Int64
        /// Lower-case hex SHA-256 of the whole file; absent while the master is still computing it.
        var sha256: String?
    }
    struct List: Codable {
        var v = 1
        var files: [Item]
    }
}

/// What the master offers: file name → file on this Mac, with the SHA-256 computed in the background.
final class FootageCatalog {
    private struct Entry { var size: Int64; var mtime: Double; var sha: String }
    private let lock = NSLock()
    private var byName: [String: String] = [:]      // guarded by lock
    private var order: [String] = []                // guarded by lock
    private var hashes: [String: Entry] = [:]       // by full path (guarded by lock)
    private var pending: [String] = []              // guarded by lock
    private var working = false                     // guarded by lock
    private let queue = DispatchQueue(label: "footage.hash", qos: .utility)

    static func info(_ path: String) -> (size: Int64, mtime: Double)? {
        guard let a = try? FileManager.default.attributesOfItem(atPath: path),
              (a[.type] as? FileAttributeType) == .typeRegular,
              let size = (a[.size] as? NSNumber)?.int64Value else { return nil }
        return (size, (a[.modificationDate] as? Date)?.timeIntervalSince1970 ?? 0)
    }

    /// The files to offer (full paths of the show's movies and masks). Two files with the same name: the first is offered.
    func set(_ paths: [String]) {
        var map: [String: String] = [:]
        var ord: [String] = []
        for p in paths {
            let n = (p as NSString).lastPathComponent
            if n.isEmpty || map[n] != nil { continue }
            map[n] = p
            ord.append(n)
        }
        lock.lock(); let known = hashes; lock.unlock()
        var need: [String] = []
        for n in ord {
            let p = map[n]!
            guard let i = Self.info(p) else { continue }
            if let e = known[p], e.size == i.size, e.mtime == i.mtime { continue }
            need.append(p)
        }
        lock.lock()
        byName = map; order = ord
        for p in need where !pending.contains(p) { pending.append(p) }
        let start = !working && !pending.isEmpty
        if start { working = true }
        lock.unlock()
        if start { queue.async { [weak self] in self?.runHash() } }
    }

    private func runHash() {
        while true {
            lock.lock()
            guard !pending.isEmpty else { working = false; lock.unlock(); return }
            let p = pending.removeFirst()
            lock.unlock()
            guard let i0 = Self.info(p), let sha = Self.sha256(path: p), let i1 = Self.info(p),
                  i0.size == i1.size, i0.mtime == i1.mtime else { continue }   // changed meanwhile: the next set() asks again
            lock.lock(); hashes[p] = Entry(size: i0.size, mtime: i0.mtime, sha: sha); lock.unlock()
        }
    }

    /// Streaming SHA-256, gently (small pauses, not through the file cache) so a playing movie is not disturbed.
    static func sha256(path: String) -> String? {
        guard let fh = FileHandle(forReadingAtPath: path) else { return nil }
        defer { try? fh.close() }
        _ = fcntl(fh.fileDescriptor, F_NOCACHE, 1)
        var h = SHA256()
        while true {
            let d: Data?
            do { d = try fh.read(upToCount: 1 << 20) } catch { return nil }
            guard let d, !d.isEmpty else { break }
            h.update(data: d)
            usleep(1000)
        }
        return h.finalize().map { String(format: "%02x", $0) }.joined()
    }

    struct Found { var path: String; var size: Int64; var sha256: String? }

    func find(_ name: String) -> Found? {
        lock.lock()
        guard let p = byName[name] else { lock.unlock(); return nil }
        let e = hashes[p]
        lock.unlock()
        guard let i = Self.info(p) else { return nil }
        let sha = (e != nil && e!.size == i.size && e!.mtime == i.mtime) ? e!.sha : nil
        return Found(path: p, size: i.size, sha256: sha)
    }

    /// The answer of `GET /footage`.
    func listJSON() -> Data {
        lock.lock(); let names = order; lock.unlock()
        let items = names.compactMap { n -> FootageShare.Item? in
            guard let f = find(n) else { return nil }
            return FootageShare.Item(name: n, size: f.size, sha256: f.sha256)
        }
        return (try? JSONEncoder().encode(FootageShare.List(files: items))) ?? Data("{\"v\":1,\"files\":[]}".utf8)
    }
}

/// One footage request on an accepted connection (called from ShowServer, off the main thread).
enum FootageServe {
    enum RangeSpec: Equatable { case whole, bad, part(Int64, Int64) }

    /// `Range: bytes=a-b`, `a-`, `-n` (one range only; several ranges answer the whole file).
    static func parseRange(_ value: String?, size: Int64) -> RangeSpec {
        guard let value, value.lowercased().hasPrefix("bytes=") else { return .whole }
        let spec = value.dropFirst(6).trimmingCharacters(in: .whitespaces)
        if spec.contains(",") { return .whole }
        let parts = spec.split(separator: "-", maxSplits: 1, omittingEmptySubsequences: false)
        guard parts.count == 2 else { return .bad }
        let a = String(parts[0]), b = String(parts[1])
        if a.isEmpty {
            guard let n = Int64(b), n > 0, size > 0 else { return .bad }
            return .part(max(0, size - n), size - 1)
        }
        guard let s = Int64(a), s >= 0, s < size else { return .bad }
        let e = b.isEmpty ? size - 1 : min(Int64(b) ?? -1, size - 1)
        return e >= s ? .part(s, e) : .bad
    }

    static func header(_ head: String, _ name: String) -> String? {
        for line in head.split(whereSeparator: { $0 == "\r" || $0 == "\n" }) {
            let l = String(line)
            if l.lowercased().hasPrefix(name.lowercased() + ":") {
                return l.dropFirst(name.count + 1).trimmingCharacters(in: .whitespaces)
            }
        }
        return nil
    }

    private static func sendAll(_ c: Int32, _ data: Data) -> Bool {
        data.withUnsafeBytes { raw in
            var sent = 0
            while sent < data.count {
                let n = send(c, raw.baseAddress! + sent, data.count - sent, 0)
                if n <= 0 { return false }
                sent += n
            }
            return true
        }
    }

    private static func reply(_ c: Int32, _ status: String, _ extra: String = "", body: Data = Data(), type: String = "text/plain") {
        let h = "HTTP/1.1 \(status)\r\nContent-Type: \(type)\r\nContent-Length: \(body.count)\r\n\(extra)Connection: close\r\n\r\n"
        _ = sendAll(c, Data(h.utf8) + body)
    }

    static func handle(_ c: Int32, method: String, target: String, head: String, catalog: FootageCatalog) {
        let path = target.split(separator: "?", maxSplits: 1, omittingEmptySubsequences: false).first.map(String.init) ?? target
        if path == "/footage" || path == "/footage/" {
            let body = catalog.listJSON()
            reply(c, "200 OK", body: method == "HEAD" ? Data() : body, type: "application/json")
            return
        }
        guard path.hasPrefix("/footage/"), let name = String(path.dropFirst(9)).removingPercentEncoding,
              !name.isEmpty, let f = catalog.find(name) else {
            reply(c, "404 Not Found")
            return
        }
        var status = "200 OK"
        var start: Int64 = 0
        var length = f.size
        var extra = "Accept-Ranges: bytes\r\n"
        switch parseRange(header(head, "Range"), size: f.size) {
        case .whole: break
        case .bad:
            reply(c, "416 Range Not Satisfiable", "Content-Range: bytes */\(f.size)\r\n")
            return
        case .part(let s, let e):
            status = "206 Partial Content"
            start = s; length = e - s + 1
            extra += "Content-Range: bytes \(s)-\(e)/\(f.size)\r\n"
        }
        if let sha = f.sha256 { extra += "X-SHA256: \(sha)\r\n" }
        let fd = open(f.path, O_RDONLY)
        guard fd >= 0 else { reply(c, "404 Not Found"); return }
        defer { Darwin.close(fd) }
        let h = "HTTP/1.1 \(status)\r\nContent-Type: application/octet-stream\r\nContent-Length: \(length)\r\n\(extra)Connection: close\r\n\r\n"
        guard sendAll(c, Data(h.utf8)), method != "HEAD" else { return }
        var buf = [UInt8](repeating: 0, count: FootageShare.chunk)
        var off = start
        var remaining = length
        while remaining > 0 {
            let want = Int(min(Int64(FootageShare.chunk), remaining))
            let n = pread(fd, &buf, want, off_t(off))
            if n <= 0 { return }                    // the file got shorter: closing tells the follower
            var sent = 0
            while sent < n {
                let m = buf.withUnsafeBytes { send(c, $0.baseAddress! + sent, n - sent, 0) }
                if m <= 0 { return }
                sent += m
            }
            off += Int64(n); remaining -= Int64(n)
        }
    }
}
