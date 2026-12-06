//! Protocol 2 (passphrase) crypto parts. Parts only; not wired into the beacon/TCP code yet.
//! プロトコル 2（合言葉）の暗号部品。通信にはまだ組み込まない。
//! Spec: docs/design/sync-onoff-passphrase.md §3–5. Vectors: docs/design/sync2-vectors.json.
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

pub struct Keys {
    pub k_auth: [u8; 32],
    pub k_aead: [u8; 32],
    pub room: [u8; 8],
}

pub fn normalize(p: &str) -> String {
    p.chars().filter(|c| *c != '-' && *c != ' ').collect::<String>().to_uppercase()
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut m = <HmacSha256 as Mac>::new_from_slice(key).expect("hmac key");
    for p in parts {
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

/// HKDF-SHA256, salt = 32 zero bytes, `n` <= 32 output bytes.
pub fn hkdf(key: &[u8], info: &[u8], n: usize) -> Vec<u8> {
    let prk = hmac(&[0u8; 32], &[key]);
    let t1 = hmac(&prk, &[info, &[1u8]]);
    t1[..n.min(32)].to_vec()
}

pub fn pbkdf2_key(passphrase: &str, iterations: u32) -> [u8; 32] {
    let mut k = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<Sha256>(normalize(passphrase).as_bytes(), b"syncplayer-v2", iterations, &mut k);
    k
}

pub fn derive(passphrase: &str, iterations: u32) -> Keys {
    let k = pbkdf2_key(passphrase, iterations);
    let mut keys = Keys { k_auth: [0; 32], k_aead: [0; 32], room: [0; 8] };
    keys.k_auth.copy_from_slice(&hkdf(&k, b"auth", 32));
    keys.k_aead.copy_from_slice(&hkdf(&k, b"aead", 32));
    keys.room.copy_from_slice(&hkdf(&k, b"room", 8));
    keys
}

fn tag16(k_auth: &[u8; 32], parts: &[&[u8]]) -> [u8; 16] {
    let full = hmac(k_auth, parts);
    let mut t = [0u8; 16];
    t.copy_from_slice(&full[..16]);
    t
}

/// "SP2" | room(8) | sender(8) | n(8, BE) | tag(16) | body
pub fn seal(k: &Keys, sender: &[u8; 8], n: u64, body: &[u8]) -> Vec<u8> {
    let mut head = Vec::with_capacity(27);
    head.extend_from_slice(b"SP2");
    head.extend_from_slice(&k.room);
    head.extend_from_slice(sender);
    head.extend_from_slice(&n.to_be_bytes());
    let tag = tag16(&k.k_auth, &[&head, body]);
    let mut out = head;
    out.extend_from_slice(&tag);
    out.extend_from_slice(body);
    out
}

pub struct Opened {
    pub sender: [u8; 8],
    pub n: u64,
    pub body: Vec<u8>,
}

/// None when malformed, another room, or the tag does not match. The caller keeps the last `n` per sender.
pub fn open(k: &Keys, d: &[u8]) -> Option<Opened> {
    if d.len() < 43 || &d[..3] != b"SP2" || d[3..11] != k.room {
        return None;
    }
    let (head, tag, body) = (&d[..27], &d[27..43], &d[43..]);
    let mut m = <HmacSha256 as Mac>::new_from_slice(&k.k_auth).ok()?;
    m.update(head);
    m.update(body);
    m.verify_truncated_left(tag).ok()?;
    let mut sender = [0u8; 8];
    sender.copy_from_slice(&d[11..19]);
    let mut nb = [0u8; 8];
    nb.copy_from_slice(&d[19..27]);
    Some(Opened { sender, n: u64::from_be_bytes(nb), body: body.to_vec() })
}

pub fn server_proof(k: &Keys, c: &[u8], s: &[u8]) -> [u8; 16] {
    tag16(&k.k_auth, &[b"srv", c, s])
}
pub fn client_proof(k: &Keys, c: &[u8], s: &[u8]) -> [u8; 16] {
    tag16(&k.k_auth, &[b"cli", c, s])
}
pub fn session_key(k: &Keys, c: &[u8], s: &[u8]) -> [u8; 32] {
    let mut info = c.to_vec();
    info.extend_from_slice(s);
    let mut out = [0u8; 32];
    out.copy_from_slice(&hkdf(&k.k_aead, &info, 32));
    out
}

/// 4-byte BE direction (0 = client to server, 1 = server to client) + 8-byte BE counter.
fn nonce(direction: u32, counter: u64) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[..4].copy_from_slice(&direction.to_be_bytes());
    n[4..].copy_from_slice(&counter.to_be_bytes());
    n
}

/// Record = 4-byte BE length of (ciphertext+tag) | ciphertext | tag.
pub fn seal_record(key: &[u8; 32], direction: u32, counter: u64, plain: &[u8]) -> Vec<u8> {
    let c = ChaCha20Poly1305::new(Key::from_slice(key));
    let ct = c.encrypt(Nonce::from_slice(&nonce(direction, counter)), plain).expect("encrypt");
    let mut out = (ct.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(&ct);
    out
}

/// `ct` = ciphertext + tag (without the 4-byte length). None on tampering or a wrong counter.
pub fn open_record(key: &[u8; 32], direction: u32, counter: u64, ct: &[u8]) -> Option<Vec<u8>> {
    let c = ChaCha20Poly1305::new(Key::from_slice(key));
    c.decrypt(Nonce::from_slice(&nonce(direction, counter)), ct).ok()
}
