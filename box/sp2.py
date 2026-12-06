"""Protocol 2 (passphrase) crypto parts for the Pi box. Parts only; not wired into syncbox.py yet.
プロトコル 2（合言葉）の暗号部品（箱用）。syncbox.py にはまだ組み込まない。
Spec: docs/design/sync-onoff-passphrase.md; vectors: docs/design/sync2-vectors.json."""
import hashlib, hmac, struct


def normalize(p):
    return p.replace("-", "").replace(" ", "").upper()


def hkdf(key, info, n=32):
    prk = hmac.new(b"\0" * 32, key, hashlib.sha256).digest()
    t, out, i = b"", b"", 1
    while len(out) < n:
        t = hmac.new(prk, t + info + bytes([i]), hashlib.sha256).digest()
        out += t
        i += 1
    return out[:n]


def derive(passphrase, iterations=600000):
    k = hashlib.pbkdf2_hmac("sha256", normalize(passphrase).encode(), b"syncplayer-v2", iterations, 32)
    return {"K": k, "k_auth": hkdf(k, b"auth"), "k_aead": hkdf(k, b"aead"), "room": hkdf(k, b"room", 8)}


def _tag(k_auth, data):
    return hmac.new(k_auth, data, hashlib.sha256).digest()[:16]


def seal(keys, sender, n, body):
    head = b"SP2" + keys["room"] + sender + struct.pack(">Q", n)
    return head + _tag(keys["k_auth"], head + body) + body


def open_datagram(keys, d):
    """Return (sender, n, body) or None (malformed / other room / bad tag)."""
    if len(d) < 43 or d[:3] != b"SP2" or d[3:11] != keys["room"]:
        return None
    head, tag, body = d[:27], d[27:43], d[43:]
    if not hmac.compare_digest(_tag(keys["k_auth"], head + body), tag):
        return None
    return d[11:19], struct.unpack(">Q", d[19:27])[0], body


def server_proof(keys, c, s):
    return _tag(keys["k_auth"], b"srv" + c + s)


def client_proof(keys, c, s):
    return _tag(keys["k_auth"], b"cli" + c + s)


def session_key(keys, c, s):
    return hkdf(keys["k_aead"], c + s, 32)


def _aead(key):
    from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
    return ChaCha20Poly1305(key)


def _nonce(counter, direction=0):
    """4-byte BE direction (0 = client to server, 1 = server to client) + 8-byte BE counter."""
    return struct.pack(">I", direction) + struct.pack(">Q", counter)


def seal_record(key, counter, plain, direction=0):
    ct = _aead(key).encrypt(_nonce(counter, direction), plain, None)
    return struct.pack(">I", len(ct)) + ct


def open_record(key, counter, ct, direction=0):
    """ct = ciphertext+tag (without the 4-byte length). Raises on tampering."""
    return _aead(key).decrypt(_nonce(counter, direction), ct, None)
