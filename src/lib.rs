// SPDX-FileCopyrightText: 2026 Stepan Manookian
// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT
//! Calendar: a terminal calendar.

pub mod accounts;
pub mod app;
pub mod cli;
pub mod daemon;
pub mod doctor;
pub mod edit;
pub mod fmt;
pub mod ical;
pub mod introspect;
pub mod keys;
pub mod legacy;
pub mod linear;
pub mod model;
pub mod notify;
pub mod oauth;
pub mod output;
pub mod protocols;
pub mod quickadd;
pub mod recur;
pub mod remind;
pub mod settings;
pub mod store;
pub mod sync;
pub mod tz;
pub mod update;
pub mod webcal;

/// Opens a link in the default browser or app (`open` on macOS, `xdg-open`
/// elsewhere). Returns once it has started; it is reaped in the background.
pub fn open_url(url: &str) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let mut child = Command::new(opener).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}
