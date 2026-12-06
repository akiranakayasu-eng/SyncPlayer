import Foundation
import Darwin
import CryptoKit

/// Footage sharing, follower side (docs/protocol.md "Footage sharing"): list the master's footage,
/// compare it with the files this Mac has, download what is missing or different to `<file>.part`
/// (continuing after a break), check the SHA-256, then put it under its real name.
enum FootageFetch {
    enum Result { case done, busy, rangeLost, failed(String) }

    static func list(host: String, port: Int) -> [FootageShare.Item]? {
        guard port > 0, port < 65536,
              let body = ShowFetch.get(host: host, port: port, path: "/footage", limit: ShowShare.maxBytes),
              let l = try? JSONDecoder().decode(FootageShare.List.self, from: body), l.v == 1 else { return nil }
        return l.files
    }

    private static func openSocket(host: String, port: Int) -> Int32? {
        let fd = socket(AF_INET, SOCK_STREAM, 0)
        guard fd >= 0 else { return nil }
        var one: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, socklen_t(MemoryLayout<Int32>.size))
        var addr = sockaddr_in()
        addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        addr.sin_family = sa_family_t(AF_INET)
        addr.sin_port = UInt16(port).bigEndian
        guard inet_pton(AF_INET, host, &addr.sin_addr) == 1 else { Darwin.close(fd); return nil }
        let flags = fcntl(fd, F_GETFL)
        _ = fcntl(fd, F_SETFL, flags | O_NONBLOCK)
        let r = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { Darwin.connect(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) }
        }
        if r != 0 {
            var ok = false
            if errno == EINPROGRESS {
                var pfd = pollfd(fd: fd, events: Int16(POLLOUT), revents: 0)
                if poll(&pfd, 1, 3000) > 0 {
                    var err: Int32 = 0
                    var len = socklen_t(MemoryLayout<Int32>.size)
                    getsockopt(fd, SOL_SOCKET, SO_ERROR, &err, &len)
                    ok = err == 0
                }
            }
            if !ok { Darwin.close(fd); return nil }
        }
        _ = fcntl(fd, F_SETFL, flags)
        var tv = ShowShare.tv(10)
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        // Protocol 2: the plain end of an encrypted tunnel (the relay keeps its own copy of the connection).
        guard Sp2Session.current != nil else { return fd }
        let inner = Sp2Tunnel.wrapClient(fd, seconds: 10)
        Darwin.close(fd)
        return inner
    }

    /// Download `name` (of `size` bytes) into `part`, continuing what is already there. `progress` gets the bytes in the file so far.
    static func download(host: String, port: Int, name: String, size: Int64, part: String,
                         progress: (Int64) -> Void, cancelled: () -> Bool) -> Result {
        var have: Int64 = 0
        if let i = FootageCatalog.info(part) { have = i.size }
        if have > size { try? FileManager.default.removeItem(atPath: part); have = 0 }
        if have == size { return .done }
        guard let enc = name.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed),
              let fd = openSocket(host: host, port: port) else { return .failed(L("つながらない", "Can't connect")) }
        defer { Darwin.close(fd) }
        var req = "GET /footage/\(enc) HTTP/1.1\r\nHost: \(host)\r\n"
        if have > 0 { req += "Range: bytes=\(have)-\r\n" }
        req += "Connection: close\r\n\r\n"
        let rq = Data(req.utf8)
        guard rq.withUnsafeBytes({ send(fd, $0.baseAddress!, rq.count, 0) == rq.count }) else { return .failed(L("送れない", "Can't send the request")) }

        // The answer's head.
        var all = Data()
        var buf = [UInt8](repeating: 0, count: FootageShare.chunk)
        var split: Range<Data.Index>?
        while split == nil && all.count < 8192 {
            let n = recv(fd, &buf, buf.count, 0)
            if n <= 0 { return .failed(L("答えが来ない", "No answer")) }
            all.append(contentsOf: buf[0..<n])
            split = all.range(of: Data("\r\n\r\n".utf8))
        }
        guard let sp = split else { return .failed(L("答えが読めない", "Can't read the answer")) }
        let head = String(decoding: all[all.startIndex..<sp.lowerBound], as: UTF8.self)
        let code = head.split(separator: " ").dropFirst().first.flatMap { Int($0) } ?? 0
        switch code {
        case 503: return .busy
        case 416: try? FileManager.default.removeItem(atPath: part); return .rangeLost
        case 200, 206: break
        default: return .failed(L("答え \(code)", "Answer \(code)"))
        }
        var start: Int64 = 0
        if code == 206 {
            // Content-Range: bytes a-b/size — must continue exactly where the file ends.
            guard let cr = FootageServe.header(head, "Content-Range"), cr.lowercased().hasPrefix("bytes "),
                  let a = cr.dropFirst(6).split(separator: "-").first.flatMap({ Int64($0) }), a == have else { return .failed(L("続きの位置がちがう", "Wrong resume position")) }
            start = have
        }
        guard let lenText = FootageServe.header(head, "Content-Length"), let length = Int64(lenText),
              start + length == size else { return .failed(L("大きさがちがう", "Size differs")) }

        let out = open(part, O_WRONLY | O_CREAT, 0o644)
        guard out >= 0 else { return .failed(L("書けない", "Can't write the file")) }
        defer { Darwin.close(out) }
        guard ftruncate(out, off_t(start)) == 0, lseek(out, off_t(start), SEEK_SET) >= 0 else { return .failed(L("書けない", "Can't write the file")) }

        var got: Int64 = 0
        func write(_ p: UnsafeRawPointer, _ n: Int) -> Bool {
            var done = 0
            while done < n {
                let w = Darwin.write(out, p + done, n - done)
                if w <= 0 { return false }
                done += w
            }
            got += Int64(n)
            return true
        }
        let first = all[sp.upperBound...]
        if !first.isEmpty {
            guard first.withUnsafeBytes({ write($0.baseAddress!, first.count) }) else { return .failed(L("書けない", "Can't write the file")) }
        }
        progress(start + got)
        while got < length {
            if cancelled() { return .failed(L("やめた", "Cancelled")) }
            let n = recv(fd, &buf, buf.count, 0)
            if n <= 0 { return .failed(L("切れた", "Connection lost")) }          // the .part stays: the next try continues it
            guard buf.withUnsafeBytes({ write($0.baseAddress!, min(n, Int(length - got))) }) else { return .failed(L("書けない", "Can't write the file")) }
            progress(start + got)
        }
        return .done
    }
}

