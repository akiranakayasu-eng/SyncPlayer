import SwiftUI
import AppKit
import CryptoKit
import CommonCrypto

/// Box setup (docs/design/sync-onoff-passphrase.md §6): a Pi box has no screen to type on. For 10 minutes after power-up it
/// shows a 6-digit number on its video output and announces itself on UDP 47803; this window lists such boxes, takes the
/// number, and sends Sync / No-Sync and the room's passphrase, encrypted to the box. Reference: box/setupmode.py.
enum BoxSetupCrypto {
    static let info = Data("syncplayer-setup".utf8)

    static func key(shared: Data, code: String, nonce: Data, iterations: Int = 300_000) -> SymmetricKey {
        let pw = Array(code.utf8), salt = Array(info + nonce)
        var dk = [UInt8](repeating: 0, count: 32)
        _ = pw.withUnsafeBufferPointer { p in
            CCKeyDerivationPBKDF(CCPBKDFAlgorithm(kCCPBKDF2), UnsafeRawPointer(p.baseAddress!).assumingMemoryBound(to: Int8.self), pw.count,
                                 salt, salt.count, CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256), UInt32(iterations), &dk, dk.count)
        }
        return HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: shared + Data(dk)), salt: Data(count: 32), info: info, outputByteCount: 32)
    }

    /// The request datagram (JSON bytes) for a box that announced `boxPK` and `nonce`.
    static func request(boxPK: Data, nonce: Data, code: String, payload: Data, eph: Curve25519.KeyAgreement.PrivateKey = .init(),
                        iterations: Int = 300_000) throws -> Data {
        let pub = try Curve25519.KeyAgreement.PublicKey(rawRepresentation: boxPK)
        let shared = try eph.sharedSecretFromKeyAgreement(with: pub).withUnsafeBytes { Data($0) }
        let box = try ChaChaPoly.seal(payload, using: key(shared: shared, code: code, nonce: nonce, iterations: iterations),
                                      nonce: ChaChaPoly.Nonce(data: Data(count: 12)))
        let m: [String: String] = ["k": "sq", "epk": hex(eph.publicKey.rawRepresentation), "n": hex(nonce), "ct": hex(box.ciphertext + box.tag)]
        return try JSONSerialization.data(withJSONObject: m)
    }

    static func hex(_ d: Data) -> String { d.map { String(format: "%02x", $0) }.joined() }
    static func unhex(_ s: String) -> Data? {
        guard s.count % 2 == 0 else { return nil }
        var d = Data(), i = s.startIndex
        while i < s.endIndex { let j = s.index(i, offsetBy: 2); guard let b = UInt8(s[i..<j], radix: 16) else { return nil }; d.append(b); i = j }
        return d
    }
}

final class BoxSetupModel: ObservableObject {
    struct Box: Identifiable, Equatable { let id: String; let name: String; let pk: Data; let nonce: Data; let addr: sockaddr_in
        static func == (a: Box, b: Box) -> Bool { a.id == b.id }
    }
    @Published var boxes: [Box] = []
    @Published var status = ""
    private var sock: UDPSocket?
    private let queue = DispatchQueue(label: "boxsetup")

    func start() {
        guard sock == nil, let s = try? UDPSocket(port: 47803, reusePort: true, broadcast: true) else {
            status = L("UDP 47803 を開けません", "Cannot open UDP 47803"); return
        }
        s.plain = true
        s.onReceive = { [weak self] data, from in self?.got(data, from) }
        s.start(queue: queue)
        sock = s
    }

    func stop() { sock?.close(); sock = nil }

