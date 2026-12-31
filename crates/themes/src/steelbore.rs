// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Steelbore palette family (Standard §11) and system theme resolution
//! (§11.6). Every value is read from `assets/steelbore.toml`, an unchanged copy
//! of the canonical palette file. Nothing here restates a color.

use std::sync::LazyLock;

use toml::Table;

use crate::{Rgb, Theme, contrast};

/// Slug of the default palette.
pub const DEFAULT: &str = "steelbore";
/// Slug of the theme that leaves hue to the terminal.
pub const MONO: &str = "steelbore-mono";
/// The setting that means "follow the system".
pub const SYSTEM: &str = "system";

static FILE: LazyLock<Table> =
    LazyLock::new(|| include_str!("../assets/steelbore.toml").parse().expect("the bundled palette file is valid TOML"));

/// Colors that stand for a role in the mono theme. The app replaces them with
/// the terminal's own colors after drawing, so only their being distinct
/// matters.
pub mod mono {
    use crate::Rgb;

    pub const PLAIN_BG: Rgb = Rgb(1, 0, 0);
    pub const PLAIN: Rgb = Rgb(2, 0, 0);
    pub const ACCENT: Rgb = Rgb(3, 0, 0);
    pub const STRUCTURE: Rgb = Rgb(4, 0, 0);
    pub const SUCCESS: Rgb = Rgb(5, 0, 0);
    pub const ERROR: Rgb = Rgb(6, 0, 0);
    pub const WARNING: Rgb = Rgb(7, 0, 0);
    pub const SELECTION: Rgb = Rgb(8, 0, 0);
}

