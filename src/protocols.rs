// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which terminal protocols Calendar speaks, and when. Nothing is sent to a
//! pipe, to an agent, to CI or to a dumb terminal; a user override beats all
//! of that except the pipe rule.

use std::io::{IsTerminal, Write};
use std::sync::OnceLock;

/// Environment variable holding the override list, e.g. `-all,+progress`.
pub const ENV: &str = "SPACECRAFT_TERM_PROTOCOLS";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Keyboard,
    Clipboard,
    Progress,
    Pointer,
}

impl Protocol {
    fn name(self) -> &'static str {
        match self {
            Protocol::Keyboard => "keyboard",
            Protocol::Clipboard => "clipboard",
            Protocol::Progress => "progress",
            Protocol::Pointer => "pointer",
        }
    }
}

static FLAG: OnceLock<String> = OnceLock::new();

/// Records `--term-protocols`; only the first call counts.
pub fn set_flag(list: &str) {
    let _ = FLAG.set(list.to_string());
}

/// Is an AI agent or CI driving this process? Presence decides, not the value:
/// harnesses export descriptive strings. `CI` alone is read as a boolean.
pub fn agent_env(var: impl Fn(&str) -> Option<String>) -> bool {
    let set = |n: &str| var(n).is_some_and(|v| !v.is_empty());
    set("AI_AGENT") || set("AGENT") || var("CI").is_some_and(|v| !matches!(v.as_str(), "" | "0" | "false"))
}

pub fn is_agent() -> bool {
    agent_env(|n| std::env::var(n).ok())
}

/// The last `+name`, `-name` or `+all`/`-all` that names `p` in `list`.
fn forced(list: &str, p: Protocol) -> Option<bool> {
    list.split(',').rev().find_map(|item| {
        let item = item.trim();
        let (on, name) = match item.split_at_checked(1)? {
            ("+", n) => (true, n),
            ("-", n) => (false, n),
            _ => return None,
        };
        (name == p.name() || name == "all").then_some(on)
    })
}

/// OSC 9;4 has another meaning (a desktop notification) on many terminals,
/// so only terminals known to read it as progress get it.
fn shows_progress(var: impl Fn(&str) -> Option<String>) -> bool {
    let program = var("TERM_PROGRAM").unwrap_or_default().to_ascii_lowercase();
    let term = var("TERM").unwrap_or_default();
    var("WT_SESSION").is_some()
        || var("ConEmuPID").is_some()
        || var("ConEmuANSI").as_deref() == Some("ON")
        || ["ghostty", "vscode", "rio", "contour"].iter().any(|t| program.contains(t))
        || term.starts_with("foot")
}

fn decide(p: Protocol, flag: Option<&str>, tty: bool, var: impl Fn(&str) -> Option<String>) -> bool {
    // An agent gets no escape sequences, even when a protocol is forced on.
    if !tty || agent_env(&var) {
        return false;
    }
    let env = var(ENV).unwrap_or_default();
    if let Some(on) = flag.and_then(|f| forced(f, p)).or_else(|| forced(&env, p)) {
        return on;
    }
    let term = var("TERM").unwrap_or_default();
    if term.is_empty() || term == "dumb" {
        return false;
    }
    p != Protocol::Progress || shows_progress(var)
}

/// Should `p` be used on a stream that is (or is not) a terminal?
pub fn enabled(p: Protocol, tty: bool) -> bool {
    decide(p, FLAG.get().map(String::as_str), tty, |n| std::env::var(n).ok())
}

/// Copies through the terminal (OSC 52). `false` when not allowed or failed.
pub fn copy(text: &str) -> bool {
    use base64::Engine;
    let mut out = std::io::stdout();
    if !enabled(Protocol::Clipboard, out.is_terminal()) {
        return false;
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(text);
    write!(out, "\x1b]52;c;{b64}\x1b\\").and_then(|()| out.flush()).is_ok()
}

/// A spinner in the terminal's tab or task bar (OSC 9;4) until dropped.
#[derive(Debug)]
#[must_use]
pub struct Progress(bool);

pub fn progress() -> Progress {
    let mut err = std::io::stderr();
    let on = enabled(Protocol::Progress, err.is_terminal());
    if on {
        let _ = write!(err, "\x1b]9;4;3\x1b\\");
    }
    Progress(on)
}

impl Drop for Progress {
    fn drop(&mut self) {
        if self.0 {
            let _ = write!(std::io::stderr(), "\x1b]9;4;0\x1b\\");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |n| pairs.iter().find(|p| p.0 == n).map(|p| p.1.to_string())
    }

    // Verifies: CLD-SRS-029
    #[test]
    fn agents_are_found_by_presence() {
        assert!(agent_env(env(&[("AI_AGENT", "claude-code_2-1_agent")])));
        assert!(!agent_env(env(&[("AI_AGENT", "")])));
        assert!(!agent_env(env(&[("CI", "false")])));
        // CLAUDECODE alone is informational.
        assert!(!agent_env(env(&[("CLAUDECODE", "1")])));
    }

    // Verifies: CLD-SRS-029
    #[test]
    fn gates_and_overrides() {
        let p = Protocol::Keyboard;
        let term = [("TERM", "xterm-ghostty")];
        assert!(decide(p, None, true, env(&term)));
        assert!(!decide(p, None, false, env(&term)));
        assert!(!decide(p, None, true, env(&[("TERM", "dumb")])));
        assert!(!decide(p, None, true, env(&[("TERM", "xterm"), ("AGENT", "x")])));
        assert!(!decide(p, Some("-all"), true, env(&term)));
        // Forcing does not reach an agent.
        assert!(!decide(p, Some("+keyboard"), true, env(&[("TERM", "xterm"), ("AI_AGENT", "x")])));
        // The flag beats the variable.
        assert!(decide(p, Some("+keyboard"), true, env(&[("TERM", "xterm"), (ENV, "-all")])));
    }

    #[test]
    fn progress_needs_a_known_terminal() {
        let p = Protocol::Progress;
        assert!(decide(p, None, true, env(&[("TERM", "xterm"), ("TERM_PROGRAM", "ghostty")])));
        assert!(!decide(p, None, true, env(&[("TERM", "xterm-256color")])));
    }
}
