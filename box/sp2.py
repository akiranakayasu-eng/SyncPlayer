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


# ---------------------------------------------------------------- session (UDP) and tunnel (TCP)
import os
import socket
import threading
import time

SESSION = None      # the room this process speaks in (None = protocol 1); set once at launch
RECEIVER = None


def set_session(passphrase):
    global SESSION, RECEIVER
    SESSION = derive(passphrase) if passphrase else None
    RECEIVER = Receiver(SESSION) if SESSION else None
    return SESSION


class Sender:
    """One per socket: the counter counts wall-clock microseconds, so it never goes back across restarts."""

    def __init__(self):
        self.id = os.urandom(8)
        self.n = 0
        self.lock = threading.Lock()

    def next(self):
        with self.lock:
            self.n = max(self.n + 1, int(time.time() * 1_000_000))
            return self.n


class Receiver:
    """Remembers the last counter per sender id; rejects replays."""

    def __init__(self, keys):
        self.keys = keys
        self.last = {}
        self.lock = threading.Lock()

    def unwrap(self, datagram):
        o = open_datagram(self.keys, datagram)
        if o is None:
            return None
        sender, n, body = o
        with self.lock:
            if n <= self.last.get(sender, -1):
                return None
            if len(self.last) > 512:
                self.last.clear()
            self.last[sender] = n
        return body


def _read_exact(s, n):
    buf = b""
    while len(buf) < n:
        chunk = s.recv(n - len(buf))
        if not chunk:
            return None
        buf += chunk
    return buf


def _start_tunnel(outer, key, send_dir, recv_dir):
    app, relay = socket.socketpair()
    outer = outer.dup()             # the relay keeps its own copy: the caller may close its socket at once
    outer.settimeout(120)

    def outer_to_app():
        counter = 0
        try:
            while True:
                head = _read_exact(outer, 4)
                if head is None:
                    break
                n = struct.unpack(">I", head)[0]
                if not 16 <= n <= 64 * 1024 + 16:
                    break
                body = _read_exact(outer, n)
                if body is None:
                    break
                relay.sendall(open_record(key, counter, body, recv_dir))
                counter += 1
        except Exception:
            pass
        try:
            relay.shutdown(socket.SHUT_WR)
        except OSError:
            pass

    def app_to_outer():
        counter = 0
        try:
            while True:
                data = relay.recv(60 * 1024)
                if not data:
                    break
                outer.sendall(seal_record(key, counter, data, send_dir))
                counter += 1
        except Exception:
            pass
        try:
            outer.shutdown(socket.SHUT_WR)
        except OSError:
            pass

    threading.Thread(target=outer_to_app, daemon=True).start()
    threading.Thread(target=app_to_outer, daemon=True).start()
    return app


def client_wrap(outer, keys=None):
    """The plain end of an encrypted tunnel over the connected socket `outer`; None when the handshake fails.
    With no session it returns `outer` itself (protocol 1)."""
    keys = keys or SESSION
    if keys is None:
        return outer
    try:
        outer.settimeout(3)
        c = os.urandom(16)
        outer.sendall(b"SP2T" + keys["room"] + c)
        sv = _read_exact(outer, 32)
        if sv is None or not hmac.compare_digest(sv[16:], server_proof(keys, c, sv[:16])):
            return None
        outer.sendall(client_proof(keys, c, sv[:16]))
        return _start_tunnel(outer, session_key(keys, c, sv[:16]), 0, 1)
    except OSError:
        return None


def server_wrap(outer, keys=None):
    """Server side (used by tests and, later, a Pi that serves)."""
    keys = keys or SESSION
    if keys is None:
        return outer
    try:
        outer.settimeout(3)
        hello = _read_exact(outer, 28)
        if hello is None or hello[:4] != b"SP2T" or hello[4:12] != keys["room"]:
            return None
        c, s = hello[12:], os.urandom(16)
        outer.sendall(s + server_proof(keys, c, s))
        proof = _read_exact(outer, 16)
        if proof is None or not hmac.compare_digest(proof, client_proof(keys, c, s)):
            return None
        return _start_tunnel(outer, session_key(keys, c, s), 1, 0)
    except OSError:
        return None
