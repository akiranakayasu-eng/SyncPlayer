import Foundation

/// Presence over Bonjour (docs/protocol.md "Presence over Bonjour"): a machine that cannot broadcast
/// (an iPhone or iPad without Apple's multicast entitlement) says "I am here" by advertising a Bonjour
/// service of type `_syncplayer-here._udp.` whose TXT record carries the same fields as the `h` message.
/// Advertising and browsing a Bonjour type declared in Info.plist (NSBonjourServices) needs only the
/// Local Network permission, not the multicast entitlement. Main thread.
enum PresenceBonjour {
    static let type = "_syncplayer-here._udp."
}

/// Advertises this machine. Call `update` whenever the name, seat or screens change (not every 2 s).
final class PresenceAdvert: NSObject {
    private var service: NetService?
    private var name = ""

    func update(name: String, os: String, ver: String, seat: String?, sc: Bool?, screens: Int?) {
        let n = String(name.prefix(40))
        var txt: [String: Data] = ["n": Data(n.utf8), "os": Data(os.prefix(8).utf8), "ver": Data(ver.prefix(30).utf8)]
        if let seat { txt["seat"] = Data(seat.prefix(40).utf8) }
        if let sc { txt["sc"] = Data((sc ? "1" : "0").utf8) }
        if let screens { txt["screens"] = Data(String(screens).utf8) }
        if service == nil || self.name != n {
            service?.stop()
            self.name = n
            let s = NetService(domain: "local.", type: PresenceBonjour.type, name: n, port: Int32(Ports.clock))
            s.publish()
            service = s
        }
        service?.setTXTRecord(NetService.data(fromTXTRecord: txt))
    }

    func stop() { service?.stop(); service = nil; name = "" }
}

/// Looks for the machines that advertise themselves; `heard` is what is there now (a vanished service is removed).
final class PresenceBrowser: NSObject, NetServiceBrowserDelegate, NetServiceDelegate {
    private let browser = NetServiceBrowser()
    private var services: [NetService] = []
    private(set) var heard: [String: Message] = [:]     // by service name, as `h` messages

    func start() {
        browser.delegate = self
        browser.searchForServices(ofType: PresenceBonjour.type, inDomain: "local.")
    }

    func stop() {
        browser.stop()
        services.removeAll()
        heard.removeAll()
    }

    func netServiceBrowser(_ b: NetServiceBrowser, didFind s: NetService, moreComing: Bool) {
        services.append(s)
        s.delegate = self
        s.resolve(withTimeout: 5)
        s.startMonitoring()
    }

    func netServiceBrowser(_ b: NetServiceBrowser, didRemove s: NetService, moreComing: Bool) {
        services.removeAll { $0 === s }
        heard[s.name] = nil
    }

    func netServiceDidResolveAddress(_ s: NetService) { read(s) }
    func netService(_ s: NetService, didUpdateTXTRecord data: Data) { read(s) }

    private func read(_ s: NetService) {
        guard let d = s.txtRecordData() else { return }
        let t = NetService.dictionary(fromTXTRecord: d)
        func str(_ k: String) -> String? { t[k].flatMap { String(data: $0, encoding: .utf8) } }
        var m = Message(k: "h")
        m.name = str("n") ?? s.name
        m.os = str("os"); m.ver = str("ver"); m.seat = str("seat")
        m.sc = str("sc").map { $0 == "1" }
        m.screens = str("screens").flatMap { Int($0) }
        heard[s.name] = m
    }
}
