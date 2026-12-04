//! One SyncPlayer per PC (Akira 2026-12-03). As on the Mac (main.swift), a second start brings the
//! running one's windows to the front and quits.
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

/// Others may read the file (the pid in it), nobody else may write or delete it.
const SHARE_READ: u32 = 1;

/// The file held open until this process ends (a crash frees it too), with our pid in it. `Err`: another
/// process holds it, with that process' pid when it could be read. Other trouble lets the app start.
pub fn claim(path: &Path) -> Result<Option<std::fs::File>, Option<u32>> {
    match std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(SHARE_READ).open(path) {
        Ok(mut f) => {
            let _ = f.set_len(0).and_then(|()| write!(f, "{}", std::process::id())).and_then(|()| f.flush());
            Ok(Some(f))
        }
        // sharing violation / lock violation
        Err(e) if matches!(e.raw_os_error(), Some(32) | Some(33)) => Err(holder(path)),
        Err(_) => Ok(None),
    }
}

fn holder(path: &Path) -> Option<u32> {
    let mut text = String::new();
    // we must allow the writer that already has it open (read, write, delete)
    std::fs::OpenOptions::new().read(true).share_mode(7).open(path).ok()?.read_to_string(&mut text).ok()?;
    text.trim().parse().ok()
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(each: unsafe extern "system" fn(isize, isize) -> i32, data: isize) -> i32;
    fn GetWindowThreadProcessId(window: isize, pid: *mut u32) -> u32;
    fn IsWindowVisible(window: isize) -> i32;
    fn IsIconic(window: isize) -> i32;
    fn ShowWindow(window: isize, how: i32) -> i32;
    fn SetForegroundWindow(window: isize) -> i32;
}

struct Found { pid: u32, windows: Vec<isize> }

unsafe extern "system" fn each(window: isize, data: isize) -> i32 {
    let found = unsafe { &mut *(data as *mut Found) };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, &mut pid) };
    if pid == found.pid && unsafe { IsWindowVisible(window) } != 0 { found.windows.push(window); }
    1
}

/// Brings that process' windows to the front (a minimized one is restored); false when it shows none.
/// Nothing else is done to it.
pub fn bring_to_front(pid: u32) -> bool {
    let mut found = Found { pid, windows: vec![] };
    unsafe { EnumWindows(each, &mut found as *mut Found as isize) };
    // listed front first: raise from the back, so their order stays
    for &w in found.windows.iter().rev() {
        unsafe {
            if IsIconic(w) != 0 { ShowWindow(w, 9 /* SW_RESTORE */); }
            SetForegroundWindow(w);
        }
    }
    !found.windows.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_one_learns_who_holds_the_place() {
        let path = std::env::temp_dir().join(format!("sp-single-test-{}.lock", std::process::id()));
        let first = claim(&path).expect("free");
        assert!(first.is_some());
        assert_eq!(claim(&path).err(), Some(Some(std::process::id())));
        // an earlier version holds it with nothing shared: it can't be opened over ours either
        assert!(std::fs::OpenOptions::new().write(true).share_mode(0).open(&path).is_err());
        drop(first);
        assert!(claim(&path).is_ok());
        let _ = std::fs::remove_file(&path);
    }
}
