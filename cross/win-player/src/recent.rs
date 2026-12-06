//! Open Recent Show (RecentShows.swift, Mac #309, Akira 2026-12-06): the shows opened or saved lately with
//! the time of it, newest first, then the automatic copies kept before a show file's first change (opened
//! as a copy, so saving never touches the backup). Kept in win-player.json (memory.rs) as `recent`.
use std::path::{Path, PathBuf};

pub const LIMIT: usize = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry { pub path: PathBuf, pub at: f64 }

/// Puts a show on top of `list` (opened or saved at `at`, Unix seconds); the same file moves up instead
/// of being listed twice; at most LIMIT.
pub fn noted(mut list: Vec<Entry>, path: &Path, at: f64) -> Vec<Entry> {
    list.retain(|e| !same(&e.path, path));
    list.insert(0, Entry { path: path.to_path_buf(), at });
    list.truncate(LIMIT);
    list
}

/// Windows' file names do not care about case.
fn same(a: &Path, b: &Path) -> bool { a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase() }

/// "2026-12-06 12:30" for Unix seconds `at`, `offset` seconds east of UTC.
pub fn stamp(at: f64, offset: i64) -> String {
    let t = at.floor() as i64 + offset;
    let (days, rem) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    // days since 1970-01-01 to the civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rem / 3600, rem % 3600 / 60)
}

fn stem(p: &Path) -> String { p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() }

/// Menu words for `entries`, newest first: "name — time", with the folder added when two rows share a
/// name and a minute.
pub fn titles(entries: &[Entry], offset: i64) -> Vec<String> {
    let base: Vec<String> = entries.iter().map(|e| format!("{} — {}", stem(&e.path), stamp(e.at, offset))).collect();
    entries.iter().zip(&base).map(|(e, b)| {
        if base.iter().filter(|x| *x == b).count() > 1 {
            let folder = e.path.parent().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            format!("{b} ({folder})")
        } else { b.clone() }
    }).collect()
}

/// Seconds the clock here is ahead of UTC (Japan: 32 400).
pub fn local_offset() -> i64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime { y: u16, mo: u16, _dow: u16, d: u16, h: u16, mi: u16, s: u16, _ms: u16 }
        #[link(name = "kernel32")]
        unsafe extern "system" { fn GetLocalTime(t: *mut SystemTime); fn GetSystemTime(t: *mut SystemTime); }
        let (mut l, mut u) = (SystemTime::default(), SystemTime::default());
        unsafe { GetLocalTime(&mut l); GetSystemTime(&mut u); }
        let secs = |t: &SystemTime| days_from_civil(t.y as i64, t.mo as i64, t.d as i64) * 86_400 + t.h as i64 * 3600 + t.mi as i64 * 60 + t.s as i64;
        // whole minutes: the two clocks are read a moment apart
        ((secs(&l) - secs(&u)) as f64 / 60.0).round() as i64 * 60
    }
    #[cfg(not(windows))]
    { 0 }
}

#[allow(dead_code)]
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The backups (store.rs) newest first, with their times: (file, Unix seconds).
pub fn backups(folder: &Path) -> Vec<(PathBuf, f64)> {
    let mut all: Vec<(PathBuf, f64)> = std::fs::read_dir(folder).into_iter().flatten().flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("syncshow")).unwrap_or(false))
        .filter_map(|p| {
            let t = std::fs::metadata(&p).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64();
            Some((p, t))
        }).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all
}

/// The folder a backup's show lived in: the newest recent show with its file name.
pub fn origin_of(backup: &Path, recent: &[Entry]) -> Option<PathBuf> {
    let name = backup.file_name()?.to_string_lossy().to_lowercase();
    recent.iter().find(|e| e.path.file_name().map(|n| n.to_string_lossy().to_lowercase() == name).unwrap_or(false))
        .and_then(|e| e.path.parent().map(Path::to_path_buf))
}

