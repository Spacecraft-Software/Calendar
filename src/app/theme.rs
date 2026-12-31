// SPDX-FileCopyrightText: 2026 Stepan Manookian
// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT
//! Themes from Musinator's theme crate, and live match-omarchy.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

use musinator_themes::steelbore::{self, Inputs, Resolved};
use musinator_themes::{Theme, omarchy};

/// What the command line adds to theme resolution.
#[derive(Debug, Default)]
struct Overrides {
    flag: Option<String>,
    accessible: bool,
    /// `--no-color`.
    no_color: bool,
}

static OVERRIDES: OnceLock<Overrides> = OnceLock::new();

/// Records `--theme`, accessible mode and `--no-color`. Only the first call
/// counts.
pub fn set_overrides(flag: Option<String>, accessible: bool, no_color: bool) {
    let _ = OVERRIDES.set(Overrides { flag, accessible, no_color });
}

fn known(id: &str) -> bool {
    id == omarchy::ID || musinator_themes::by_id(id).is_some()
}

/// Which theme the setting `id` means on this machine now, and why
/// (Standard §11.6).
pub fn resolved(id: &str) -> Resolved {
    resolve(OVERRIDES.get().and_then(|o| o.flag.clone()), id)
}

fn resolve(flag: Option<String>, id: &str) -> Resolved {
    let read = |p: PathBuf| std::fs::read_to_string(p).ok();
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let config_home = env("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::home_dir().map(|h| h.join(".config")));
    let over = OVERRIDES.get();
    let inputs = Inputs {
        flag,
        config: Some(id.to_string()),
        user_file: config_home.and_then(|d| read(d.join("steelbore/theme.toml"))),
        env: env("SPACECRAFT_THEME"),
        system_file: read(PathBuf::from("/etc/steelbore/theme.toml")),
        no_color: env("NO_COLOR").is_some() || over.is_some_and(|o| o.no_color),
        accessible: over.is_some_and(|o| o.accessible),
    };
    steelbore::resolve(&inputs, known)
}

/// The theme for the setting `id`. `system` follows the system declaration;
/// `match-omarchy` reads the desktop's current colors.
pub fn load(id: &str) -> Theme {
    theme_of(resolved(id))
}

/// How the picker's choice `id` looks here: the variant overlays apply, and
/// `--theme` does not hide the choice.
pub fn preview(id: &str) -> Theme {
    let flag = (id != steelbore::SYSTEM).then(|| id.to_string());
    theme_of(resolve(flag, steelbore::SYSTEM))
}

fn theme_of(r: Resolved) -> Theme {
    if r.id == omarchy::ID
        && let Some(t) = omarchy::current()
    {
        return t;
    }
    musinator_themes::by_id(&r.id).or_else(|| musinator_themes::by_id(musinator_themes::DEFAULT_ID)).expect("default theme exists")
}

/// Every theme for the picker: the system's, Match Omarchy (when installed),
/// mono, then the built-in ones.
pub fn all() -> Vec<Theme> {
    let mut system = preview(steelbore::SYSTEM);
    system.label = format!("System: {}", system.label);
    system.id = steelbore::SYSTEM.into();
    let mut v = vec![system];
    v.extend(omarchy::current());
    v.extend(musinator_themes::by_id(steelbore::MONO));
    v.extend(musinator_themes::builtin());
    v
}

/// Notices an Omarchy theme switch by checking the theme paths' change times.
pub struct OmarchyWatch {
    paths: Vec<PathBuf>,
    stamp: Vec<Option<SystemTime>>,
    checked: Instant,
}

fn stamps(paths: &[PathBuf]) -> Vec<Option<SystemTime>> {
    // The link itself (theme swapped) and what it points to (files edited).
    paths
        .iter()
        .flat_map(|p| [std::fs::symlink_metadata(p).and_then(|m| m.modified()).ok(), std::fs::metadata(p).and_then(|m| m.modified()).ok()])
        .collect()
}

impl Default for OmarchyWatch {
    fn default() -> Self {
        Self::new()
    }
}

impl OmarchyWatch {
    pub fn new() -> Self {
        let paths = omarchy::watch_paths();
        let stamp = stamps(&paths);
        OmarchyWatch { paths, stamp, checked: Instant::now() }
    }

    /// True once after the Omarchy theme changed. Cheap; checks at most once a second.
    pub fn changed(&mut self) -> bool {
        if self.checked.elapsed() < Duration::from_secs(1) {
            return false;
        }
        self.checked = Instant::now();
        if self.paths.is_empty() {
            self.paths = omarchy::watch_paths();
        }
        let now = stamps(&self.paths);
        if now != self.stamp {
            self.stamp = now;
            return true;
        }
        false
    }
}

/// Fill and text for an event block in a calendar's color. Unselected
/// blocks are a tint of the color; the text is nudged until it reads well.
pub fn event_colors(t: &Theme, color: &str, selected: bool) -> (musinator_themes::Rgb, musinator_themes::Rgb) {
    // Mono has no calendar colors; only the selection stands out.
    if t.mono {
        return if selected { (t.selection, t.selection_fg) } else { (t.bg, t.fg) };
    }
    let cal = musinator_themes::Rgb::hex(color).unwrap_or(t.accent);
    let bg = if selected { cal } else { t.bg.mix(cal, 0.30) };
    let fg = if selected { if bg.luminance() > 0.35 { t.bg } else { t.fg } } else { t.fg };
    (bg, musinator_themes::legible(fg, bg, 4.5))
}

/// Color of a calendar's dot and bar on the plain background.
pub fn calendar_color(t: &Theme, color: &str) -> musinator_themes::Rgb {
    if t.mono {
        return t.fg;
    }
    musinator_themes::legible(musinator_themes::Rgb::hex(color).unwrap_or(t.accent), t.bg, 3.0)
}
