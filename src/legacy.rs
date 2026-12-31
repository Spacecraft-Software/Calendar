// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the program was called before (see `RENAMING.md`), so that a calendar,
//! settings and sign-ins from then still work. Old files are only read, never
//! changed or removed: the old program may still be installed.

use std::path::{Path, PathBuf};

use crate::store::Store;

/// The previous name of the command, folders and keyring service.
pub const NAME: &str = "calinator";

/// An environment variable, or its old spelling: `CALENDAR_X`, else
/// `CALINATOR_X`. An empty value counts as unset.
pub fn env(name: &str) -> Option<std::ffi::OsString> {
    let read = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty());
    read(name).or_else(|| name.strip_prefix("CALENDAR_").and_then(|rest| read(&format!("{}_{rest}", NAME.to_uppercase()))))
}

/// A name beside `to` that only this process writes.
fn staging(to: &Path) -> PathBuf {
    to.with_extension(format!("part-{}", std::process::id()))
}

/// Puts a finished `part` at `to`, never over an existing file. If another
/// process got there first, its copy is the one that stays.
fn publish(part: &Path, to: &Path) -> std::io::Result<()> {
    let linked = std::fs::hard_link(part, to);
    let _ = std::fs::remove_file(part);
    match linked {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => Err(e),
        _ => Ok(()),
    }
}

/// The calendar file to use, given the current default `new`. The first time,
/// the old calendar is copied there. With `preview` nothing is copied and the
/// old file is named, to be read.
///
/// # Errors
///
/// When the copy fails. Going on with the old file would change it, and going
/// on with an empty one would look like the calendar was lost.
pub fn database(new: PathBuf, preview: bool) -> Result<PathBuf, String> {
    let Some(old) = new.parent().and_then(Path::parent).map(|base| base.join(NAME).join(format!("{NAME}.db"))) else {
        return Ok(new);
    };
    if new.exists() || !old.exists() {
        return Ok(new);
    }
    if preview {
        return Ok(old);
    }
    let part = staging(&new);
    Store::copy_to(&old, &part)
        .and_then(|()| publish(&part, &new).map_err(|e| e.to_string()))
        .map_err(|e| format!("cannot copy {} to {}: {e}", old.display(), new.display()))?;
    Ok(new)
}

/// The old settings file, when the current one (`new`) does not exist yet.
pub fn old_config(new: &Path) -> Option<PathBuf> {
    if new.exists() || env("CALENDAR_CONFIG").is_some() {
        return None;
    }
    let old = new.parent()?.parent()?.join(NAME).join("config.toml");
    old.exists().then_some(old)
}

/// Copies the old settings to `new`, the first time. If this fails, the old
/// file is still read, so it only warns.
pub fn copy_config(new: &Path) {
    let Some(old) = old_config(new) else { return };
    let part = staging(new);
    let copied =
        new.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::copy(&old, &part)).and_then(|_| publish(&part, new));
    if let Err(e) = copied {
        eprintln!("[WARN] cannot copy {}: {e}. Reading it where it is.", old.display());
    }
}