/// One row of the menu: its words, the file, and whether it is the show open now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row { pub title: String, pub path: PathBuf, pub current: bool }

/// What File ▸ Open Recent Show lists: the recent shows that are still there, then the backups.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Menu { pub shows: Vec<Row>, pub backups: Vec<Row> }

/// The menu for the show open now (`current`), read again at most every 2 s (the view is drawn often).
pub fn menu(current: &Path, backups_folder: Option<&Path>) -> Menu {
    use std::sync::Mutex;
    static CACHE: Mutex<Option<(std::time::Instant, PathBuf, Menu)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((at, p, m)) = c.as_ref() { if at.elapsed().as_secs_f64() < 2.0 && p == current { return m.clone(); } }
    let offset = local_offset();
    let list: Vec<Entry> = crate::memory::recent().into_iter().filter(|e| e.path.is_file()).collect();
    let shows = list.iter().zip(titles(&list, offset)).map(|(e, title)| Row { title, path: e.path.clone(), current: same(&e.path, current) }).collect();
    let backups = backups_folder.map(backups).unwrap_or_default().into_iter()
        .map(|(path, at)| Row { title: format!("{} — {}", stem(&path), stamp(at, offset)), path, current: false }).collect();
    let m = Menu { shows, backups };
    *c = Some((std::time::Instant::now(), current.to_path_buf(), m.clone()));
    m
}

/// Opening a backup: a copy of it in `copies`, its movies and masks found from where its show was (the
/// newest recent show of that file name), so saving never changes the backup (Mac #309).
pub fn copy_backup(backup: &Path, copies: &Path, at: f64) -> Result<PathBuf, String> {
    let mut doc = crate::edit::read(backup)?;
    crate::edit::normalize(&mut doc)?;
    let from = origin_of(backup, &crate::memory::recent()).unwrap_or_else(|| backup.parent().map(Path::to_path_buf).unwrap_or_default());
    std::fs::create_dir_all(copies).map_err(|e| format!("{}: {e}", copies.display()))?;
    let to = copies.join(format!("{} {}.syncshow", stem(backup), stamp(at, local_offset()).replace(':', "")));
    crate::edit::repath(&mut doc, |p| crate::show::find_file(&from, p), copies);
    crate::edit::write(&to, &doc)?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_shows_newest_first_told_apart_by_time_and_folder() {
        // Mac #309: "name — time", the same file moves up, same name and minute get the folder
        assert_eq!(stamp(0.0, 0), "1970-01-01 00:00");
        assert_eq!(stamp(1_796_527_800.0, 9 * 3600), "2026-12-06 12:30");
        assert_eq!(days_from_civil(2026, 12, 6) * 86_400 + 3 * 3600 + 30 * 60, 1_796_527_800);
        let a = Path::new("C:/shows/a.syncshow");
        let mut l = noted(vec![], a, 100.0);
        l = noted(l, Path::new("C:/other/a.syncshow"), 110.0);
        l = noted(l, Path::new("C:/SHOWS/A.syncshow"), 200.0);
        assert_eq!(l.len(), 2, "the same file is listed once: {l:?}");
        assert_eq!(l[0].at, 200.0);
        let t = titles(&l, 0);
        assert_eq!(t, ["A — 1970-01-01 00:03", "a — 1970-01-01 00:01"]);
        let same_minute = titles(&[Entry { path: "C:/x/s.syncshow".into(), at: 60.0 }, Entry { path: "C:/y/s.syncshow".into(), at: 90.0 }], 0);
        assert_eq!(same_minute, ["s — 1970-01-01 00:01 (x)", "s — 1970-01-01 00:01 (y)"]);
        let many = (0..30).fold(vec![], |l, k| noted(l, Path::new(&format!("C:/s/{k}.syncshow")), k as f64));
        assert_eq!(many.len(), LIMIT);
        assert_eq!(origin_of(Path::new("C:/bk/A.syncshow"), &l), Some(PathBuf::from("C:/SHOWS")));
    }
}
