//! Files copied in Explorer (Ctrl+C on movie files), read for Ctrl+V into Footage (Mac `pasteFilesIntoFootage`,
//! Akira 2026-12-07). The clipboard's CF_HDROP list; empty when it holds no files or off Windows.
use std::path::PathBuf;

#[cfg(windows)]
pub fn copied_files() -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    const CF_HDROP: u32 = 15;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(owner: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardData(format: u32) -> isize;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn DragQueryFileW(drop: isize, index: u32, file: *mut u16, len: u32) -> u32;
    }
    let mut files = Vec::new();
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP) == 0 || OpenClipboard(0) == 0 { return files; }
        let drop = GetClipboardData(CF_HDROP);
        if drop != 0 {
            let n = DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0);
            for i in 0..n {
                let len = DragQueryFileW(drop, i, std::ptr::null_mut(), 0);
                let mut buf = vec![0u16; len as usize + 1];
                let got = DragQueryFileW(drop, i, buf.as_mut_ptr(), len + 1);
                if got > 0 { files.push(PathBuf::from(std::ffi::OsString::from_wide(&buf[..got as usize]))); }
            }
        }
        CloseClipboard();
    }
    files
}

#[cfg(not(windows))]
pub fn copied_files() -> Vec<PathBuf> { Vec::new() }

/// Only files (folders are left out), the movies first checked by Footage itself.
pub fn only_files(files: Vec<PathBuf>) -> Vec<PathBuf> { files.into_iter().filter(|f| f.is_file()).collect() }

#[cfg(test)]
mod tests {
    #[test]
    fn folders_are_left_out() {
        let dir = std::env::temp_dir().join(format!("syncplayer-clipfiles-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.mp4");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(super::only_files(vec![dir.clone(), file.clone()]), vec![file]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
