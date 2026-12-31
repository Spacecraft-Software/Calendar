// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built program, as a script or an agent calls it.

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("calendar-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Home(dir)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_calendar"))
            .env("CALENDAR_CONFIG", self.0.join("config.toml"))
            .env("XDG_DATA_HOME", &self.0)
            .env("TZ", "UTC")
            // The host's accessibility settings must not change what is tested.
            .env("TERM", "xterm")
            .env_remove("SPACECRAFT_A11Y")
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

// Verifies: CLD-SRS-020, CLD-SRS-021, CLD-SRS-022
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

// Verifies: CLD-SRS-020, CLD-SRS-024
#[test]
fn programs_get_utc_envelopes_and_exit_codes() {
    let home = Home::new("json");
    home.json(&["event", "create", "lunch", "tomorrow", "1pm"]);
    // A pipe means JSON without asking.
    let v = home.json(&["agenda"]);
    assert_eq!(v["metadata"]["tool"], "calendar");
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
    assert_eq!(first.lines().next(), Some(concat!("calendar ", env!("CARGO_PKG_VERSION"))));
    let tools = home.json(&["schema", "--format", "anthropic"]);
    assert!(tools["data"].as_array().unwrap().iter().any(|t| t["name"] == "event_delete" && t["input_schema"].is_object()));
}

// Verifies: CLD-SRS-023
#[test]
fn a_dry_run_writes_nothing() {
    let home = Home::new("dry");
    let ics = home.0.join("in.ics");
    std::fs::write(&ics, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\r\nDTSTART:20990101T100000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
        .unwrap();
    let file = ics.to_str().unwrap();
    for args in
        [&["event", "create", "lunch", "--dry-run"][..], &["import", file, "--dry-run"], &[file, "--dry-run"], &["sync", "--dry-run"]]
    {
        assert!(home.run(args).status.success(), "{args:?}");
        assert!(!home.0.join("cal.db").exists(), "{args:?} created the calendar file");
    }
}

// Verifies: CLD-SRS-025
#[test]
fn a_saved_event_is_not_reported_as_failed() {
    let home = Home::new("fields");
    let o = home.run(&["event", "create", "lunch", "tomorrow", "--fields", "bogus"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(home.count(), 1);
    assert_eq!(home.run(&["agenda", "--fields", "bogus"]).status.code(), Some(2));
}

#[test]
fn usage_and_command_names() {
    let home = Home::new("names");
    assert_eq!(home.run(&["event"]).status.code(), Some(2));
    // `--db` comes first here, and its value is not the command.
    assert_eq!(home.json(&["events", "list"])["metadata"]["command"], "calendar event list");
    let described = home.json(&["describe"]);
    let writes =
        |name: &str| described["data"]["commands"].as_array().unwrap().iter().find(|c| c["command"] == name).unwrap()["writes"].clone();
    for name in ["update", "account add caldav", "account add icloud"] {
        assert_eq!(writes(name), true, "{name}");
    }
}

/// Feeds accessible mode `input` and returns what it printed.
fn session(home: &Home, flags: &[&str], input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_calendar"))
        .env("CALENDAR_CONFIG", home.0.join("config.toml"))
        .env("XDG_DATA_HOME", &home.0)
        .env_remove("AI_AGENT")
        .env_remove("AGENT")
        .env_remove("CI")
        .arg("--db")
        .arg(home.0.join("cal.db"))
        .arg("--accessible")
        .args(flags)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), input.as_bytes()).unwrap();
    let started = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > std::time::Duration::from_secs(30) {
            child.kill().unwrap();
            panic!("accessible mode hung on {input:?}");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let o = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
}

// Verifies: CLD-SRS-050
#[test]
fn accessible_mode_keeps_dry_run_and_can_ask() {
    let home = Home::new("linear");
    assert!(session(&home, &["--dry-run"], "add lunch tomorrow 1pm\nquit\n").contains("Would add"));
    assert!(!home.0.join("cal.db").exists());
    // The password prompt reads stdin while the session is reading it too.
    // Nothing listens on port 1, so this fails at once.
    let out = session(&home, &[], "account add caldav http://127.0.0.1:1 me\nsecret\nquit\n");
    // The password went to the command: it was not read as another line.
    assert!(out.contains("[ERROR]") && !out.contains("did not understand"), "{out}");
    // Lines only: nothing moves the cursor or redraws.
    assert!(!out.chars().any(|c| c.is_control() && c != '\n'), "{out:?}");
}

/// Calls one MCP tool and returns its result.
fn mcp(home: &Home, flags: &[&str], name: &str, arguments: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_calendar"))
        .env("CALENDAR_CONFIG", home.0.join("config.toml"))
        .env("XDG_DATA_HOME", &home.0)
        .arg("--db")
        .arg(home.0.join("cal.db"))
        .args(flags)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let call = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": arguments}});
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), format!("{call}\n").as_bytes()).unwrap();
    serde_json::from_slice::<Value>(&child.wait_with_output().unwrap().stdout).unwrap()["result"].clone()
}

// Verifies: CLD-SRS-023
#[test]
fn mcp_keeps_previews() {
    let home = Home::new("mcp");
    let lunch = serde_json::json!({"text": ["lunch"]});
    assert_eq!(mcp(&home, &["--dry-run"], "event_create", lunch)["isError"], false);
    assert!(!home.0.join("cal.db").exists());
    let refused = mcp(&home, &[], "event_create", serde_json::json!({"text": ["lunch"], "dry_run": "true"}));
    assert_eq!(refused["isError"], true);
    assert!(!home.0.join("cal.db").exists());
}

