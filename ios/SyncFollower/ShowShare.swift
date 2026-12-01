import Foundation
import Network
import CryptoKit

/// Show sharing, follower side (docs/protocol.md "Show sharing", 2026-12-01): fetches the show the
/// master names in its beacon (`sh`) with `GET /show` over TCP, checks size and hash, and keeps it in
/// Application Support/received/<id>.syncshow. Plain TCP (Network.framework), so no ATS exception.
enum ShowShare {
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

    /// Fetches from `host` (the beacon's sender). Calls `done` on the main queue.
    static func fetch(host: String, ref: ShowRef, done: @escaping (Result<Data, Error>) -> Void) {
        struct Failed: LocalizedError { let errorDescription: String? }
        guard ref.size <= maxSize, let port = NWEndpoint.Port(rawValue: UInt16(clamping: ref.port)) else {
            DispatchQueue.main.async { done(.failure(Failed(errorDescription: "show too big"))) }; return
        }
        let conn = NWConnection(host: NWEndpoint.Host(host), port: port, using: .tcp)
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
            guard body.count == ref.size, rev(body) == ref.rev else { return finish(.failure(Failed(errorDescription: "show changed or damaged"))) }
            finish(.success(body))
        }
        func read() {
            conn.receive(minimumIncompleteLength: 1, maximumLength: 65536) { data, _, isComplete, error in
                if let data { buf.append(data) }
                if buf.count > maxSize + 4096 { return finish(.failure(Failed(errorDescription: "show too big"))) }
                if let error { return finish(.failure(error)) }
                if isComplete { return parse() }
                read()
            }
        }
        conn.stateUpdateHandler = { st in
            switch st {
            case .ready:
                conn.send(content: Data("GET /show HTTP/1.0\r\n\r\n".utf8), completion: .contentProcessed { e in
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
