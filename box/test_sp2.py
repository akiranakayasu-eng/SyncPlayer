import json, os, sys, unittest
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sp2

VEC = json.load(open(os.path.join(os.path.dirname(__file__), "..", "docs", "design", "sync2-vectors.json")))
H = bytes.fromhex


class Sp2Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.keys = sp2.derive(VEC["passphrase"])

    def test_keys(self):
        self.assertEqual(self.keys["K"].hex(), VEC["pbkdf2"]["K"])
        self.assertEqual(self.keys["k_auth"].hex(), VEC["hkdf"]["K_auth(info=auth)"])
        self.assertEqual(self.keys["k_aead"].hex(), VEC["hkdf"]["K_aead(info=aead)"])
        self.assertEqual(self.keys["room"].hex(), VEC["hkdf"]["room(info=room,8)"])

    def test_udp(self):
        u = VEC["udp"]
        d = sp2.seal(self.keys, H(u["sender"]), u["n"], u["body_utf8"].encode())
        self.assertEqual(d.hex(), u["datagram"])
        self.assertEqual(sp2.open_datagram(self.keys, d), (H(u["sender"]), u["n"], u["body_utf8"].encode()))
        bad = bytearray(d); bad[-1] ^= 1
        self.assertIsNone(sp2.open_datagram(self.keys, bytes(bad)))
        other = sp2.derive("AAAA-BBBB-CC", 1000)
        self.assertIsNone(sp2.open_datagram(other, d))

    def test_tcp(self):
        t = VEC["tcp"]; c, s = H(t["c"]), H(t["s"])
        self.assertEqual(sp2.server_proof(self.keys, c, s).hex(), t["srv_proof"])
        self.assertEqual(sp2.client_proof(self.keys, c, s).hex(), t["cli_proof"])
        ks = sp2.session_key(self.keys, c, s)
        self.assertEqual(ks.hex(), t["K_s(info=c||s)"])
        rec = sp2.seal_record(ks, 0, t["plaintext_utf8"].encode())
        self.assertEqual(rec.hex(), t["record0"])
        self.assertEqual(sp2.open_record(ks, 0, rec[4:]), t["plaintext_utf8"].encode())
        with self.assertRaises(Exception):
            sp2.open_record(ks, 1, rec[4:])


if __name__ == "__main__":
    unittest.main()


class NetTests(unittest.TestCase):
    def test_receiver_rejects_replay_and_other_room(self):
        a = sp2.derive("K7QM-4XNP-R2", 1000)
        b = sp2.derive("AAAA-BBBB-CC", 1000)
        s = sp2.Sender()
        d1 = sp2.seal(a, s.id, s.next(), b'{"k":"b"}')
        d2 = sp2.seal(a, s.id, s.next(), b'{"k":"b"}')
        r = sp2.Receiver(a)
        self.assertEqual(r.unwrap(d1), b'{"k":"b"}')
        self.assertIsNone(r.unwrap(d1))
        self.assertEqual(r.unwrap(d2), b'{"k":"b"}')
        self.assertIsNone(r.unwrap(d1))
        self.assertIsNone(sp2.Receiver(b).unwrap(d2))
        self.assertIsNone(r.unwrap(b'{"k":"b"}'))

    def test_tunnel(self):
        import socket, threading
        keys = sp2.derive("K7QM-4XNP-R2", 1000)
        a, b = socket.socketpair()
        big = bytes(i & 0xFF for i in range(200_000))
        out = {}

        def serve():
            c = sp2.server_wrap(b, keys)
            out["hello"] = sp2._read_exact(c, 5)
            c.sendall(big)
            c.close()
        t = threading.Thread(target=serve); t.start()
        io = sp2.client_wrap(a, keys)
        io.sendall(b"hello")
        got = sp2._read_exact(io, len(big))
        t.join(5)
        self.assertEqual(out["hello"], b"hello")
        self.assertEqual(got, big)

    def test_tunnel_other_room(self):
        import socket, threading
        a, b = socket.socketpair()
        res = {}
        def serve():
            res["s"] = sp2.server_wrap(b, sp2.derive("K7QM-4XNP-R2", 1000))
            if res["s"] is None:
                b.close()                       # what a caller does on a failed handshake
        t = threading.Thread(target=serve)
        t.start()
        res["c"] = sp2.client_wrap(a, sp2.derive("AAAA-BBBB-CC", 1000))
        t.join(5)
        self.assertIsNone(res["s"])
        self.assertIsNone(res["c"])
