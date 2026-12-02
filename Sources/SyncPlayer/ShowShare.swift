import Foundation
import Darwin
import CryptoKit

/// Show sharing (docs/protocol.md "Show sharing"): the master hands its show (seats, screens, layers;
/// not the footage) to every follower over a small read-only TCP service, so a seat added on the
/// master appears on every follower without copying files.
enum ShowShare {
    static let port: UInt16 = 47802
    static let maxBytes = 1_000_000          // at most 1 MB
    static let maxConnections = 8           // of which at most FootageShare.maxConnections are footage downloads
    static let connectionSeconds = 3.0
    static let maxDeviceBytes = 64_000       // GET /devices answer
    static let maxDevices = 200

    struct Payload {
        var ref: ShowRef
        var data: Data
    }

    static func rev(of data: Data) -> String {
        SHA256.hash(data: data).prefix(8).map { String(format: "%02x", $0) }.joined()
    }

    /// The show as served: every movie and mask path cut to its file name (no home folder names leave
    /// this Mac; the follower looks the files up by name). nil when it cannot be served (no clips, over 1 MB).
    static func payload(for show: Show) -> Payload? {
        guard !show.clips.isEmpty else { return nil }
        var s = show
        func cut(_ p: String) -> String { (p as NSString).lastPathComponent }
        for i in s.clips.indices { s.clips[i].path = cut(s.clips[i].path) }
        for k in s.seats.indices {
            for o in s.seats[k].outputs.indices {
                for l in s.seats[k].outputs[o].layers.indices {
                    if let m = s.seats[k].outputs[o].layers[l].mask { s.seats[k].outputs[o].layers[l].mask = cut(m) }
                }
            }
        }
        guard let d = ShowStore.encode(s), d.count <= maxBytes else { return nil }
        return Payload(ref: ShowRef(id: show.id, rev: rev(of: d), size: d.count, port: Int(port)), data: d)
    }

    /// A `timeval` of this many seconds, for SO_RCVTIMEO / SO_SNDTIMEO.
    static func tv(_ s: Double) -> Darwin.timeval {
        Darwin.timeval(tv_sec: Int(s), tv_usec: __darwin_suseconds_t((s - Double(Int(s))) * 1_000_000))
    }
}

/// The master's side: TCP server on ShowShare.port answering `GET /show` with the shared bytes.
final class ShowServer {
    private let fd: Int32
    private var source: DispatchSourceRead?
    private let lock = NSLock()
    private var payload: ShowShare.Payload?     // guarded by lock
    private var devices: Data?                  // GET /devices (guarded by lock)
    private var active = 0                      // guarded by lock
    private var footageActive = 0               // guarded by lock
    /// Footage on offer (GET /footage); set by the master with the show.
    let footage = FootageCatalog()
    private let queue = DispatchQueue(label: "show.server.accept")
    private let work = DispatchQueue(label: "show.server.work", qos: .utility, attributes: .concurrent)