/// Keeps this Mac's copy of the master's footage up to date: one file at a time, in the background.
/// Missing files go in place by themselves; a file that is there but different is downloaded whole
/// and handed to `onReplace`, which decides when to put it in place (at the next loop start).
final class FootageFetcher {
    struct Want: Equatable { var name: String; var path: String }

    /// Status text for the ping and the window (nil = nothing going on). Main thread.
    var onStatus: ((String?) -> Void)?
    /// A missing file is now in place (main thread).
    var onFile: ((String) -> Void)?
    /// A different file is complete beside the old one (main thread); call `commit` to put it in place.
    var onReplace: ((String) -> Void)?

    private let lock = NSLock()
    private var host = ""
    private var port = 0
    private var wants: [Want] = []
    private var running = false
    private var nextAt = 0.0
    private var generation = 0
    private var ready = Set<String>()                                         // complete .part beside a different file
    private var verified: [String: (size: Int64, mtime: Double, sha: String)] = [:]
    private let queue = DispatchQueue(label: "footage.fetch", qos: .utility)

    /// Called often (every beacon): cheap when nothing is to do.
    func update(host h: String, port p: Int, wants w: [Want]) {
        lock.lock()
        if h != host || p != port { generation += 1; nextAt = 0 }
        host = h; port = p
        if w != wants { wants = w; nextAt = 0 }
        let go = !running && hostNow() >= nextAt && !wants.isEmpty
        if go { running = true }
        lock.unlock()
        if go { queue.async { [weak self] in self?.run() } }
    }

