import Foundation

/// Presence ("who is on the network", docs/protocol.md "Presence"): a follower broadcasts a small `h` message
/// about itself every 2 s on the beacon port, and hears the others'. So a follower's Seat Map can list every
/// machine it can hear even when the master gives no device list (an older master, or not received yet).
/// A machine that cannot broadcast (an iPhone or iPad without the multicast entitlement) is simply not
/// heard here; it is in the master's list.
final class PresenceSender {
    static let every = 2.0
    private let sock: UDPSocket?
    private let queue = DispatchQueue(label: "presence.send", qos: .utility)
    private var ifaceTargets: [sockaddr_in] = []
    private var ifaceAt = 0.0

    init() { sock = try? UDPSocket(port: 0, broadcast: true) }

    func send(_ m: Message) {
        guard let sock else { return }
        let data = m.encoded()
        queue.async { [weak self] in
            guard let self else { return }
            let now = hostNow()
            if now - self.ifaceAt > 5 || self.ifaceTargets.isEmpty {
                self.ifaceAt = now
                self.ifaceTargets = Master.beaconHosts(broadcast: Master.anyBroadcast, extra: [], interfaces: UDPSocket.interfaceBroadcasts())
                    .map { UDPSocket.address($0, Ports.beacon) }
            }
            for t in self.ifaceTargets { sock.send(data, to: t) }
        }
    }
}

/// The machines heard through `h` messages, by name; one not heard for `keep` seconds is dropped.
struct PresenceTable {
    static let keep = 6.0
    private var seen: [String: (info: DeviceInfo, at: Double)] = [:]

    /// ownName: this machine's own name (its own broadcast comes back to it).
    mutating func hear(_ m: Message, ownName: String, now: Double) {
        guard m.k == "h", let name = m.name, !name.isEmpty, name != ownName else { return }
        let n = String(name.prefix(40))
        seen[n] = (DeviceInfo(name: n, os: m.os.map { String($0.prefix(8)) }, seat: m.seat.map { String($0.prefix(40)) },
                              ver: String((m.ver ?? "?").prefix(30)), err: m.err.flatMap { $0.isFinite ? $0 : nil },
                              warn: m.warn.map { String($0.prefix(60)) }, master: nil), now)
    }

    func devices(now: Double) -> [DeviceInfo] {
        seen.values.filter { now - $0.at < Self.keep }.map(\.info).sorted { $0.name < $1.name }
    }
}
