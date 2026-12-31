// SPDX-FileCopyrightText: 2026 Stepan Manookian
// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT
//! Updates from GitHub releases: find the newest version, download it, check its
//! SHA-256, and swap the program file. Installs made by a package manager are not
//! touched; the user gets the command for their package manager instead.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::output::{Code, Done, Fail};
use crate::store::data_dir;

type Result<T, E = String> = std::result::Result<T, E>;

const API: &str = "https://api.github.com/repos/Spacecraft-Software/Calendar/releases/latest";
#[cfg(target_os = "macos")]
const ASSET: &str = "calendar-universal-macos.tar.gz";
#[cfg(not(target_os = "macos"))]
const ASSET: &str = "calendar-x86_64-linux.tar.gz";
/// The install line from the README: also the way to update when Calendar can't.
pub const INSTALL_CMD: &str = "curl -fsSL https://raw.githubusercontent.com/Spacecraft-Software/Calendar/main/install.sh | sh";
/// Where the files of this project's releases live.
const DOWNLOADS: &str = "https://github.com/Spacecraft-Software/Calendar/releases/download/";
const DAY: u64 = 24 * 60 * 60;

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[derive(Clone, Debug)]
pub struct Release {
    /// Without the leading "v".
    pub version: String,
    /// Release notes as plain lines.
    pub notes: Vec<String>,
    tar_url: String,
    sha_url: String,
}

#[cfg(test)]
impl Release {
    pub fn with_notes(version: &str, notes: Vec<String>) -> Self {
        Release { version: version.into(), notes, tar_url: String::new(), sha_url: String::new() }
    }
}

/// Why Calendar can't replace itself, and what to run instead.
#[derive(Clone, Debug, PartialEq)]
pub struct Manual {
    pub why: String,
    pub cmd: String,
}

fn agent(secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(secs))).http_status_as_error(false).build().into()
}

fn get(url: &str, secs: u64, max: u64) -> Result<Vec<u8>> {
    let mut resp = agent(secs)
        .get(url)
        .header("User-Agent", &format!("calendar/{}", current()))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|_| "can't reach GitHub: check that you are online".to_string())?;
    match resp.status().as_u16() {
        200 => {}
        404 => return Err("no release of Calendar has been published yet".into()),
        403 | 429 => return Err("GitHub is busy right now: try again in an hour".into()),
        s => return Err(format!("GitHub answered with an error ({s})")),
    }
    let mut out = Vec::new();
    resp.body_mut().as_reader().take(max).read_to_end(&mut out).map_err(|_| "the download stopped halfway: try again".to_string())?;
    Ok(out)
}

/// The newest release on GitHub.
pub fn latest() -> Result<Release> {
    let body = get(API, 15, 1 << 20)?;
    let v: serde_json::Value = serde_json::from_slice(&body).map_err(|_| "GitHub sent an answer Calendar can't read".to_string())?;
    parse_release(&v)
}

fn parse_release(v: &serde_json::Value) -> Result<Release> {
    let version = v["tag_name"].as_str().unwrap_or_default().trim_start_matches('v').to_string();
    if version.is_empty() {
        return Err("GitHub sent a release without a version".into());
    }
    let asset = |name: &str| v["assets"].as_array()?.iter().find(|a| a["name"] == name)?["browser_download_url"].as_str().map(String::from);
    let (Some(tar_url), Some(sha_url)) = (asset(ASSET), asset(&format!("{ASSET}.sha256"))) else {
        return Err(format!("version {version} has no download for this computer yet"));
    };
    // The files come from this project's releases, or not at all.
    if [&tar_url, &sha_url].iter().any(|u| !u.to_ascii_lowercase().starts_with(&DOWNLOADS.to_ascii_lowercase())) {
        return Err(format!("version {version} points to a download outside this project"));
    }
    Ok(Release { notes: plain_notes(v["body"].as_str().unwrap_or_default()), version, tar_url, sha_url })
}

