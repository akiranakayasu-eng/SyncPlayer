"""Setup mode for a box with no screen of its own to type on (docs/design/sync-onoff-passphrase.md §6, Akira 2026-12-06).

For 10 minutes after power-up the box shows a 6-digit number on its video output and listens on UDP 47803. A Mac's
Sync Settings ▸ Box setup picks the box, takes that number, and sends Sync / No-Sync and the passphrase. 3 wrong numbers
close setup mode; so does a completed setup and the 10 minutes. Outside setup mode port 47803 is closed.

箱の設定待ち: 電源を入れてから 10 分だけ、映像出力に 6 桁の数字を出し、UDP 47803 で待つ。
Message formats (JSON, UDP):
  box -> broadcast every 2 s : {"k":"su","name":..,"pk":hex(32),"n":hex(16)}
  Mac -> box                 : {"k":"sq","epk":hex(32),"n":hex(16),"ct":hex}   ct = ChaCha20-Poly1305(key, nonce = 12 zero
                               bytes, JSON {"sync":bool,"passphrase":"XXXX-XXXX-XX"})
                               key = HKDF-SHA256(salt = 32 zero bytes, ikm = X25519(epk_priv, pk) ‖ dk, info "syncplayer-setup", 32)
                               dk  = PBKDF2-HMAC-SHA256(code ascii, salt "syncplayer-setup" ‖ n, 300000, 32)
  box -> sender              : {"k":"sa","ok":true}  or  {"k":"sa","ok":false,"left":N}
"""
import hashlib
import hmac
import json
import os
import secrets
import socket
import threading
import time

PORT = 47803
WINDOW = 600.0
MAX_WRONG = 3
ITERATIONS = 300_000
INFO = b"syncplayer-setup"


def _hkdf(ikm: bytes, info: bytes, n: int = 32) -> bytes:
    prk = hmac.new(b"\0" * 32, ikm, hashlib.sha256).digest()
    return hmac.new(prk, info + b"\x01", hashlib.sha256).digest()[:n]


def _key(shared: bytes, code: str, nonce: bytes, iterations: int = ITERATIONS) -> bytes:
    dk = hashlib.pbkdf2_hmac("sha256", code.encode(), INFO + nonce, iterations, 32)
    return _hkdf(shared + dk, INFO)


def make_request(box_pk: bytes, nonce: bytes, code: str, payload: dict, iterations: int = ITERATIONS) -> dict:
    """What the Mac sends (reference for the Swift side and the tests)."""
    from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey, X25519PublicKey
    from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
    from cryptography.hazmat.primitives import serialization as ser
    eph = X25519PrivateKey.generate()
    shared = eph.exchange(X25519PublicKey.from_public_bytes(box_pk))
    key = _key(shared, code, nonce, iterations)
    ct = ChaCha20Poly1305(key).encrypt(b"\0" * 12, json.dumps(payload).encode(), None)
    epk = eph.public_key().public_bytes(ser.Encoding.Raw, ser.PublicFormat.Raw)
    return {"k": "sq", "epk": epk.hex(), "n": nonce.hex(), "ct": ct.hex()}


class SetupMode:
    def __init__(self, name: str, broadcast: str, on_apply, show_code=None, window: float = WINDOW,
                 iterations: int = ITERATIONS, port: int = PORT, log=lambda *a: None) -> None:
        from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey
        from cryptography.hazmat.primitives import serialization as ser
        self.name, self.broadcast, self.on_apply, self.log = name, broadcast, on_apply, log
        self.window, self.iterations, self.port = window, iterations, port
        self.priv = X25519PrivateKey.generate()
        self.pk = self.priv.public_key().public_bytes(ser.Encoding.Raw, ser.PublicFormat.Raw)
        self.nonce = os.urandom(16)
        self.code = "%06d" % secrets.randbelow(1_000_000)       # random at every start; never stored, never broadcast
        self.wrong = 0
        self.open = True
        self.deadline = time.monotonic() + window
        self.last_try = 0.0
        self.sock = None
        self.stop_event = threading.Event()
        if show_code:
            show_code(self.code)

    def closed(self) -> bool:
        return not self.open or time.monotonic() > self.deadline

    def close(self) -> None:
        self.open = False
        self.stop_event.set()
        if self.sock is not None:
            try:
                self.sock.close()
            except OSError:
                pass

    def announcement(self) -> bytes:
        return json.dumps({"k": "su", "name": self.name, "pk": self.pk.hex(), "n": self.nonce.hex()},
                          separators=(",", ":")).encode()

    def handle(self, data: bytes, now: float = None) -> dict:
        """One datagram from a Mac. Returns the answer to send ({} = stay silent)."""
        from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PublicKey
        from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
        now = time.monotonic() if now is None else now
        if self.closed():
            return {}
        try:
            m = json.loads(data)
            epk, n, ct = bytes.fromhex(m["epk"]), bytes.fromhex(m["n"]), bytes.fromhex(m["ct"])
            if m.get("k") != "sq" or len(epk) != 32 or n != self.nonce or not 17 <= len(ct) <= 600:
                return {}
        except (ValueError, KeyError, TypeError):
            return {}
        if now - self.last_try < 1.0:                               # more than one try a second is ignored
            return {}
        self.last_try = now
        try:
            shared = self.priv.exchange(X25519PublicKey.from_public_bytes(epk))
            plain = ChaCha20Poly1305(_key(shared, self.code, self.nonce, self.iterations)).decrypt(b"\0" * 12, ct, None)
            cfg = json.loads(plain)
            if not isinstance(cfg, dict):
                raise ValueError("not an object")
        except Exception:
            self.wrong += 1
            left = MAX_WRONG - self.wrong
            self.log("setup mode: wrong number,", left, "left")
            if left <= 0:
                self.close()
            return {"k": "sa", "ok": False, "left": max(left, 0)}
        self.on_apply(cfg)
        self.close()
        return {"k": "sa", "ok": True}

    def start(self) -> None:
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        self.sock.bind(("0.0.0.0", self.port))
        self.sock.settimeout(0.5)
        threading.Thread(target=self._run, daemon=True, name="setup-mode").start()

    def _run(self) -> None:
        nxt = 0.0
        while not self.closed():
            now = time.monotonic()
            if now >= nxt:
                nxt = now + 2.0
                try:
                    self.sock.sendto(self.announcement(), (self.broadcast, self.port))
                except OSError:
                    pass
            try:
                data, addr = self.sock.recvfrom(2048)
            except socket.timeout:
                continue
            except OSError:
                break
            ans = self.handle(data)
            if ans:
                try:
                    self.sock.sendto(json.dumps(ans).encode(), addr)
                except OSError:
                    pass
        self.close()
        self.log("setup mode closed")
