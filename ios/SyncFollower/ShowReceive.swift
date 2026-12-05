import Foundation
import Network
import CryptoKit

/// Show sharing, follower side (docs/protocol.md "Show sharing", 2026-12-01): fetches the show the
/// master names in its beacon (`sh`) with `GET /show` over TCP, checks size and hash, and keeps it in
/// Application Support/received/<id>.syncshow. Plain TCP (Network.framework), so no ATS exception.
enum ShowReceive {
    static let maxSize = 1 << 20

    /// First 16 hex characters of the SHA-256 of the bytes.
    static func rev(_ d: Data) -> String {
        SHA256.hash(data: d).prefix(8).map { String(format: "%02x", $0) }.joined()
    }

    static func receivedURL(id: String) -> URL {
        let fm = FileManager.default
        let base = (fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first ?? fm.temporaryDirectory)
            .appendingPathComponent("received")
        let safe = String(id.map { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-" || $0 == "_") ? $0 : "_" }.prefix(64))
        return base.appendingPathComponent((safe.isEmpty ? "show" : safe) + ".syncshow")
    }

    struct Failed: LocalizedError { let errorDescription: String? }

    /// The fetched show as it is kept: movie and mask paths cut to file names (as Windows and the Mac
    /// do), so whatever answers on the network cannot make this app read another place. Nil: not a show.
    static func safeCopy(_ d: Data) -> Data? {
        guard var j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any] else { return nil }
        func base(_ p: String) -> String { String(p.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last ?? Substring(p)) }
        if let clips = j["clips"] as? [[String: Any]] {
            j["clips"] = clips.map { c -> [String: Any] in
                var c = c; if let p = c["path"] as? String { c["path"] = base(p) }; return c
            }
        }
        if let seats = j["seats"] as? [[String: Any]] {
            j["seats"] = seats.map { s -> [String: Any] in
                var s = s
                if let outs = s["outputs"] as? [[String: Any]] {
                    s["outputs"] = outs.map { o -> [String: Any] in
                        var o = o
                        if let layers = o["layers"] as? [[String: Any]] {
                            o["layers"] = layers.map { l -> [String: Any] in
                                var l = l; if let m = l["mask"] as? String { l["mask"] = base(m) }; return l
                            }
                        }
                        return o
                    }
                }
                return s
            }
        }
        return try? JSONSerialization.data(withJSONObject: j)
    }

    /// Fetches the show the beacon named from `host` (the beacon's sender): size and hash checked.
    /// Calls `done` on the main queue.
    static func fetch(host: String, ref: ShowRef, done: @escaping (Result<Data, Error>) -> Void) {
        guard ref.size <= maxSize else { DispatchQueue.main.async { done(.failure(Failed(errorDescription: "show too big"))) }; return }
        get(host: host, port: ref.port, path: "/show", max: maxSize) { r in
            done(r.flatMap { body in
                body.count == ref.size && rev(body) == ref.rev ? .success(body) : .failure(Failed(errorDescription: "show changed or damaged"))
            })
        }
    }

    /// The master's list of every machine (docs/protocol.md "Device list"), from the port its beacon names (`dv`).
    static func fetchDevices(host: String, port: Int, done: @escaping (Result<[DeviceInfo], Error>) -> Void) {
        get(host: host, port: port, path: "/devices", max: 64 * 1024) { r in
            done(r.flatMap { body in
                if let l = try? JSONDecoder().decode(DeviceList.self, from: body) { return .success(Array(l.devices.prefix(200))) }
                return .failure(Failed(errorDescription: "not a device list"))
            })
        }
    }

    /// `GET path` over plain TCP; the body (at most `max` bytes). Calls `done` on the main queue.
    private static func get(host: String, port: Int, path: String, max: Int, done: @escaping (Result<Data, Error>) -> Void) {
        guard let p = NWEndpoint.Port(rawValue: UInt16(clamping: port)) else {
            DispatchQueue.main.async { done(.failure(Failed(errorDescription: "bad port"))) }; return
        }
        let conn = NWConnection(host: NWEndpoint.Host(host), port: p, using: .tcp)
        let q = DispatchQueue(label: "show.fetch")
        var buf = Data()
        var finished = false
        func finish(_ r: Result<Data, Error>) {
            guard !finished else { return }
            finished = true
            conn.cancel()
            DispatchQueue.main.async { done(r) }
        }
        func parse() {
            guard let end = buf.range(of: Data("\r\n\r\n".utf8)) else { return finish(.failure(Failed(errorDescription: "no header"))) }
            let head = String(decoding: buf[..<end.lowerBound], as: UTF8.self)
            guard head.hasPrefix("HTTP/1.0 200") || head.hasPrefix("HTTP/1.1 200") else {
                return finish(.failure(Failed(errorDescription: head.components(separatedBy: "\r\n").first ?? "error")))
            }
            let body = Data(buf[end.upperBound...])
            guard body.count <= max else { return finish(.failure(Failed(errorDescription: "too big"))) }
            finish(.success(body))
        }
        func read() {
            conn.receive(minimumIncompleteLength: 1, maximumLength: 65536) { data, _, isComplete, error in
                if let data { buf.append(data) }
                if buf.count > max + 4096 { return finish(.failure(Failed(errorDescription: "too big"))) }
                if let error { return finish(.failure(error)) }
                if isComplete { return parse() }
                read()
            }
        }
        conn.stateUpdateHandler = { st in
            switch st {
            case .ready:
                conn.send(content: Data("GET \(path) HTTP/1.0\r\n\r\n".utf8), completion: .contentProcessed { e in
                    if let e { finish(.failure(e)) } else { read() }
                })
            case .failed(let e): finish(.failure(e))
            default: break
            }
        }
        conn.start(queue: q)
        q.asyncAfter(deadline: .now() + 5) { finish(.failure(Failed(errorDescription: "timed out"))) }
    }
}