    /// Forget everything (the master went away, or this Mac became master).
    func stop() {
        lock.lock(); generation += 1; wants = []; ready = []; lock.unlock()
        onStatus?(nil)
    }

    /// Put a completed download in place of the old file. false when it cannot.
    func commit(_ path: String) -> Bool {
        let ok = rename(path + ".part", path) == 0
        lock.lock(); ready.remove(path); if ok { verified[path] = nil }; lock.unlock()
        return ok
    }

    private func status(_ s: String?) { DispatchQueue.main.async { [weak self] in self?.onStatus?(s) } }

    private func run() {
        lock.lock(); let h = host, p = port, ws = wants, gen = generation; lock.unlock()
        func cancelled() -> Bool { lock.lock(); defer { lock.unlock() }; return gen != generation }
        func finish(retry: Double) {
            lock.lock(); running = false; nextAt = hostNow() + retry; lock.unlock()
        }
        guard let items = FootageFetch.list(host: h, port: p) else { finish(retry: 5); return }
        let byName = Dictionary(items.map { ($0.name, $0) }, uniquingKeysWith: { a, _ in a })
        var waitingForHash = false
        for w in ws {
            if cancelled() { finish(retry: 0); return }
            guard let item = byName[w.name] else { continue }
            lock.lock(); let isReady = ready.contains(w.path); let known = verified[w.path]; lock.unlock()
            if isReady { continue }
            guard let sha = item.sha256 else { waitingForHash = true; continue }   // the master is still computing it
            let local = FootageCatalog.info(w.path)
            if let l = local, l.size == item.size {
                if let k = known, k.size == l.size, k.mtime == l.mtime, k.sha == sha { continue }
                if FootageCatalog.sha256(path: w.path) == sha {
                    lock.lock(); verified[w.path] = (l.size, l.mtime, sha); lock.unlock()
                    continue
                }
            }
            // Download to <path>.part.
            let part = w.path + ".part"
            try? FileManager.default.createDirectory(atPath: (w.path as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
            var lastPct = -1
            let label = String(w.name.prefix(24))
            status(L("素材を取得中: \(label) 0%", "Fetching footage: \(label) 0%"))
            let r = FootageFetch.download(host: h, port: p, name: w.name, size: item.size, part: part, progress: { bytes in
                let pct = item.size > 0 ? Int(bytes * 100 / item.size) : 100
                if pct != lastPct { lastPct = pct; self.status(L("素材を取得中: \(label) \(pct)%", "Fetching footage: \(label) \(pct)%")) }
            }, cancelled: cancelled)
            switch r {
            case .busy:
                status(nil); finish(retry: 5); return
            case .rangeLost:
                status(nil); finish(retry: 1); return
            case .failed(let why):
                status(L("素材の取得に失敗: \(label)（\(why)）", "Footage fetch failed: \(label) (\(why))")); finish(retry: 5); return
            case .done:
                guard FootageCatalog.sha256(path: part) == sha else {
                    try? FileManager.default.removeItem(atPath: part)
                    status(L("素材が壊れていた: \(label)（取り直します）", "Footage came damaged: \(label) (fetching again)")); finish(retry: 5); return
                }
                if local == nil {
                    if rename(part, w.path) == 0 {
                        DispatchQueue.main.async { [weak self] in self?.onFile?(w.path) }
                    }
                } else {
                    lock.lock(); ready.insert(w.path); lock.unlock()
                    DispatchQueue.main.async { [weak self] in self?.onReplace?(w.path) }
                }
                status(nil)
            }
        }
        if waitingForHash { finish(retry: 3) } else { status(nil); finish(retry: 3) }
    }
}
