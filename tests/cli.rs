// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built program, as a script or an agent calls it.

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("calinator-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Home(dir)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_calinator"))
            .env("CALINATOR_CONFIG", self.0.join("config.toml"))
            .env("XDG_DATA_HOME", &self.0)
            .env("TZ", "UTC")
            .arg("--db")
            .arg(self.0.join("cal.db"))
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn json(&self, args: &[&str]) -> Value {
        let o = self.run(args);
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }

    fn count(&self) -> usize {
        self.json(&["event", "list", "--json"])["data"].as_array().unwrap().len()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn error(o: &Output) -> Value {
    serde_json::from_slice::<Value>(&o.stderr).unwrap()["error"].clone()
}

#[test]
fn nothing_is_deleted_by_accident() {
    let home = Home::new("delete");
    let made = home.json(&["event", "create", "standup", "every", "day", "9am", "--json"]);
    let id = made["data"]["id"].as_str().unwrap().to_string();
    let before = home.count();
    assert!(before > 1);

    // A flag that does not exist is refused, not skipped.
    let o = home.run(&["event", "delete", &id, "--scope", "all", "--yes", "--dryrun"]);
    assert_eq!((o.status.code(), error(&o)["code"].as_str()), (Some(2), Some("USAGE")));
    // A repeating event has no default scope.
    let o = home.run(&["event", "delete", &id, "--yes"]);
    assert_eq!(o.status.code(), Some(2));
    // No one to ask: --yes is required.
    let o = home.run(&["event", "delete", &id, "--scope", "all"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(error(&o)["hint"].as_str().unwrap().contains("--yes"));
    // A preview changes nothing.
    assert_eq!(home.json(&["event", "delete", &id, "--scope", "all", "--dry-run"])["data"]["dry_run"], true);
    assert_eq!(home.count(), before);

    home.json(&["event", "delete", &id, "--scope", "all", "--yes"]);
    assert_eq!(home.count(), 0);
}

#[test]
fn programs_get_utc_envelopes_and_exit_codes() {
    let home = Home::new("json");
    home.json(&["event", "create", "lunch", "tomorrow", "1pm"]);
    // A pipe means JSON without asking.
    let v = home.json(&["agenda"]);
    assert_eq!(v["metadata"]["tool"], "calinator");
    let e = &v["data"][0];
    assert!(e["start"].as_str().unwrap().ends_with("T13:00:00Z"), "{e}");
    assert!(e.get("location").is_none(), "nulls are left out");
    assert_eq!(home.json(&["agenda", "--fields", "title"])["data"][0], serde_json::json!({"title": "lunch"}));

    for (args, code) in [(&["event", "delete", "nope", "--yes"][..], 3), (&["nonsense"][..], 2), (&["agenda", "--format", "xml"][..], 2)] {
        assert_eq!(home.run(args).status.code(), Some(code), "{args:?}");
    }
    // The app is not for pipes.
    assert_eq!(home.run(&[]).status.code(), Some(2));
    let first = String::from_utf8(home.run(&["--version"]).stdout).unwrap();
    assert_eq!(first.lines().next(), Some(concat!("calinator ", env!("CARGO_PKG_VERSION"))));
    let tools = home.json(&["schema", "--format", "anthropic"]);
    assert!(tools["data"].as_array().unwrap().iter().any(|t| t["name"] == "event_delete" && t["input_schema"].is_object()));
}

/// Standard §3.2.2: a build with overflow checks off must say so.
#[test]
fn overflow_checks_are_on() {
    let wrapped = std::panic::catch_unwind(|| std::hint::black_box(u8::MAX) + std::hint::black_box(1u8));
    assert!(wrapped.is_err(), "overflow checks are off in this build");
}
