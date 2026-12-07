//! Puts the short commit this player is built from into SYNCPLAYER_COMMIT, shown with the version in the control
//! window's header and title (Akira 2026-12-07: "バージョンがすぐわかるように"). git, else GITHUB_SHA, else "dev".
fn main() {
    let commit = std::process::Command::new("git").args(["rev-parse", "--short=7", "HEAD"]).output().ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("GITHUB_SHA").ok().map(|s| s.chars().take(7).collect()))
        .unwrap_or_else(|| "dev".into());
    println!("cargo:rustc-env=SYNCPLAYER_COMMIT={commit}");
    for p in ["../../.git/HEAD", "../../.git/refs", "../../.git/packed-refs"] { println!("cargo:rerun-if-changed={p}"); }
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
}
