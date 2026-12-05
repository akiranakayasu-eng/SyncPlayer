import Foundation
import Darwin

/// Finds masters by Bonjour (docs/protocol.md "Finding a master without broadcast"): an iPhone or iPad
/// cannot hear the broadcast beacon, so it looks up `_syncplayer._udp` and pings each master it finds;
/// the master then sends its beacon to this device by unicast. Main thread.
final class MasterFinder: NSObject, NetServiceBrowserDelegate, NetServiceDelegate {
    private let browser = NetServiceBrowser()
    private var services: [NetService] = []
    /// The clock address (IPv4, port 47801) of each master found, by service name.
    private(set) var found: [String: sockaddr_in] = [:]
    /// The service name of this device's own master (skipped).
    var ownName: String?

    override init() {
        super.init()
        browser.delegate = self
        browser.searchForServices(ofType: Master.bonjourType, inDomain: "local.")
    }

    var addresses: [sockaddr_in] { found.filter { $0.key != ownName }.map { $0.value } }

    func netServiceBrowser(_ b: NetServiceBrowser, didFind s: NetService, moreComing: Bool) {
        services.append(s)
        s.delegate = self
        s.resolve(withTimeout: 5)
    }

    func netServiceBrowser(_ b: NetServiceBrowser, didRemove s: NetService, moreComing: Bool) {
        services.removeAll { $0 === s }
        found[s.name] = nil
    }

    func netServiceDidResolveAddress(_ s: NetService) {
        for d in s.addresses ?? [] where d.count >= MemoryLayout<sockaddr_in>.size {
            let a = d.withUnsafeBytes { $0.load(as: sockaddr_in.self) }
            guard a.sin_family == sa_family_t(AF_INET) else { continue }
            let host = UDPSocket.hostString(a)
            if host.hasPrefix("169.254") || host.hasPrefix("127.") { continue }
            found[s.name] = UDPSocket.withPort(a, Ports.clock)
            return
        }
    }

    func netService(_ s: NetService, didNotResolve errorDict: [String: NSNumber]) {
        found[s.name] = nil
    }
}
