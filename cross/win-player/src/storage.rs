//! File ▸ Storage Location (Mac AppModel+Storage.swift, ShowStore.base; Akira 2026-12-05): where this PC
//! keeps the app's own files: backups, backup copies, received shows, fetched footage, practice files and
//! new shows. The standard place is %APPDATA%\SyncPlayer; another folder is kept in win-player.json as
//! `dataFolder`. The settings file itself (win-player.json) and the logs stay where they are.
use std::path::{Path, PathBuf};

/// What the app writes in its folder, and takes along when the folder changes.
pub const ITEMS: &[&str] = &["backups", "backup copies", "received", "footage", "practice", "shows"];

/// %APPDATA%\SyncPlayer (else the log folder).
pub fn standard() -> PathBuf {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SyncPlayer")).unwrap_or_else(crate::log_folder)
}

/// The folder in use: the chosen one while it is there, else the standard one.
pub fn base() -> PathBuf { resolve(crate::memory::data_folder().as_deref(), standard()) }

/// Whether another folder than the standard one is chosen (even when it is missing now).
pub fn custom() -> bool { crate::memory::data_folder().is_some() }

/// The chosen folder while it is there; a missing one (a disk not plugged in) is not made again.
pub fn resolve(custom: Option<&str>, standard: PathBuf) -> PathBuf {
    match custom { Some(c) if !c.is_empty() && Path::new(c).is_dir() => PathBuf::from(c), _ => standard }
}

/// The chosen folder is missing (a disk not plugged in): said once at the start.
pub fn missing() -> Option<String> {
    crate::memory::data_folder().filter(|c| !Path::new(c).is_dir())
}

fn key(p: &Path) -> String {
    let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = p.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/").to_lowercase();
    format!("{}/", s.trim_end_matches('/'))
}

/// The same folder (Windows' names do not care about case).
pub fn same(a: &Path, b: &Path) -> bool { key(a) == key(b) }

/// One folder is inside the other (copying between them would copy into itself).
pub fn nested(a: &Path, b: &Path) -> bool {
    let (x, y) = (key(a), key(b));
    x != y && (x.starts_with(&y) || y.starts_with(&x))
}

/// Copies the app's files to a new folder. Nothing is deleted at the old place and no file at the new
/// place is overwritten.
pub fn copy_data(from: &Path, to: &Path) -> std::io::Result<()> {
    fn merge(src: &Path, dst: &Path) -> std::io::Result<()> {
        if src.is_dir() {
            std::fs::create_dir_all(dst)?;
            for e in std::fs::read_dir(src)? {
                let e = e?;
                merge(&e.path(), &dst.join(e.file_name()))?;
            }
        } else if src.is_file() && !dst.exists() {
            std::fs::copy(src, dst)?;
        }
        Ok(())
    }
    std::fs::create_dir_all(to)?;
    for n in ITEMS { merge(&from.join(n), &to.join(n))?; }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_storage_folder_is_chosen_copied_and_never_overwritten() {
        let root = std::env::temp_dir().join(format!("syncplayer-storage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (old, new) = (root.join("old"), root.join("new"));
        std::fs::create_dir_all(old.join("backups")).unwrap();
        std::fs::create_dir_all(old.join("received")).unwrap();
        std::fs::write(old.join("backups").join("a.syncshow"), "old a").unwrap();
        std::fs::write(old.join("received").join("r.syncshow"), "r").unwrap();
        std::fs::write(old.join("win-player.json"), "{}").unwrap();
        std::fs::create_dir_all(new.join("backups")).unwrap();
        std::fs::write(new.join("backups").join("a.syncshow"), "new a").unwrap();
        copy_data(&old, &new).unwrap();
        // copied, kept where it was, and a file already there is not overwritten
        assert_eq!(std::fs::read_to_string(new.join("received").join("r.syncshow")).unwrap(), "r");
        assert!(old.join("received").join("r.syncshow").is_file());
        assert_eq!(std::fs::read_to_string(new.join("backups").join("a.syncshow")).unwrap(), "new a");
        assert!(!new.join("win-player.json").exists(), "only the app's own folders go along");
        // a chosen folder that is missing falls back to the standard one
        assert_eq!(resolve(Some(new.to_str().unwrap()), old.clone()), new);
        assert_eq!(resolve(Some(root.join("gone").to_str().unwrap()), old.clone()), old);
        assert_eq!(resolve(None, old.clone()), old);
        // inside or around is refused; the same folder is not "nested"
        assert!(nested(&old, &old.join("backups")));
        assert!(nested(&old.join("backups"), &old));
        assert!(!nested(&old, &new));
        assert!(!nested(&old, &old));
        assert!(same(&old, &PathBuf::from(old.to_string_lossy().to_uppercase())) || !cfg!(windows));
        let _ = std::fs::remove_dir_all(&root);
    }
}
