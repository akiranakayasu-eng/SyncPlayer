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