/// Markdown release notes as plain lines: no `#`, `**` or backticks, "•" bullets,
/// one empty line between paragraphs at most.
fn plain_notes(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in body.lines() {
        let l = l.trim_end().trim_start_matches('#').trim_start().replace("**", "").replace('`', "");
        let l = match l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            Some(rest) => format!("• {rest}"),
            None => l,
        };
        if l.is_empty() && out.last().is_none_or(String::is_empty) {
            continue;
        }
        out.push(l);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// True when `latest` is a newer stable version than `cur` ("0.1.10" > "0.1.9",
/// "0.2.12+spacecraft.2" > "0.2.12+spacecraft.1" > "0.2.12").
pub fn newer(latest: &str, cur: &str) -> bool {
    // The numbers, then the edition release after `+spacecraft.` (0 without one).
    let parse = |v: &str| -> Option<(Vec<u64>, u64)> {
        if v.contains('-') {
            return None; // pre-release: never offered
        }
        let (numbers, edition) = match v.split_once('+') {
            Some((numbers, edition)) => (numbers, edition.strip_prefix("spacecraft.")?.parse().ok()?),
            None => (v, 0),
        };
        Some((numbers.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?, edition))
    };
    match (parse(latest), parse(cur.split('-').next().unwrap_or(cur))) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Linux names the program file " (deleted)" once something replaced it while
/// it runs (another update, or the install script). The new file is at the
/// same place, and that is the one to replace.
pub(crate) fn running_file(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_suffix(" (deleted)") {
        Some(real) if !p.exists() => PathBuf::from(real),
        _ => p.to_path_buf(),
    }
}

/// Where the running program lives, if Calendar may replace it.
pub fn target() -> Result<PathBuf, Manual> {
    let exe = std::env::current_exe()
        .map(|p| running_file(&p))
        .and_then(|p| p.canonicalize())
        .map_err(|_| Manual { why: "Calendar can't find its own program file.".into(), cmd: INSTALL_CMD.into() })?;
    // Nix: the program lives in the read-only store; Nix updates it.
    if exe.starts_with("/nix/store") {
        return Err(Manual { why: "It was installed with Nix, so Nix updates it.".into(), cmd: "nix profile upgrade calendar".into() });
    }
    if let Some(pkg) = Command::new("pacman")
        .args(["-Qoq", &exe.to_string_lossy()])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|p| !p.is_empty())
    {
        return Err(Manual {
            why: format!("It was installed with pacman as {pkg}, so your package manager updates it."),
            cmd: format!("yay -S {pkg}"),
        });
    }
    let dir = exe.parent().unwrap_or(Path::new("/"));
    if !writable(dir) {
        return Err(Manual { why: format!("Calendar can't write to {}.", dir.display()), cmd: INSTALL_CMD.into() });
    }
    Ok(exe)
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".calendar-write-test-{}", std::process::id()));
    let ok = std::fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// The release's archive, only if it matches its checksum file. `fetch` is
/// given an address, a time limit in seconds and a size limit.
fn download(rel: &Release, fetch: impl Fn(&str, u64, u64) -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    let sums = fetch(&rel.sha_url, 30, 4096).map_err(|e| format!("the checksum file: {e}"))?;
    let want = String::from_utf8_lossy(&sums).split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    let tar = fetch(&rel.tar_url, 120, 200 << 20)?;
    if !checksum_ok(&tar, &want) {
        return Err("the download is damaged (its checksum does not match): try again".into());
    }
    Ok(tar)
}

/// Download `rel`, check it, and put it in place of the running program.
/// The running Calendar keeps working; the new version starts next time.
pub fn install(rel: &Release) -> Result<PathBuf> {
    let exe = target().map_err(|m| format!("{} Run: {}", m.why, m.cmd))?;
    let tar = download(rel, get)?;
    let tmp = work_dir(&data_dir())?;
    let res = unpack_and_swap(&tmp, &tar, &rel.version, &exe);
    let _ = std::fs::remove_dir_all(&tmp);
    res?;
    // The reminder service runs the program too: start the new one.
    let _ = Command::new("systemctl").args(["--user", "try-restart", crate::daemon::UNIT]).status();
    Ok(exe)
}

