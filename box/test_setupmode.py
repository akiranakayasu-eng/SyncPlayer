import os, sys, unittest
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import setupmode as sm

IT = 1000


def mode(applied, **kw):
    return sm.SetupMode("box-1", "255.255.255.255", applied.append, iterations=IT, **kw)


def req(m, code, payload):
    return __import__("json").dumps(sm.make_request(m.pk, m.nonce, code, payload, IT)).encode()


class SetupModeTests(unittest.TestCase):
    def test_right_number_applies_once_and_closes(self):
        got = []
        m = mode(got)
        self.assertRegex(m.code, r"^\d{6}$")
        a = m.handle(req(m, m.code, {"sync": True, "passphrase": "K7QM-4XNP-R2"}), now=10.0)
        self.assertTrue(a["ok"])
        self.assertEqual(got, [{"sync": True, "passphrase": "K7QM-4XNP-R2"}])
        self.assertTrue(m.closed())
        self.assertEqual(m.handle(req(m, m.code, {"sync": False}), now=20.0), {})
        self.assertEqual(len(got), 1)

    def test_three_wrong_numbers_close(self):
        got = []
        m = mode(got)
        wrong = "%06d" % ((int(m.code) + 1) % 1_000_000)
        for i, left in enumerate((2, 1, 0)):
            a = m.handle(req(m, wrong, {"sync": True}), now=10.0 + 2 * i)
            self.assertEqual(a, {"k": "sa", "ok": False, "left": left})
        self.assertTrue(m.closed())
        self.assertEqual(m.handle(req(m, m.code, {"sync": True}), now=30.0), {})
        self.assertEqual(got, [])

    def test_faster_than_one_try_a_second_is_ignored(self):
        m = mode([])
        wrong = "%06d" % ((int(m.code) + 1) % 1_000_000)
        self.assertFalse(m.handle(req(m, wrong, {}), now=10.0)["ok"])
        self.assertEqual(m.handle(req(m, wrong, {}), now=10.3), {})
        self.assertEqual(m.wrong, 1)

    def test_window_ends(self):
        m = mode([], window=-1.0)
        self.assertTrue(m.closed())
        self.assertEqual(m.handle(req(m, m.code, {}), now=10.0), {})

    def test_announcement_never_carries_the_number(self):
        m = mode([])
        self.assertNotIn(m.code.encode(), m.announcement())


if __name__ == "__main__":
    unittest.main()


class VectorTests(unittest.TestCase):
    def test_vector_matches(self):
        import json
        from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey
        from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
        v = json.load(open(os.path.join(os.path.dirname(__file__), "..", "docs", "design", "box-setup-vector.json")))
        box = X25519PrivateKey.from_private_bytes(bytes.fromhex(v["box_priv"]))
        from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PublicKey
        shared = box.exchange(X25519PublicKey.from_public_bytes(bytes.fromhex(v["epk"])))
        key = sm._key(shared, v["code"], bytes.fromhex(v["n"]))
        self.assertEqual(ChaCha20Poly1305(key).decrypt(b"\0" * 12, bytes.fromhex(v["ct"]), None), v["payload"].encode())
