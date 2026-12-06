import Foundation
import Darwin

/// Small UDP socket on top of BSD sockets, read with a DispatchSource.
final class UDPSocket {
    let fd: Int32
    private var source: DispatchSourceRead?
    var onReceive: ((Data, sockaddr_in) -> Void)?
    /// Box setup (UDP 47803) talks before there is a room: no signing on this socket.
    var plain = false
    private let sp2Sender = Sp2Session.Sender()   // protocol 2: this socket's sender id and counter

    /// port 0 = any free port. reusePort lets several processes on one Mac share the beacon port.
    init(port: UInt16, reusePort: Bool = false, broadcast: Bool = false) throws {
        fd = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP)
        guard fd >= 0 else { throw NSError(domain: "udp", code: Int(errno)) }
        var one: Int32 = 1
        if reusePort {
            setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, socklen_t(MemoryLayout<Int32>.size))
            setsockopt(fd, SOL_SOCKET, SO_REUSEPORT, &one, socklen_t(MemoryLayout<Int32>.size))
        }
        if broadcast {
            setsockopt(fd, SOL_SOCKET, SO_BROADCAST, &one, socklen_t(MemoryLayout<Int32>.size))
        }
        var addr = sockaddr_in()
        addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        addr.sin_family = sa_family_t(AF_INET)
        addr.sin_port = port.bigEndian
        addr.sin_addr = in_addr(s_addr: INADDR_ANY)
        let r = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                bind(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
            }
        }
        guard r == 0 else { Darwin.close(fd); throw NSError(domain: "udp.bind", code: Int(errno)) }
    }

    private var closed = false

    /// Stop reading and release the port (needed when switching between master and follower).
    func close() {
        guard !closed else { return }
        closed = true
        if let s = source {
            let f = fd
            s.setCancelHandler { Darwin.close(f) }
            s.cancel()
            source = nil
        } else {
            Darwin.close(fd)
        }
    }

    deinit { close() }

    func start(queue: DispatchQueue) {
        let s = DispatchSource.makeReadSource(fileDescriptor: fd, queue: queue)
        s.setEventHandler { [weak self] in
            guard let self else { return }
            var buf = [UInt8](repeating: 0, count: 4096)
            var from = sockaddr_in()
            var len = socklen_t(MemoryLayout<sockaddr_in>.size)
            let n = withUnsafeMutablePointer(to: &from) {
                $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                    recvfrom(self.fd, &buf, buf.count, 0, $0, &len)
                }
            }
            guard n > 0 else { return }
            var d = Data(buf[0..<n])
            if !self.plain, let session = Sp2Session.current {      // protocol 2: only datagrams signed with this room's key get through
                guard let body = session.unwrap(d) else { return }
                d = body
            }
            self.onReceive?(d, from)
        }
        s.resume()
        source = s
    }

    /// Never blocks (MSG_DONTWAIT): a datagram that cannot go out at once is dropped. macOS can
    /// hold a send while it asks about Local Network access; a blocking send then froze the app.
    /// errno of the last send (0 = it went out). EHOSTUNREACH / EPERM when macOS has no
    /// Local Network permission for the app, or there is no network at all.
    private(set) var lastError: Int32 = 0

    func send(_ data: Data, to addr: sockaddr_in) {
        guard !closed else { return }
        var a = addr
        let data = plain ? data : (Sp2Session.current.map { $0.wrap(data, from: sp2Sender) } ?? data)
        let r = data.withUnsafeBytes { raw in
            withUnsafePointer(to: &a) {
                $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                    sendto(fd, raw.baseAddress, data.count, MSG_DONTWAIT, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
                }
            }
        }
        lastError = r < 0 ? errno : 0
    }

    static func address(_ host: String, _ port: UInt16) -> sockaddr_in {
        var a = sockaddr_in()
        a.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        a.sin_family = sa_family_t(AF_INET)
        a.sin_port = port.bigEndian
        inet_pton(AF_INET, host, &a.sin_addr)
        return a
    }

    /// The directed broadcast address of every wired, Wi-Fi and bridge interface that is up
    /// (192.168.2.255 on an Internet Sharing bridge, say). 255.255.255.255 leaves the Mac by the
    /// default route only, so a follower on another interface (a Raspberry Pi on a direct cable)
    /// would never hear the master without these.
    static func interfaceBroadcasts() -> [String] {
        var out: [String] = []
        var ifa: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&ifa) == 0, let first = ifa else { return out }
        defer { freeifaddrs(ifa) }
        for p in sequence(first: first, next: { $0.pointee.ifa_next }) {
            let flags = Int32(p.pointee.ifa_flags)
            guard flags & IFF_UP != 0, flags & IFF_BROADCAST != 0, flags & IFF_LOOPBACK == 0,
                  let a = p.pointee.ifa_addr, a.pointee.sa_family == UInt8(AF_INET),
                  let d = p.pointee.ifa_dstaddr, d.pointee.sa_family == UInt8(AF_INET) else { continue }
            let name = String(cString: p.pointee.ifa_name)
            guard name.hasPrefix("en") || name.hasPrefix("bridge") else { continue }
            let sin = d.withMemoryRebound(to: sockaddr_in.self, capacity: 1) { $0.pointee }
            let host = hostString(sin)
            if !host.hasPrefix("169.254"), !out.contains(host) { out.append(host) }
        }
        return out
    }

    static func withPort(_ addr: sockaddr_in, _ port: UInt16) -> sockaddr_in {
        var a = addr
        a.sin_port = port.bigEndian
        return a
    }

    static func hostString(_ addr: sockaddr_in) -> String {
        var a = addr.sin_addr
        var buf = [CChar](repeating: 0, count: Int(INET_ADDRSTRLEN))
        inet_ntop(AF_INET, &a, &buf, socklen_t(INET_ADDRSTRLEN))
        return String(cString: buf)
    }
}
