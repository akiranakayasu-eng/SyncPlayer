import XCTest
import CryptoKit
import Darwin
@testable import SyncPlayer

final class Sp2Tests: XCTestCase {
    func hex(_ s: String) -> Data {
        var d = Data(); var i = s.startIndex
        while i < s.endIndex { let j = s.index(i, offsetBy: 2); d.append(UInt8(s[i..<j], radix: 16)!); i = j }
        return d
    }
    func str(_ d: Data) -> String { d.map { String(format: "%02x", $0) }.joined() }
    func raw(_ k: SymmetricKey) -> Data { k.withUnsafeBytes { Data($0) } }

    func testVectors() throws {
        let keys = Sp2.derive("K7QM-4XNP-R2")
        XCTAssertEqual(str(Sp2.pbkdf2("K7QM-4XNP-R2")), "5ebe1c39408aa521b985a21cd8c295cbec160711c74084667ffbe9acc88ada33")
        XCTAssertEqual(str(raw(keys.kAuth)), "f4c31e15b0e6531a2065af975efb0af618dd3ea32270a048923e535a05c92f3c")
        XCTAssertEqual(str(raw(keys.kAead)), "f32192d0c8fb3dfb0cb65d59d538e52e51975a0488fa1072a9192cb5c4aa1498")
        XCTAssertEqual(str(keys.room), "b4b1ff999ce86a81")
        let body = Data(#"{"k":"b","s":1.5}"#.utf8)
        let dg = Sp2.seal(keys, sender: hex("0102030405060708"), n: 1733472000123456, body: body)
        XCTAssertEqual(str(dg), "535032b4b1ff999ce86a8101020304050607080006289566cba240f70eaa84e2b10ea7d6b82cf681aae0a27b226b223a2262222c2273223a312e357d")
        let o = try XCTUnwrap(Sp2.open(keys, dg))
        XCTAssertEqual(o.n, 1733472000123456); XCTAssertEqual(o.body, body)
        var bad = dg; bad[bad.count - 1] ^= 1
        XCTAssertNil(Sp2.open(keys, bad))
        XCTAssertNil(Sp2.open(Sp2.derive("AAAA-BBBB-CC", iterations: 1000), dg))
        let c = hex("000102030405060708090a0b0c0d0e0f"), s = hex("101112131415161718191a1b1c1d1e1f")
        XCTAssertEqual(str(Sp2.serverProof(keys, c: c, s: s)), "ac2c782a73eb507f550abf1cee5383de")
        XCTAssertEqual(str(Sp2.clientProof(keys, c: c, s: s)), "4b54b5f2f3588929ea1596ab0bae9c9d")
        let ks = Sp2.sessionKey(keys, c: c, s: s)
        XCTAssertEqual(str(raw(ks)), "6b0782df141f9ed97c015d6423a274cc0d532f40d72d253f2acb91dd2e77ad35")
        let rec = try Sp2.sealRecord(ks, counter: 0, Data("GET /show HTTP/1.1\r\n\r\n".utf8))
        XCTAssertEqual(str(rec), "00000026095ebe379ca922aaf468fa7944249399044c24e0160f659fe55a505e0d1acb9ad224531887b8")
        XCTAssertEqual(try Sp2.openRecord(ks, counter: 0, rec.dropFirst(4)), Data("GET /show HTTP/1.1\r\n\r\n".utf8))
        XCTAssertThrowsError(try Sp2.openRecord(ks, counter: 1, rec.dropFirst(4)))
    }

    func testSessionRejectsReplayAndForeignRoom() {
        let a = Sp2Session(keys: Sp2.derive("K7QM-4XNP-R2", iterations: 1000))
        let b = Sp2Session(keys: Sp2.derive("AAAA-BBBB-CC", iterations: 1000))
        let sender = Sp2Session.Sender()
        let body = Data(#"{"k":"b"}"#.utf8)
        let d1 = a.wrap(body, from: sender), d2 = a.wrap(body, from: sender)
        XCTAssertEqual(a.unwrap(d1), body)
        XCTAssertNil(a.unwrap(d1), "replay")
        XCTAssertEqual(a.unwrap(d2), body)
        XCTAssertNil(a.unwrap(d1), "older counter")
        XCTAssertNil(b.unwrap(a.wrap(body, from: sender)), "other room")
        XCTAssertNil(a.unwrap(body), "protocol 1 datagram")
    }

    func testTunnelCarriesBytesBothWaysAndRejectsOtherRoom() throws {
        func pair() -> (Int32, Int32) { var p: [Int32] = [0, 0]; XCTAssertEqual(socketpair(AF_UNIX, SOCK_STREAM, 0, &p), 0); return (p[0], p[1]) }
        let good = Sp2Session(keys: Sp2.derive("K7QM-4XNP-R2", iterations: 1000))
        let other = Sp2Session(keys: Sp2.derive("AAAA-BBBB-CC", iterations: 1000))
        let (a, b) = pair()
        let big = Data((0..<200_000).map { UInt8($0 & 0xff) })     // more than one record
        let served = expectation(description: "served")
        DispatchQueue.global().async {
            guard let c = Sp2Tunnel.wrapServer(b, seconds: 5, session: good) else { XCTFail("server handshake"); served.fulfill(); return }
            let got = Sp2Tunnel.readExact(c, 5)
            XCTAssertEqual(got, Data("hello".utf8))
            XCTAssertTrue(Sp2Tunnel.writeAll(c, big))
            Darwin.close(c)
            served.fulfill()
        }
        let io = try XCTUnwrap(Sp2Tunnel.wrapClient(a, seconds: 5, session: good))
        XCTAssertTrue(Sp2Tunnel.writeAll(io, Data("hello".utf8)))
        XCTAssertEqual(Sp2Tunnel.readExact(io, big.count), big)
        Darwin.close(io)
        wait(for: [served], timeout: 10)

        // a peer of another room fails the handshake
        let (c1, c2) = pair()
        let bad = expectation(description: "bad")
        DispatchQueue.global().async {
            XCTAssertNil(Sp2Tunnel.wrapClient(c1, seconds: 2, session: other))
            bad.fulfill()
        }
        XCTAssertNil(Sp2Tunnel.wrapServer(c2, seconds: 2, session: good))
        Darwin.close(c2)
        wait(for: [bad], timeout: 10)
    }

    /// box/setupmode.py made this ct (docs/design/box-setup-vector.json); the Mac side must open it the way the box does.
    func testBoxSetupMatchesTheBoxVector() throws {
        let boxPriv = try Curve25519.KeyAgreement.PrivateKey(rawRepresentation: BoxSetupCrypto.unhex("0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20")!)
        let epk = try Curve25519.KeyAgreement.PublicKey(rawRepresentation: BoxSetupCrypto.unhex("5869aff450549732cbaaed5e5df9b30a6da31cb0e5742bad5ad4a1a768f1a67b")!)
        let shared = try boxPriv.sharedSecretFromKeyAgreement(with: epk).withUnsafeBytes { Data($0) }
        let key = BoxSetupCrypto.key(shared: shared, code: "123456", nonce: BoxSetupCrypto.unhex("000102030405060708090a0b0c0d0e0f")!)
        let ct = BoxSetupCrypto.unhex("2a048d30085073071de3931cd84cad896849ff17f29a32be734b110f86150c9948550ec0325d088ada46e0ccec617b4289bbbf91607c9897fc")!
        let box = try ChaChaPoly.SealedBox(nonce: ChaChaPoly.Nonce(data: Data(count: 12)), ciphertext: ct.dropLast(16), tag: ct.suffix(16))
        XCTAssertEqual(String(data: try ChaChaPoly.open(box, using: key), encoding: .utf8), #"{"sync":true,"passphrase":"K7QM-4XNP-R2"}"#)
        // and the request the Mac builds opens on the box side
        let eph = try Curve25519.KeyAgreement.PrivateKey(rawRepresentation: BoxSetupCrypto.unhex("2122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f40")!)
        let req = try BoxSetupCrypto.request(boxPK: BoxSetupCrypto.unhex("07a37cbc142093c8b755dc1b10e86cb426374ad16aa853ed0bdfc0b2b86d1c7c")!, nonce: BoxSetupCrypto.unhex("000102030405060708090a0b0c0d0e0f")!,
                                             code: "123456", payload: Data(#"{"sync":true,"passphrase":"K7QM-4XNP-R2"}"#.utf8), eph: eph)
        let m = try XCTUnwrap(JSONSerialization.jsonObject(with: req) as? [String: String])
        XCTAssertEqual(m["epk"], "5869aff450549732cbaaed5e5df9b30a6da31cb0e5742bad5ad4a1a768f1a67b")
        XCTAssertEqual(m["ct"], "2a048d30085073071de3931cd84cad896849ff17f29a32be734b110f86150c9948550ec0325d088ada46e0ccec617b4289bbbf91607c9897fc")
    }
}