// Verifies: CLD-SRS-023
#[test]
fn previews_leave_no_files_behind() {
    let home = Home::new("nofiles");
    for args in [&["event", "create", "lunch", "--dry-run"][..], &["bar", "--dry-run"], &["--bar", "--dry-run"]] {
        // No --db: the default place must not be created.
        let o = Command::new(env!("CARGO_BIN_EXE_calendar"))
            .env("CALENDAR_CONFIG", home.0.join("config.toml"))
            .env("XDG_DATA_HOME", &home.0)
            .args(args)
            .output()
            .unwrap();
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(!home.0.join("calendar").exists(), "{args:?}");
    }
    // After `--`, `--bar` is a file name, not the command.
    let o = home.run(&["import", "--", "--bar"]);
    assert!(error(&o)["message"].as_str().unwrap().contains("--bar"), "{o:?}");
}

// Verifies: CLD-SRS-028
#[test]
fn csv_carries_no_escape_codes() {
    let home = Home::new("csv");
    let ics = home.0.join("in.ics");
    std::fs::write(&ics, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:x\u{1b}]0;y\u{7}\r\nDTSTART:20990101T100000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
        .unwrap();
    home.json(&["import", ics.to_str().unwrap()]);
    let o = home.run(&["event", "list", "--from", "2099-01-01", "--format", "csv"]);
    let out = String::from_utf8(o.stdout).unwrap();
    assert!(out.contains("]0;y"), "{out}");
    assert!(!out.chars().any(|c| c.is_control() && c != '\n'), "{out:?}");
}

// Verifies: CLD-SRS-043
#[test]
fn the_calendar_from_the_old_name_is_taken_over() {
    let home = Home::new("oldname");
    let old = home.0.join("calinator");
    std::fs::create_dir_all(&old).unwrap();
    let old_db = old.join("calinator.db");
    let made = Command::new(env!("CARGO_BIN_EXE_calendar"))
        .env("CALENDAR_CONFIG", home.0.join("config.toml"))
        .args(["event", "create", "lunch", "tomorrow", "--db"])
        .arg(&old_db)
        .output()
        .unwrap();
    assert!(made.status.success());
    let before = std::fs::read(&old_db).unwrap();
    let count = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_calendar"))
            // The old spelling of the variable still counts.
            .env("CALINATOR_CONFIG", home.0.join("config.toml"))
            .env_remove("CALENDAR_CONFIG")
            .env("XDG_DATA_HOME", &home.0)
            .args(args)
            .output()
            .unwrap();
        serde_json::from_slice::<Value>(&o.stdout).unwrap()["data"].as_array().unwrap().len()
    };
    let new_db = home.0.join("calendar/calendar.db");
    assert_eq!(count(&["event", "list", "--dry-run"]), 1);
    assert!(!new_db.exists(), "a preview copied the calendar");
    assert_eq!(count(&["event", "list"]), 1);
    assert!(new_db.exists());
    assert_eq!(std::fs::read(&old_db).unwrap(), before, "the old file was changed");
}

// Verifies: CLD-SRS-043
#[test]
fn the_first_runs_can_start_together() {
    let home = Home::new("together");
    let old = home.0.join("data/calinator");
    let old_config = home.0.join("conf/calinator");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&old_config).unwrap();
    std::fs::write(old_config.join("config.toml"), "clock_24h = true\n").unwrap();
    let run = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_calendar"));
        c.env("XDG_DATA_HOME", home.0.join("data"))
            .env("XDG_CONFIG_HOME", home.0.join("conf"))
            // Set but empty: the same as not set.
            .env("CALENDAR_CONFIG", "")
            .env_remove("CALINATOR_CONFIG")
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    };
    let db = old.join("calinator.db");
    assert!(run(&["event", "create", "lunch", "tomorrow", "--db"]).arg(&db).output().unwrap().status.success());
    let _ = std::fs::remove_dir_all(home.0.join("conf/calendar"));

    let all: Vec<_> = (0..8).map(|_| run(&["event", "list"]).spawn().unwrap()).collect();
    for child in all {
        let o = child.wait_with_output().unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&o.stderr)));
        assert_eq!(v["data"].as_array().unwrap().len(), 1);
    }
    let left: Vec<_> = std::fs::read_dir(home.0.join("data/calendar")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert!(!left.iter().any(|n| n.to_string_lossy().contains("part-")), "{left:?}");
    assert_eq!(std::fs::read_to_string(home.0.join("conf/calendar/config.toml")).unwrap(), "clock_24h = true\n");
}

// Verifies: CLD-SRS-043
#[test]
fn a_failed_copy_stops_and_leaves_the_old_calendar_alone() {
    let home = Home::new("nocopy");
    std::fs::create_dir_all(home.0.join("calinator")).unwrap();
    let db = home.0.join("calinator/calinator.db");
    home.json(&["event", "create", "lunch", "--db", db.to_str().unwrap()]);
    let before = std::fs::read(&db).unwrap();
    // A file where the new folder goes: the copy cannot be made.
    std::fs::write(home.0.join("calendar"), "").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_calendar"))
        .env("CALENDAR_CONFIG", home.0.join("config.toml"))
        .env("XDG_DATA_HOME", &home.0)
        .args(["event", "create", "dinner"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(std::fs::read(&db).unwrap(), before);
}

/// Standard §3.2.2: a build with overflow checks off must say so.
#[test]
fn overflow_checks_are_on() {
    let wrapped = std::panic::catch_unwind(|| std::hint::black_box(u8::MAX) + std::hint::black_box(1u8));
    assert!(wrapped.is_err(), "overflow checks are off in this build");
}