/// A fresh folder for unpacking, inside `base` (the data folder, which only the
/// user can open), so no other user on the computer can put files in it.
fn work_dir(base: &Path) -> Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = base.join(format!("update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|e| format!("can't make a folder for the download: {e}"))?;
    Ok(dir)
}

fn checksum_ok(data: &[u8], want: &str) -> bool {
    let got: String = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
    want.len() == 64 && got == want
}

fn unpack_and_swap(tmp: &Path, tar: &[u8], version: &str, exe: &Path) -> Result<()> {
    let archive = tmp.join(ASSET);
    std::fs::write(&archive, tar).map_err(|e| format!("can't save the download: {e}"))?;
    let ok = Command::new("tar").arg("-xzf").arg(&archive).arg("-C").arg(tmp).status().is_ok_and(|s| s.success());
    let new = tmp.join("calendar");
    if !ok || !new.is_file() {
        return Err("the download could not be unpacked".into());
    }
    // The new program must run here and say it is the version we asked for.
    let says = Command::new(&new).arg("--version").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    if says.as_deref().and_then(|s| s.lines().next()) != Some(&format!("calendar {version}")) {
        return Err(format!("the new version does not start on this computer (it says: {})", says.unwrap_or_default()));
    }
    swap(&new, exe)?;
    refresh_desktop_files(tmp, exe);
    Ok(())
}

/// Replace `exe` with `new` so that a failure at any step leaves a working program.
fn swap(new: &Path, exe: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let next = exe.with_file_name("calendar.new");
    let bak = exe.with_file_name("calendar.bak");
    std::fs::copy(new, &next).map_err(|e| format!("can't write {}: {e}", next.display()))?;
    std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    std::fs::rename(exe, &bak).map_err(|e| format!("can't move {}: {e}", exe.display()))?;
    if let Err(e) = std::fs::rename(&next, exe) {
        let _ = std::fs::rename(&bak, exe);
        let _ = std::fs::remove_file(&next);
        return Err(format!("can't replace {}: {e}", exe.display()));
    }
    let _ = std::fs::remove_file(&bak);
    Ok(())
}

/// Update the launcher entry and icon where the install script put them.
fn refresh_desktop_files(tmp: &Path, exe: &Path) {
    let share = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    let desktop = share.join("applications/calendar.desktop");
    if desktop.exists()
        && let Ok(s) = std::fs::read_to_string(tmp.join("calendar.desktop"))
    {
        // Same as install.sh: the launcher points at this program file.
        let s = s.replace("Exec=calendar", &format!("Exec={}", exe.display()));
        let _ = std::fs::write(&desktop, s);
    }
    let icon = share.join("icons/hicolor/scalable/apps/calendar.svg");
    if icon.exists() {
        let _ = std::fs::copy(tmp.join("calendar.svg"), icon);
    }
}

// ---------------- when to check ----------------

/// Kept apart from the settings, so they do not change on every check.
#[derive(Default, Serialize, Deserialize)]
struct State {
    last_check: u64,
    skipped: String,
}

fn state_path() -> PathBuf {
    data_dir().join("update.json")
}

fn load() -> State {
    std::fs::read_to_string(state_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn store(s: &State) {
    let _ = std::fs::write(state_path(), serde_json::to_string(s).unwrap_or_default());
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The daily check is due (and this is noted, so it runs once a day).
pub fn take_due() -> bool {
    let mut s = load();
    let due = now().saturating_sub(s.last_check) >= DAY;
    if due {
        s.last_check = now();
        store(&s);
    }
    due
}

pub fn skip(version: &str) {
    let mut s = load();
    s.skipped = version.into();
    store(&s);
}

pub fn skipped(version: &str) -> bool {
    load().skipped == version
}

// ---------------- command line ----------------

/// `calendar update`
pub fn command(dry_run: bool) -> Result<Done, Fail> {
    let fail = |e: String| Fail::new(Code::General, e, "calendar update --dry-run --json");
    let _spinner = crate::protocols::progress();
    let rel = latest().map_err(fail)?;
    let available = newer(&rel.version, current());
    let mut data = json!({"current": current(), "latest": rel.version, "available": available, "dry_run": dry_run});
    if !available {
        return Ok(Done::new(data, format!("You have the newest version (v{}).", current())));
    }
    let mut text = format!("Calendar v{} is out. You have v{}.", rel.version, current());
    for l in &rel.notes {
        text.push_str(&format!("\n  {l}"));
    }
    if dry_run {
        return Ok(Done::new(data, text));
    }
    if let Err(m) = target() {
        return Err(Fail::new(Code::Denied, m.why, m.cmd));
    }
    let path = install(&rel).map_err(fail)?;
    data["path"] = json!(path.display().to_string());
    text.push_str(&format!("\nUpdated {}. Restart Calendar to use it.", path.display()));
    Ok(Done::new(data, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_come_from_this_edition() {
        for url in [API, INSTALL_CMD] {
            assert!(url.contains("Spacecraft-Software/Calendar"), "{url}");
        }
    }

    // Verifies: CLD-SRS-061
    #[test]
    fn edition_releases_are_ordered() {
        assert!(newer("0.2.12+spacecraft.1", "0.2.12"));
        assert!(newer("0.2.12+spacecraft.10", "0.2.12+spacecraft.9"));
        assert!(!newer("0.2.12+spacecraft.1", "0.2.12+spacecraft.1"));
        assert!(!newer("0.2.12", "0.2.12+spacecraft.1"));
        assert!(!newer("0.2.12+other.2", "0.2.12+spacecraft.1"));
        assert!(newer(current(), "0.2.12"), "this build sorts after upstream's");
    }

    // Verifies: CLD-SRS-061
    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.1.10", "0.1.9"));
        assert!(newer("0.2.0", "0.1.99"));
        assert!(!newer("0.1.1", "0.1.1"));
        assert!(!newer("0.1.0", "0.1.1"));
        // Pre-releases are never offered.
        assert!(!newer("0.2.0-beta", "0.1.1"));
    }

    #[test]
    fn release_needs_both_files() {
        let v = serde_json::json!({
            "tag_name": "v0.1.2",
            "body": "## What's new\n\n- **Updates** with `U`\n\n\n- Faster",
            "assets": [
                {"name": ASSET, "browser_download_url": format!("{DOWNLOADS}v0.1.2/a.tar.gz")},
                {"name": format!("{ASSET}.sha256"), "browser_download_url": format!("{DOWNLOADS}v0.1.2/a.sha256")}
            ]
        });
        let r = parse_release(&v).unwrap();
        assert_eq!(r.version, "0.1.2");
        assert_eq!(r.notes, ["What's new", "", "• Updates with U", "", "• Faster"]);
        let no_sum = serde_json::json!({"tag_name": "v0.1.2", "assets": [{"name": ASSET, "browser_download_url": "https://x"}]});
        assert!(parse_release(&no_sum).is_err());
    }

    // Verifies: CLD-SRS-062
    #[test]
    fn files_from_elsewhere_are_refused() {
        let asset = |name: String, url: &str| serde_json::json!({"name": name, "browser_download_url": url});
        let ours = format!("{DOWNLOADS}v9/a");
        for (tar, sha) in
            [("https://evil.example/a", ours.as_str()), (ours.as_str(), "https://github.com/other/Calendar/releases/download/v9/a")]
        {
            let v = serde_json::json!({"tag_name": "v9", "assets": [asset(ASSET.into(), tar), asset(format!("{ASSET}.sha256"), sha)]});
            assert!(parse_release(&v).is_err(), "{tar} {sha}");
        }
    }

    // Verifies: CLD-SRS-060
    #[test]
    fn a_download_that_does_not_match_is_not_handed_on() {
        let rel = Release { version: "9".into(), notes: Vec::new(), tar_url: "tar".into(), sha_url: "sum".into() };
        let sum: String = Sha256::digest(b"good").iter().map(|b| format!("{b:02x}")).collect();
        let fetch = |body: &'static [u8]| {
            let sum = sum.clone();
            move |url: &str, _: u64, _: u64| Ok(if url == "sum" { sum.clone().into_bytes() } else { body.to_vec() })
        };
        assert_eq!(download(&rel, fetch(b"good")).unwrap(), b"good");
        assert!(download(&rel, fetch(b"evil")).is_err());
    }

    #[test]
    fn damaged_download_is_refused() {
        // The published SHA-256 of "abc" (FIPS 180-2), not one computed here.
        let data = b"abc";
        let good = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(checksum_ok(data, good));
        assert!(!checksum_ok(b"abd", good));
        assert!(!checksum_ok(data, ""));
    }

    // Verifies: CLD-SRS-063
    #[test]
    fn download_folder_is_private_and_fresh() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("calendar-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let dir = work_dir(&base).unwrap();
        assert!(dir.starts_with(&base));
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        // Anything left over from an earlier try is cleared out.
        std::fs::write(dir.join("calendar"), b"old").unwrap();
        let again = work_dir(&base).unwrap();
        assert!(!again.join("calendar").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_program_replaced_while_running_is_found_at_its_place() {
        let dir = std::env::temp_dir().join(format!("calendar-exe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("calendar");
        std::fs::write(&file, "new").unwrap();
        let deleted = PathBuf::from(format!("{} (deleted)", file.display()));
        assert_eq!(running_file(&deleted), file);
        assert_eq!(running_file(&file), file);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
