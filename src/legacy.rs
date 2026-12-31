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
/// `CALINATOR_X`.
pub fn env(name: &str) -> Option<std::ffi::OsString> {
    let old = || name.strip_prefix("CALENDAR_").and_then(|rest| std::env::var_os(format!("{}_{rest}", NAME.to_uppercase())));
    std::env::var_os(name).or_else(old).filter(|v| !v.is_empty())
}

/// The calendar file to use, given the current default `new`. The first time,
/// the old calendar is copied there. With `preview`, or if the copy fails, the
/// old file itself is named, so nothing looks lost.
pub fn database(new: PathBuf, preview: bool) -> PathBuf {
    let Some(old) = new.parent().and_then(Path::parent).map(|base| base.join(NAME).join(format!("{NAME}.db"))) else {
        return new;
    };
    if new.exists() || !old.exists() {
        return new;
    }
    if preview {
        return old;
    }
    match Store::copy_to(&old, &new) {
        Ok(()) => new,
        Err(e) => {
            eprintln!("[WARN] cannot copy {}: {e}. Using it where it is.", old.display());
            old
        }
    }
}
