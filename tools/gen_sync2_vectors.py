#!/usr/bin/env python3
"""Generate docs/design/sync2-vectors.json (protocol 2 test vectors).
Reference for Mac / Windows / iOS / Pi. See docs/design/sync-onoff-passphrase.md."""
import hashlib, hmac, json, struct, sys
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305

def normalize(p): return p.replace("-", "").replace(" ", "").upper()
def hkdf(key, info, n=32):
    prk = hmac.new(b"\0"*32, key, hashlib.sha256).digest()      # salt = 32 zero bytes
    t, out, i = b"", b"", 1
    while len(out) < n:
        t = hmac.new(prk, t + info + bytes([i]), hashlib.sha256).digest(); out += t; i += 1
    return out[:n]

PASS = "K7QM-4XNP-R2"
K = hashlib.pbkdf2_hmac("sha256", normalize(PASS).encode(), b"syncplayer-v2", 600000, 32)
K_auth, K_aead = hkdf(K, b"auth"), hkdf(K, b"aead")
room = hkdf(K, b"room", 8)
sender = bytes.fromhex("0102030405060708")
n = 1733472000123456
body = b'{"k":"b","s":1.5}'
head = b"SP2" + room + sender + struct.pack(">Q", n)
tag = hmac.new(K_auth, head + body, hashlib.sha256).digest()[:16]
datagram = head + tag + body
c, s = bytes(range(16)), bytes(range(16, 32))
srv = hmac.new(K_auth, b"srv" + c + s, hashlib.sha256).digest()[:16]
cli = hmac.new(K_auth, b"cli" + c + s, hashlib.sha256).digest()[:16]
K_s = hkdf(K_aead, c + s, 32)
pt = b"GET /show HTTP/1.1\r\n\r\n"
nonce0 = b"\0"*4 + struct.pack(">Q", 0)                          # 12 bytes: 4 zero + 8-byte BE counter
ct0 = ChaCha20Poly1305(K_s).encrypt(nonce0, pt, None)
h = lambda b: b.hex()
out = {
 "_doc": "Protocol 2 vectors. HKDF-SHA256 salt = 32 zero bytes, info as given. Record = 4-byte BE length of ciphertext + ciphertext(incl. 16-byte tag); nonce = 4 zero bytes + 8-byte BE counter starting at 0.",
 "passphrase": PASS, "normalized": normalize(PASS),
 "pbkdf2": {"salt": "syncplayer-v2", "iterations": 600000, "K": h(K)},
 "hkdf": {"K_auth(info=auth)": h(K_auth), "K_aead(info=aead)": h(K_aead), "room(info=room,8)": h(room)},
 "udp": {"sender": h(sender), "n": n, "body_utf8": body.decode(), "tag16": h(tag), "datagram": h(datagram)},
 "tcp": {"c": h(c), "s": h(s), "srv_proof": h(srv), "cli_proof": h(cli), "K_s(info=c||s)": h(K_s),
         "plaintext_utf8": pt.decode(), "record0": h(struct.pack(">I", len(ct0)) + ct0)},
}
json.dump(out, sys.stdout, indent=1, ensure_ascii=False); print()
