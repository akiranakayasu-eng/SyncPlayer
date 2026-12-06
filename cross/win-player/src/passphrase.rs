//! The room's passphrase on this PC (protocol 2, docs/design/sync-onoff-passphrase.md §3; Mac SyncPassphrase.swift keeps
//! it in the Keychain). Kept in %APPDATA%\SyncPlayer\passphrase.bin, sealed with Windows DPAPI for this user, so the
//! file alone (a copied disk, a backup) does not give it away. 合言葉は DPAPI で包んだファイルに置く。
use std::path::PathBuf;
use syncplayer_proto::sp2;

fn file() -> Option<PathBuf> {
    // tests never read or write this PC's own passphrase (on NAKA-MOUSE a kept one changed what the Sync window shows)
    if cfg!(test) { return Some(std::env::temp_dir().join(format!("syncplayer-test-{}", std::process::id())).join("passphrase.bin")); }
    let base = std::env::var_os("APPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("SyncPlayer").join("passphrase.bin"))
}

/// True when `s` is 10 letters or digits after removing hyphens and spaces (the Mac's isValid).
pub fn is_valid(s: &str) -> bool {
    let n = sp2::normalize(s);
    n.chars().count() == 10 && n.chars().all(|c| c.is_ascii_alphanumeric())
}

/// "K7QM-4XNP-R2"
pub fn display(normalized: &str) -> String {
    let a: Vec<char> = normalized.chars().collect();
    if a.len() != 10 { return normalized.to_string(); }
    format!("{}-{}-{}", a[0..4].iter().collect::<String>(), a[4..8].iter().collect::<String>(), a[8..10].iter().collect::<String>())
}

/// A new room's passphrase, as shown (XXXX-XXXX-XX).
pub fn generate() -> String { syncplayer_proto::sp2_net::generate_passphrase() }

/// Whether a passphrase is kept on this PC.
pub fn exists() -> bool { file().is_some_and(|f| f.is_file()) }

/// The kept passphrase (normalized), or None.
pub fn load() -> Option<String> {
    let sealed = std::fs::read(file()?).ok()?;
    let plain = dpapi::unseal(&sealed)?;
    let s = String::from_utf8(plain).ok()?;
    is_valid(&s).then(|| sp2::normalize(&s))
}

/// Keeps `pass` (normalized) on this PC; false when it is not a valid passphrase or cannot be written.
pub fn save(pass: &str) -> bool {
    if !is_valid(pass) { return false; }
    let (Some(f), Some(sealed)) = (file(), dpapi::seal(sp2::normalize(pass).as_bytes())) else { return false };
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    let tmp = f.with_extension("bin.tmp");
    std::fs::write(&tmp, sealed).is_ok() && std::fs::rename(&tmp, &f).is_ok()
}

/// The passphrase for this launch: --passphrase when valid (not saved), else the kept one.
pub fn for_launch(arg: Option<&str>) -> Option<String> {
    arg.filter(|a| is_valid(a)).map(sp2::normalize).or_else(load)
}

#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;
    #[repr(C)]
    struct Blob { len: u32, data: *mut u8 }
    const UI_FORBIDDEN: u32 = 0x1;
    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(input: *const Blob, descr: *const u16, entropy: *const Blob, reserved: *mut c_void, prompt: *mut c_void, flags: u32, out: *mut Blob) -> i32;
        fn CryptUnprotectData(input: *const Blob, descr: *mut *mut u16, entropy: *const Blob, reserved: *mut c_void, prompt: *mut c_void, flags: u32, out: *mut Blob) -> i32;
    }
    unsafe extern "system" { fn LocalFree(mem: *mut c_void) -> *mut c_void; }

    fn take(out: Blob) -> Vec<u8> {
        let v = unsafe { std::slice::from_raw_parts(out.data, out.len as usize) }.to_vec();
        unsafe { LocalFree(out.data as *mut c_void) };
        v
    }
    pub fn seal(plain: &[u8]) -> Option<Vec<u8>> {
        let input = Blob { len: plain.len() as u32, data: plain.as_ptr() as *mut u8 };
        let mut out = Blob { len: 0, data: std::ptr::null_mut() };
        let ok = unsafe { CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), UI_FORBIDDEN, &mut out) };
        (ok != 0).then(|| take(out))
    }
    pub fn unseal(sealed: &[u8]) -> Option<Vec<u8>> {
        let input = Blob { len: sealed.len() as u32, data: sealed.as_ptr() as *mut u8 };
        let mut out = Blob { len: 0, data: std::ptr::null_mut() };
        let ok = unsafe { CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), UI_FORBIDDEN, &mut out) };
        (ok != 0).then(|| take(out))
    }
}

/// Not Windows (checks on other machines only): kept as it is.
#[cfg(not(windows))]
mod dpapi {
    pub fn seal(plain: &[u8]) -> Option<Vec<u8>> { Some(plain.to_vec()) }
    pub fn unseal(sealed: &[u8]) -> Option<Vec<u8>> { Some(sealed.to_vec()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_passphrase_is_checked_shown_and_sealed() {
        assert!(is_valid("K7QM-4XNP-R2"));
        assert!(is_valid("k7qm 4xnp r2"));
        assert!(!is_valid("K7QM-4XNP"));
        assert!(!is_valid("K7QM-4XNP-R2X"));
        assert!(!is_valid("K7QM-4XNP-R!"));
        assert_eq!(display("K7QM4XNPR2"), "K7QM-4XNP-R2");
        let g = generate();
        assert!(is_valid(&g));
        assert_eq!(display(&sp2::normalize(&g)), g);
        // DPAPI round trip, and the sealed bytes are not the passphrase itself (on Windows)
        let sealed = dpapi::seal(b"K7QM4XNPR2").unwrap();
        assert_eq!(dpapi::unseal(&sealed).unwrap(), b"K7QM4XNPR2");
        if cfg!(windows) { assert!(!sealed.windows(10).any(|w| w == b"K7QM4XNPR2")); }
        // --passphrase wins when valid, and is normalized
        assert_eq!(for_launch(Some("k7qm-4xnp-r2")).as_deref(), Some("K7QM4XNPR2"));
    }
}
