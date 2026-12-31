// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a command gives back, and how it is written: text for people, or a
//! `metadata` + `data` envelope (JSON, JSON lines, YAML, CSV) for programs.

use std::io::{IsTerminal, Write};

use chrono::{SecondsFormat, Utc};
use serde_json::{Map, Value, json};

pub const MAINTAINER: &str = "Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";
pub const WEBSITE: &str = "https://github.com/Spacecraft-Software/Calendar";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
    Jsonl,
    Yaml,
    Csv,
}

/// A finished command: the same result as data and as words.
#[derive(Debug)]
pub struct Done {
    pub data: Value,
    pub text: String,
    /// 0 unless the result itself is bad news (`doctor`, `sync`).
    pub exit: i32,
}

impl Done {
    pub fn new(data: Value, text: impl Into<String>) -> Self {
        Done { data, text: text.into(), exit: 0 }
    }
}

/// Exit codes: 0 success, 1 failure, 2 usage, 3 not found, 4 not allowed, 5 conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    General,
    Usage,
    NotFound,
    Denied,
    Conflict,
}

impl Code {
    pub fn exit(self) -> i32 {
        match self {
            Code::General => 1,
            Code::Usage => 2,
            Code::NotFound => 3,
            Code::Denied => 4,
            Code::Conflict => 5,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Code::General => "GENERAL",
            Code::Usage => "USAGE",
            Code::NotFound => "NOT_FOUND",
            Code::Denied => "PERMISSION_DENIED",
            Code::Conflict => "CONFLICT",
        }
    }
}

/// A failure, with the command to run next.
#[derive(Debug)]
pub struct Fail {
    pub code: Code,
    pub message: String,
    pub hint: String,
}

impl Fail {
    pub fn new(code: Code, message: impl Into<String>, hint: impl Into<String>) -> Self {
        Fail { code, message: message.into(), hint: hint.into() }
    }