    init(port: UInt16 = ShowShare.port) throws {
        fd = socket(AF_INET, SOCK_STREAM, 0)
        guard fd >= 0 else { throw NSError(domain: "tcp", code: Int(errno)) }
        var one: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, socklen_t(MemoryLayout<Int32>.size))
        var addr = sockaddr_in()
        addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        addr.sin_family = sa_family_t(AF_INET)
        addr.sin_port = port.bigEndian
        addr.sin_addr = in_addr(s_addr: INADDR_ANY)
        let r = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) }
        }
        guard r == 0, listen(fd, 8) == 0 else {
            let e = errno
            Darwin.close(fd)
            throw NSError(domain: "tcp.bind", code: Int(e))
        }
        _ = fcntl(fd, F_SETFL, fcntl(fd, F_GETFL) | O_NONBLOCK)
        let s = DispatchSource.makeReadSource(fileDescriptor: fd, queue: queue)
        let lfd = fd
        s.setEventHandler { [weak self] in self?.acceptAll() }
        s.setCancelHandler { Darwin.close(lfd) }
        s.resume()
        source = s
    }

    func setPayload(_ p: ShowShare.Payload?) {
        lock.lock(); payload = p; lock.unlock()
    }

    /// The device list as JSON (nil = none), for GET /devices.
    func setDevices(_ d: Data?) {
        lock.lock(); devices = d; lock.unlock()
    }

    func close() {
        source?.cancel(); source = nil
    }

    deinit { close() }

    private func acceptAll() {
        while true {
            let c = accept(fd, nil, nil)
            if c < 0 { return }                       // EAGAIN: no more waiting
            lock.lock()
            let busy = active >= ShowShare.maxConnections
            if !busy { active += 1 }
            lock.unlock()
            if busy { Darwin.close(c); continue }
            work.async { [weak self] in
                self?.serve(c)
                Darwin.close(c)
                self?.lock.lock(); self?.active -= 1; self?.lock.unlock()
            }
        }
    }

    /// A footage request: no 3 s deadline (a movie takes as long as it takes), but a send that stalls for
    /// FootageShare.sendStallSeconds ends it, and only a few downloads run at once.
    private func serveFootage(_ c: Int32, method: String, target: String, head: String) {
        lock.lock()
        let ok = footageActive < FootageShare.maxConnections
        if ok { footageActive += 1 }
        lock.unlock()
        guard ok else {
            let busy = Data("HTTP/1.1 503 Service Unavailable\r\nRetry-After: 5\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".utf8)
            _ = busy.withUnsafeBytes { send(c, $0.baseAddress!, busy.count, 0) }
            return
        }
        defer { lock.lock(); footageActive -= 1; lock.unlock() }
        var tv = ShowShare.tv(FootageShare.sendStallSeconds)
        setsockopt(c, SOL_SOCKET, SO_SNDTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        FootageServe.handle(c, method: method, target: target, head: head, catalog: footage)
    }

    private func serve(_ c: Int32) {
        // The accepted socket may inherit the non-blocking flag: serve with blocking calls and timeouts.
        _ = fcntl(c, F_SETFL, fcntl(c, F_GETFL) & ~O_NONBLOCK)
        var tv = ShowShare.tv(ShowShare.connectionSeconds)
        setsockopt(c, SOL_SOCKET, SO_RCVTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        setsockopt(c, SOL_SOCKET, SO_SNDTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        var one: Int32 = 1
        setsockopt(c, SOL_SOCKET, SO_NOSIGPIPE, &one, socklen_t(MemoryLayout<Int32>.size))
        let deadline = hostNow() + ShowShare.connectionSeconds
        // The request: read until the blank line (at most 2 KB, 3 s in all).
        var req = Data()
        var buf = [UInt8](repeating: 0, count: 1024)
        while req.count < 2048 && hostNow() < deadline {
            let n = recv(c, &buf, buf.count, 0)
            if n <= 0 { break }
            req.append(contentsOf: buf[0..<n])
            if req.range(of: Data("\r\n\r\n".utf8)) != nil || req.range(of: Data("\n\n".utf8)) != nil { break }
        }
        let line = String(decoding: req.prefix(while: { $0 != 10 && $0 != 13 }), as: UTF8.self)
        let parts = line.split(separator: " ")
        if parts.count >= 2, parts[0] == "GET" || parts[0] == "HEAD", parts[1].hasPrefix("/footage") {
            serveFootage(c, method: String(parts[0]), target: String(parts[1]), head: String(decoding: req, as: UTF8.self))
            return
        }
        lock.lock(); let p = payload; let dv = devices; lock.unlock()
        var out = Data()
        if parts.count >= 2, parts[0] == "GET", parts[1] == "/show", let p {
            out.append(Data("HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: \(p.data.count)\r\n\r\n".utf8))
            out.append(p.data)
        } else if parts.count >= 2, parts[0] == "GET", parts[1] == "/devices", let dv {
            out.append(Data("HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: \(dv.count)\r\n\r\n".utf8))
            out.append(dv)
        } else {
            out.append(Data("HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\n\r\n".utf8))
        }
        out.withUnsafeBytes { raw in
            var sent = 0
            while sent < out.count && hostNow() < deadline {
                let n = send(c, raw.baseAddress! + sent, out.count - sent, 0)
                if n <= 0 { break }
                sent += n
            }
        }
    }
}

/// The follower's side: one fetch of `GET /show` (blocking; call off the main thread).
enum ShowFetch {
    static func fetch(host: String, ref: ShowRef) -> Data? {
        guard ref.size > 0, ref.size <= ShowShare.maxBytes, ref.port > 0, ref.port < 65536 else { return nil }
        guard let body = get(host: host, port: ref.port, path: "/show", limit: ShowShare.maxBytes),
              body.count == ref.size, ShowShare.rev(of: body) == ref.rev else { return nil }
        return body
    }

    /// The master's device list (docs/protocol.md "Device list"): GET /devices, at most 64 KB.
    static func fetchDevices(host: String, port: Int) -> [DeviceInfo]? {
        guard port > 0, port < 65536, let body = get(host: host, port: port, path: "/devices", limit: ShowShare.maxDeviceBytes),
              let list = try? JSONDecoder().decode(DeviceList.self, from: body), list.v == 1 else { return nil }
        return Array(list.devices.prefix(ShowShare.maxDevices))
    }

    /// One blocking `GET path` (call off the main thread): the body of a 200 answer of at most `limit` bytes.
    static func get(host: String, port: Int, path: String, limit bodyLimit: Int) -> Data? {
        let fd = socket(AF_INET, SOCK_STREAM, 0)
        guard fd >= 0 else { return nil }
        defer { Darwin.close(fd) }
        var one: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, socklen_t(MemoryLayout<Int32>.size))
        var addr = sockaddr_in()
        addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        addr.sin_family = sa_family_t(AF_INET)
        addr.sin_port = UInt16(port).bigEndian
        guard inet_pton(AF_INET, host, &addr.sin_addr) == 1 else { return nil }
        let deadline = hostNow() + 5

        // Connect without blocking forever: non-blocking connect, wait up to 3 s for it.
        let flags = fcntl(fd, F_GETFL)
        _ = fcntl(fd, F_SETFL, flags | O_NONBLOCK)
        let r = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) }
        }
        if r != 0 {
            guard errno == EINPROGRESS else { return nil }
            var pfd = pollfd(fd: fd, events: Int16(POLLOUT), revents: 0)
            guard poll(&pfd, 1, 3000) > 0 else { return nil }
            var err: Int32 = 0
            var len = socklen_t(MemoryLayout<Int32>.size)
            getsockopt(fd, SOL_SOCKET, SO_ERROR, &err, &len)
            guard err == 0 else { return nil }
        }
        _ = fcntl(fd, F_SETFL, flags)
        var tv = ShowShare.tv(3)
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))

        let req = Data("GET \(path) HTTP/1.0\r\n\r\n".utf8)
        let sentOK = req.withUnsafeBytes { send(fd, $0.baseAddress!, req.count, 0) == req.count }
        guard sentOK else { return nil }

        var all = Data()
        var buf = [UInt8](repeating: 0, count: 16 * 1024)
        let limit = bodyLimit + 2048
        while all.count <= limit && hostNow() < deadline {
            let n = recv(fd, &buf, buf.count, 0)
            if n <= 0 { break }
            all.append(contentsOf: buf[0..<n])
        }
        guard all.count <= limit, let split = all.range(of: Data("\r\n\r\n".utf8)) else { return nil }
        let head = String(decoding: all[all.startIndex..<split.lowerBound], as: UTF8.self)
        guard head.hasPrefix("HTTP/1.0 200") || head.hasPrefix("HTTP/1.1 200") else { return nil }
        let body = Data(all[split.upperBound...])
        guard body.count <= bodyLimit else { return nil }
        return body
    }
}