fn strings(table: &Table, key: &str) -> Vec<String> {
    table
        .get(key)
        .and_then(toml::Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn section<'a>(path: &[&str]) -> Option<&'a Table> {
    path.iter().try_fold(&*FILE, |t, k| t.get(*k).and_then(toml::Value::as_table))
}

/// Every Steelbore slug Calinator registers: the required set, then the light
/// and color-vision-deficiency ones (§11.6.1).
pub fn slugs() -> Vec<String> {
    let Some(meta) = section(&["meta"]) else { return Vec::new() };
    let mut all: Vec<String> = Vec::new();
    for key in ["registered-set", "light-set", "cvd-set"] {
        for slug in strings(meta, key) {
            if !all.contains(&slug) {
                all.push(slug);
            }
        }
    }
    all
}

fn label(slug: &str) -> String {
    let rest = slug.strip_prefix(DEFAULT).map_or(slug, |r| r.trim_start_matches('-'));
    let words = rest.split('-').filter(|w| !w.is_empty()).map(|w| match w {
        "tokyonight" => "Tokyo Night".to_string(),
        "hanzosteel" => "Hanzo Steel".to_string(),
        "blackpinkpanther" => "BlackPinkPanther".to_string(),
        "navywhite" => "NavyWhite".to_string(),
        "greenalt" => "Green Alt".to_string(),
        "cvd" => "CVD".to_string(),
        w => w[..1].to_uppercase() + &w[1..],
    });
    std::iter::once("Steelbore".to_string()).chain(words).collect::<Vec<_>>().join(" ")
}

fn mono_theme() -> Theme {
    use mono::{ACCENT, ERROR, PLAIN, PLAIN_BG, SELECTION, STRUCTURE, SUCCESS, WARNING};
    Theme {
        id: MONO.into(),
        label: label(MONO),
        dark: true,
        mono: true,
        bg: PLAIN_BG,
        fg: PLAIN,
        muted: PLAIN,
        border: PLAIN,
        accent: ACCENT,
        on_accent: PLAIN,
        title_bar: PLAIN_BG,
        selection: SELECTION,
        selection_dim: SELECTION,
        selection_fg: PLAIN,
        marker: ACCENT,
        status_bar: PLAIN_BG,
        track: PLAIN_BG,
        dialog_bg: PLAIN_BG,
        shadow: PLAIN_BG,
        good: SUCCESS,
        warn: WARNING,
        error: ERROR,
        viz: [STRUCTURE, ACCENT, SUCCESS],
    }
}

/// A Steelbore theme by slug. Roles map straight to the §11.1 tokens: no
/// blending, and surfaces are only ever fills.
pub fn theme(slug: &str) -> Option<Theme> {
    if !slugs().iter().any(|s| s == slug) {
        return None;
    }
    if slug == MONO {
        return Some(mono_theme());
    }
    let tokens = section(&["themes", slug])?;
    let token = |name: &str| tokens.get(name).and_then(toml::Value::as_str).and_then(Rgb::hex);
    let (bg, fg) = (token("background")?, token("foreground")?);
    let (surface, well) = (token("surface")?, token("surface-alt")?);
    let (accent, border) = (token("accent")?, token("border")?);
    // A few tokens are restricted to large text and graphics on some fills.
    // Where one would be normal text below 4.5:1, the text is the foreground;
    // the status tags and symbols still carry the meaning.
    let text = |color: Rgb, fills: &[Rgb]| if fills.iter().all(|&f| contrast(color, f) >= 4.5) { color } else { fg };
    let text_accent = text(accent, &[bg, surface, well]);
    let marker = if [bg, surface, well].iter().all(|&f| contrast(accent, f) >= 3.0) { accent } else { fg };
    Some(Theme {
        id: slug.into(),
        label: label(slug),
        dark: bg.luminance() < fg.luminance(),
        mono: false,
        bg,
        fg,
        muted: fg,
        border,
        accent: text_accent,
        on_accent: bg,
        title_bar: surface,
        selection: surface,
        selection_dim: well,
        selection_fg: fg,
        marker,
        status_bar: surface,
        track: surface,
        dialog_bg: well,
        shadow: well,
        good: text(token("success")?, &[bg, well]),
        warn: text(token("warning")?, &[bg, well]),
        error: text(token("error")?, &[bg, well]),
        viz: [border, marker, token("success")?],
    })
}

/// What theme resolution is given. Files are passed as their contents.
#[derive(Debug, Default, Clone)]
pub struct Inputs {
    /// `--theme`.
    pub flag: Option<String>,
    /// The `theme` setting; `system` or empty counts as unset.
    pub config: Option<String>,
    /// `$XDG_CONFIG_HOME/steelbore/theme.toml`.
    pub user_file: Option<String>,
    /// `SPACECRAFT_THEME`.
    pub env: Option<String>,
    /// `/etc/steelbore/theme.toml`.
    pub system_file: Option<String>,
    pub no_color: bool,
    pub accessible: bool,
}

/// The theme to draw with, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub id: String,
    /// Where the base slug came from.
    pub source: &'static str,
    /// The variant overlay that changed it, or why one asked for did not.
    pub overlay: Option<&'static str>,
}

/// `[theme]`, or the top level, of a declaration file.
fn declaration(text: Option<&str>) -> Table {
    let Some(table) = text.and_then(|t| t.parse::<Table>().ok()) else { return Table::new() };
    table.get("theme").and_then(toml::Value::as_table).cloned().unwrap_or(table)
}

/// The two stages of §11.6.3. A slug `known` rejects is skipped, never fatal.
pub fn resolve(inputs: &Inputs, known: impl Fn(&str) -> bool) -> Resolved {
    let user = declaration(inputs.user_file.as_deref());
    let system = declaration(inputs.system_file.as_deref());
    let active = |t: &Table| t.get("active").and_then(toml::Value::as_str).map(str::to_string);
    let flag = |key: &str| user.get(key).or_else(|| system.get(key)).and_then(toml::Value::as_bool).unwrap_or(false);
    let sources = [
        ("--theme", inputs.flag.clone()),
        ("settings", inputs.config.clone().filter(|c| c != SYSTEM)),
        ("user theme.toml", active(&user)),
        ("SPACECRAFT_THEME", inputs.env.clone()),
        ("system theme.toml", active(&system)),
    ];
    let (mut id, source) = sources
        .into_iter()
        .find_map(|(name, slug)| slug.filter(|s| known(s)).map(|s| (s, name)))
        .unwrap_or_else(|| (DEFAULT.to_string(), "default"));

    let pinned = id == MONO || id.ends_with("-high-contrast") || id.ends_with("-cvd");
    let steelbore = slugs().contains(&id);
    let high = inputs.accessible || flag("high-contrast");
    let mut overlay = None;
    if pinned {
    } else if inputs.no_color {
        id = MONO.to_string();
        overlay = Some("NO_COLOR");
    } else if steelbore {
        let mut base = id.clone();
        let mut cvd = false;
        if flag("cvd") {
            match section(&["resolution", "cvd"]).and_then(|t| t.get(&id)).and_then(toml::Value::as_str) {
                Some(sibling) => {
                    base = sibling.to_string();
                    cvd = true;
                    overlay = Some("cvd");
                }
                None => overlay = Some("cvd asked for, no sibling"),
            }
        }
        let lifted = format!("{base}-high-contrast");
        if high && slugs().contains(&lifted) {
            base = lifted;
            overlay = Some(if cvd { "cvd and high contrast" } else { "high contrast" });
        }
        id = base;
    }
    Resolved { id, source, overlay }
}