    pub fn usage(message: impl Into<String>, hint: impl Into<String>) -> Self {
        Fail::new(Code::Usage, message, hint)
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl<E: std::fmt::Display> From<Text<E>> for Fail {
    fn from(e: Text<E>) -> Self {
        Fail::new(Code::General, e.0.to_string(), "calendar doctor --json")
    }
}

/// Wraps an error that only has words, so `?` can turn it into a [`Fail`].
#[derive(Debug)]
pub struct Text<E>(pub E);

/// UTC to the second, with `Z`.
pub fn utc(t: chrono::DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Text from invites and servers, made safe to print to a terminal: control
/// characters (escape sequences, carriage returns) become spaces.
pub fn plain(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// Drops null members; they only cost tokens.
fn prune(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|_, v| !v.is_null());
            m.values_mut().for_each(prune);
        }
        Value::Array(a) => a.iter_mut().for_each(prune),
        _ => {}
    }
}

/// Keeps only `fields` of each record.
pub fn select(data: &mut Value, fields: &[String]) -> Result<(), Fail> {
    let mut rows: Vec<&mut Map<String, Value>> = match data {
        Value::Array(a) => a.iter_mut().filter_map(Value::as_object_mut).collect(),
        Value::Object(m) => vec![m],
        _ => vec![],
    };
    let mut known: Vec<String> = rows.iter().flat_map(|r| r.keys().cloned()).collect();
    known.sort_unstable();
    known.dedup();
    if let Some(bad) = fields.iter().find(|f| !rows.is_empty() && !known.contains(f)) {
        return Err(Fail::usage(format!("no field “{bad}”"), format!("use --fields with any of: {}", known.join(","))));
    }
    rows.iter_mut().for_each(|r| r.retain(|k, _| fields.contains(k)));
    Ok(())
}

fn envelope(command: &str, data: &Value) -> Value {
    json!({
        "metadata": {
            "tool": "calendar",
            "version": env!("CARGO_PKG_VERSION"),
            "command": command,
            "timestamp": utc(Utc::now()),
            "maintainer": MAINTAINER,
            "website": WEBSITE,
        },
        "data": data,
    })
}

/// Block YAML. Strings are written as JSON strings, which YAML reads.
fn yaml(v: &Value, indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    let nested = |v: &Value| v.as_object().is_some_and(|m| !m.is_empty()) || v.as_array().is_some_and(|a| !a.is_empty());
    let entry = |head: String, v: &Value, out: &mut String| {
        if nested(v) {
            out.push_str(&format!("{pad}{head}\n"));
            yaml(v, indent + 2, out);
        } else {
            out.push_str(&format!("{pad}{head} {v}\n"));
        }
    };
    match v {
        Value::Object(m) if !m.is_empty() => m.iter().for_each(|(k, v)| entry(format!("{k}:"), v, out)),
        Value::Array(a) if !a.is_empty() => a.iter().for_each(|v| entry("-".into(), v, out)),
        v => out.push_str(&format!("{pad}{v}\n")),
    }
}

fn csv(data: &Value) -> String {
    let rows: Vec<&Value> = match data {
        Value::Array(a) => a.iter().collect(),
        v => vec![v],
    };
    let mut keys: Vec<&String> = rows.iter().filter_map(|r| r.as_object()).flat_map(Map::keys).collect();
    keys.sort_unstable();
    keys.dedup();
    let cell = |s: String| {
        // Event text comes from other people: no escape codes into a terminal.
        let s: String = s.chars().map(|c| if c.is_control() && !matches!(c, '\n' | '\t') { ' ' } else { c }).collect();
        // A leading = + - @ would run as a formula in a spreadsheet.
        let s = if s.starts_with(['=', '+', '-', '@', '\t']) { format!("'{s}") } else { s };
        if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let line = |cells: Vec<String>| cells.into_iter().map(cell).collect::<Vec<_>>().join(",") + "\n";
    let mut out = line(keys.iter().map(|k| k.to_string()).collect());
    for r in rows {
        out.push_str(&line(
            keys.iter()
                .map(|k| match r.get(k.as_str()) {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(s)) => s.clone(),
                    Some(v) => v.to_string(),
                })
                .collect(),
        ));
    }
    out
}

/// The whole of stdout for a result. `print0` ends each record with NUL.
pub fn render(format: Format, command: &str, mut done: Done, pretty: bool, print0: bool) -> String {
    prune(&mut done.data);
    if print0 {
        let rows = match done.data {
            Value::Array(a) => a,
            v => vec![v],
        };
        return rows.iter().map(|r| format!("{r}\0")).collect();
    }
    let doc = || envelope(command, &done.data);
    match format {
        Format::Text => done.text + "\n",
        Format::Json if pretty => format!("{:#}\n", doc()),
        Format::Json => format!("{}\n", doc()),
        Format::Jsonl => match &done.data {
            Value::Array(a) => a.iter().map(|r| format!("{r}\n")).collect(),
            v => format!("{v}\n"),
        },
        Format::Yaml => {
            let mut out = String::new();
            yaml(&doc(), 0, &mut out);
            out
        }
        Format::Csv => csv(&done.data),
    }
}

/// Writes to stdout. A closed pipe (`| head`) is not an error.
pub fn out(s: &str) -> std::io::Result<()> {
    let mut o = std::io::stdout().lock();
    match o.write_all(s.as_bytes()).and_then(|()| o.flush()) {
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

/// A failure on stderr: one JSON object for programs, two lines for people.
pub fn report(fail: &Fail, format: Format, command: &str) {
    if format == Format::Text {
        eprintln!("[ERROR] {}", plain(&fail.message));
        if !fail.hint.is_empty() {
            eprintln!("        hint: {}", plain(&fail.hint));
        }
        return;
    }
    let e = json!({"error": {
        "code": fail.code.name(),
        "exit_code": fail.code.exit(),
        "message": fail.message,
        "hint": fail.hint,
        "timestamp": utc(Utc::now()),
        "command": command,
        "docs_url": WEBSITE,
    }});
    eprintln!("{e}");
}

/// A warning on stderr, unless `--quiet`.
pub fn warn(quiet: bool, message: &str) {
    if !quiet {
        eprintln!("[WARN] {}", plain(message));
    }
}

/// The default format when none was asked for.
pub fn default_format() -> Format {
    if crate::protocols::is_agent() || !std::io::stdout().is_terminal() { Format::Json } else { Format::Text }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: CLD-SRS-024
    #[test]
    fn envelope_drops_nulls_and_formats_agree() {
        let done = || Done::new(json!([{"id": "a", "title": "=x, \"y\"", "location": null}]), "text");
        let v: Value = serde_json::from_str(&render(Format::Json, "calendar event list", done(), false, false)).unwrap();
        assert_eq!(v["data"], json!([{"id": "a", "title": "=x, \"y\""}]));
        assert!(v["metadata"]["timestamp"].as_str().unwrap().ends_with('Z'));
        assert_eq!(render(Format::Csv, "c", done(), false, false), "id,title\na,\"'=x, \"\"y\"\"\"\n");
        assert!(render(Format::Yaml, "c", done(), false, false).contains("data:\n  -\n    id: \"a\"\n"));
    }

    #[test]
    fn unknown_field_is_refused() {
        let mut d = json!([{"id": 1, "title": "t"}]);
        assert!(select(&mut d, &["nope".into()]).is_err());
        select(&mut d, &["id".into()]).unwrap();
        assert_eq!(d, json!([{"id": 1}]));
    }
}