    private func got(_ data: Data, _ from: sockaddr_in) {
        guard let m = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] else { return }
        if m["k"] as? String == "su", let name = m["name"] as? String, let pk = (m["pk"] as? String).flatMap(BoxSetupCrypto.unhex),
           let n = (m["n"] as? String).flatMap(BoxSetupCrypto.unhex), pk.count == 32 {
            let b = Box(id: BoxSetupCrypto.hex(n), name: String(name.prefix(40)), pk: pk, nonce: n, addr: UDPSocket.withPort(from, 47803))
            DispatchQueue.main.async { if !self.boxes.contains(b) { self.boxes.append(b) } }
        } else if m["k"] as? String == "sa" {
            let ok = m["ok"] as? Bool ?? false, left = m["left"] as? Int ?? 0
            DispatchQueue.main.async {
                self.status = ok ? L("送りました。箱は設定を書いて再起動します（1 分ほど待ちます）", "Sent. The box saves the settings and restarts (wait about a minute)")
                                 : (left > 0 ? L("数字が違います（あと \(left) 回）", "Wrong number (\(left) tries left)")
                                              : L("数字が 3 回違ったので、箱は設定待ちを閉じました。箱の電源を入れ直してください", "3 wrong numbers: the box closed setup. Power the box off and on"))
            }
        }
    }

    func send(to b: Box, code: String, sync: Bool, passphrase: String?) {
        var p: [String: Any] = ["sync": sync]
        if let passphrase { p["passphrase"] = passphrase }
        guard let payload = try? JSONSerialization.data(withJSONObject: p) else { return }
        status = L("送っています…", "Sending…")
        queue.async { [weak self] in
            guard let self, let d = try? BoxSetupCrypto.request(boxPK: b.pk, nonce: b.nonce, code: code, payload: payload) else { return }
            self.sock?.send(d, to: b.addr)
        }
    }
}

struct BoxSetupView: View {
    @ObservedObject var model: BoxSetupModel
    let hasPassphrase: Bool
    @State private var pick = ""
    @State private var code = ""
    @State private var sync = true

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(L("箱の設定", "Box setup")).font(.headline)
            Text(L("箱の電源を入れてから 10 分以内に使います。箱の映像出力に出ている 6 桁の数字を入れてください。",
                   "Use it within 10 minutes of powering the box on. Type the 6-digit number shown on the box's video output."))
                .font(.caption).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
            if model.boxes.isEmpty {
                Text(L("設定待ちの箱を探しています…", "Looking for boxes in setup mode…")).foregroundColor(.secondary)
            } else {
                Picker(L("箱", "Box"), selection: $pick) {
                    ForEach(model.boxes) { Text($0.name).tag($0.id) }
                }
            }
            TextField("123456", text: $code).textFieldStyle(.roundedBorder).frame(width: 120)
            Picker("", selection: $sync) { Text("Sync").tag(true); Text("No-Sync").tag(false) }.pickerStyle(.segmented).frame(width: 200)
            if sync && !hasPassphrase { Text(L("先にこの Mac の合言葉を決めてください（Sync 設定）", "Set this Mac's passphrase first (Sync Settings)")).foregroundColor(.orange) }
            HStack {
                Spacer()
                Button(L("箱に送る", "Send to the box")) {
                    guard let b = model.boxes.first(where: { $0.id == (pick.isEmpty ? model.boxes.first?.id : pick) }) else { return }
                    model.send(to: b, code: code.trimmingCharacters(in: .whitespaces), sync: sync,
                               passphrase: sync ? SyncPassphrase.load().map { SyncPassphrase.display($0) } : nil)
                }
                .disabled(model.boxes.isEmpty || code.count != 6 || (sync && !hasPassphrase))
            }
            if !model.status.isEmpty { Text(model.status).font(.callout) }
        }
        .padding(20).frame(width: 380)
    }
}

extension AppModel {
    func showBoxSetupWindow() {
        let m = BoxSetupModel()
        m.start()
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 380, height: 300), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        w.isReleasedWhenClosed = false
        w.contentView = NSHostingView(rootView: BoxSetupView(model: m, hasPassphrase: hasPassphrase))
        w.title = L("箱の設定", "Box setup")
        NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: w, queue: .main) { _ in m.stop() }
        w.center()
        raisePanel(w)
        w.makeKeyAndOrderFront(nil)
        boxSetupWindow = w
    }
}
