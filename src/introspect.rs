// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `schema`, `describe` and `mcp`: the command tree told to programs. All three
//! are read from the clap definition, so they cannot drift from the parser.

use std::io::{BufRead, Write};
use std::path::Path;
use std::process::{Command as Process, Stdio};

use clap::{Arg, ArgAction, Command};
use serde_json::{Map, Value, json};

use crate::cli;
use crate::output::{Done, Fail, MAINTAINER, WEBSITE};

/// Commands that change something, and take `--dry-run`.
const WRITES: [&str; 11] = [
    "event create",
    "event edit",
    "event delete",
    "import",
    "sync",
    "account add caldav",
    "account add icloud",
    "account add vdir",
    "account remove",
    "daemon",
    "update",
];
/// Commands that need `--yes` when no one can be asked.
const DESTRUCTIVE: [&str; 2] = ["event delete", "account remove"];
/// Commands that read a password, which no agent handles.
const READS_PASSWORD: [&str; 2] = ["account add caldav", "account add icloud"];
/// Not offered over MCP: passwords, the program file, system services, and
/// commands that are about the program itself.
const NOT_MCP: [&str; 8] = ["account add caldav", "account add icloud", "update", "daemon", "bar", "schema", "describe", "mcp"];

/// Does the command at this path (e.g. `event create`) change something?
pub fn writes(path: &str) -> bool {
    WRITES.contains(&path)
}

fn leaves<'a>(c: &'a Command, path: &str, out: &mut Vec<(String, &'a Command)>) {
    for sub in c.get_subcommands().filter(|s| s.get_name() != "help") {
        let name = format!("{path}{}", sub.get_name());
        if sub.has_subcommands() {
            // `calendar` alone already means `calendar list`.
            leaves(sub, &format!("{name} "), out);
        } else {
            out.push((name, sub));
        }
    }
}

fn many(a: &Arg) -> bool {
    matches!(a.get_action(), ArgAction::Append)
}

fn property(a: &Arg) -> Value {
    let help = a.get_help().map(ToString::to_string).unwrap_or_else(|| a.get_id().to_string().replace('_', " "));
    let mut p = match a.get_action() {
        ArgAction::SetTrue => json!({"type": "boolean"}),
        ArgAction::Append => json!({"type": "array", "items": {"type": "string"}}),
        _ if a.get_id() == "days" => json!({"type": "integer", "minimum": 1, "maximum": 3660}),
        _ => json!({"type": "string"}),
    };
    let values: Vec<String> = a.get_possible_values().iter().map(|v| v.get_name().to_string()).collect();
    if !values.is_empty() && p["type"] == "string" {
        p["enum"] = json!(values);
    }
    p["description"] = json!(help);
    p
}

fn input_schema(name: &str, c: &Command) -> Value {
    let mut props = Map::new();
    let mut required = Vec::new();
    for a in c.get_arguments().filter(|a| a.get_id() != "help") {
        props.insert(a.get_id().to_string(), property(a));
        if a.is_required_set() {
            required.push(a.get_id().to_string());
        }
    }
    if WRITES.contains(&name) {
        props.insert("dry_run".into(), json!({"type": "boolean", "description": "Say what would happen; change nothing"}));
    }
    if DESTRUCTIVE.contains(&name) {
        props.insert("yes".into(), json!({"type": "boolean", "description": "Confirm the deletion"}));
    }
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

fn tools() -> Vec<(String, String, String, Value)> {
    let tree = cli::tree();
    let mut found = Vec::new();
    leaves(&tree, "", &mut found);
    found
        .into_iter()
        .map(|(name, c)| {
            let about = c.get_about().map(ToString::to_string).unwrap_or_else(|| name.clone());
            (name.replace(' ', "_"), name.clone(), about, input_schema(&name, c))
        })
        .collect()
}

/// `schema`: JSON Schema (draft 2020-12), or wrapped for one provider's API.
pub fn schema(provider: Option<&str>) -> Done {
    let list: Vec<Value> = tools()
        .into_iter()
        // A provider schema is a list of tools for a model: no passwords.
        .filter(|t| provider.is_none() || !READS_PASSWORD.contains(&t.1.as_str()))
        .map(|(id, command, about, schema)| match provider {
            Some("anthropic") => json!({"name": id, "description": about, "input_schema": schema}),
            Some("openai") => json!({"type": "function", "function": {"name": id, "description": about, "parameters": schema}}),
            Some("gemini") => {
                let mut s = schema;
                if let Some(m) = s.as_object_mut() {
                    m.remove("additionalProperties");
                }
                json!({"name": id, "description": about, "parameters": s})
            }
            Some("mcp") => json!({"name": id, "description": about, "inputSchema": schema}),
            _ => json!({"name": id, "command": command, "description": about, "$schema": "https://json-schema.org/draft/2020-12/schema", "input": schema}),
        })
        .collect();
    let data = Value::Array(list);
    let text = format!("{data:#}");
    Done::new(data, text)
}

/// `describe`: what the program can do.
pub fn describe() -> Done {
    let commands: Vec<Value> = tools()
        .into_iter()
        .map(|(_, name, about, _)| {
            json!({"command": name, "description": about, "writes": WRITES.contains(&name.as_str()), "needs_yes": DESTRUCTIVE.contains(&name.as_str())})
        })
        .collect();
    let data = json!({
        "tool": "calendar",
        "version": env!("CARGO_PKG_VERSION"),
        "maintainer": MAINTAINER,
        "website": WEBSITE,
        "profile": if crate::protocols::is_agent() { "agent" } else { "human" },
        "formats": ["json", "jsonl", "yaml", "csv", "explore"],
        "exit_codes": {"0": "done", "1": "failed", "2": "usage", "3": "not found", "4": "not allowed", "5": "conflict"},
        "commands": commands,
    });
    let text = format!("{data:#}");
    Done::new(data, text)
}

/// The command line for a tool call. Values are joined to their flag or follow
/// `--`, so no value can be read as a flag.
fn argv(command: &str, args: &Map<String, Value>) -> Result<Vec<String>, Fail> {
    let tree = cli::tree();
    let mut node = &tree;
    for word in command.split(' ') {
        node = node.find_subcommand(word).ok_or_else(|| Fail::usage("no such tool", "calendar describe"))?;
    }
    let mut flags: Vec<String> = command.split(' ').map(String::from).collect();
    let mut positional = Vec::new();
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), String::from);
    for (key, value) in args {
        // A flag that is not a boolean is refused: dropping `"true"` would run
        // for real what was meant as a preview.
        let not_boolean = || Fail::usage(format!("“{key}” is true or false"), "calendar schema --json");
        if key == "dry_run" || key == "yes" {
            if value.as_bool().ok_or_else(not_boolean)? {
                flags.push(format!("--{}", key.replace('_', "-")));
            }
            continue;
        }
        let a = node
            .get_arguments()
            .find(|a| a.get_id() == key.as_str())
            .ok_or_else(|| Fail::usage(format!("{command} has no argument “{key}”"), "calendar schema --json"))?;
        let values: Vec<String> = match value {
            Value::Array(list) if many(a) => list.iter().map(text).collect(),
            v => vec![text(v)],
        };
        if a.is_positional() {
            positional.push((a.get_index().unwrap_or(usize::MAX), values));
        } else if let Some(long) = a.get_long() {
            if matches!(a.get_action(), ArgAction::SetTrue) {
                if value.as_bool().ok_or_else(not_boolean)? {
                    flags.push(format!("--{long}"));
                }
            } else {
                flags.extend(values.iter().map(|v| format!("--{long}={v}")));
            }
        }
    }
    positional.sort_by_key(|p| p.0);
    if !positional.is_empty() {
        flags.push("--".into());
        flags.extend(positional.into_iter().flat_map(|p| p.1));
    }
    Ok(flags)
}

/// Runs a tool call in a child process, so its output cannot mix with the protocol.
fn call(db: Option<&Path>, dry_run: bool, params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or_default();
    let found = tools().into_iter().find(|t| t.0 == name && !NOT_MCP.contains(&t.1.as_str()));
    let result = found.ok_or_else(|| Fail::usage(format!("no tool {name}"), "calendar describe")).and_then(|t| {
        let line = argv(&t.1, params["arguments"].as_object().unwrap_or(&Map::new()))?;
        let exe = std::env::current_exe().map_err(|e| Fail::usage(e.to_string(), ""))?;
        let mut p = Process::new(exe);
        p.arg("--json");
        if let Some(db) = db {
            p.arg("--db").arg(db);
        }
        if dry_run {
            p.arg("--dry-run");
        }
        p.args(line).stdin(Stdio::null()).output().map_err(|e| Fail::usage(e.to_string(), ""))
    });
    match result {
        Ok(o) => {
            let ok = o.status.success();
            let text = if o.stdout.is_empty() { &o.stderr } else { &o.stdout };
            json!({"content": [{"type": "text", "text": String::from_utf8_lossy(text)}], "isError": !ok})
        }
        Err(f) => json!({"content": [{"type": "text", "text": f.message}], "isError": true}),
    }
}

/// One JSON-RPC request; `None` for notifications, which get no answer.
fn answer(db: Option<&Path>, dry_run: bool, request: &Value) -> Option<Value> {
    let id = request.get("id")?.clone();
    let params = &request["params"];
    let result = match request["method"].as_str().unwrap_or_default() {
        "initialize" => Ok(json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "calendar", "version": env!("CARGO_PKG_VERSION")},
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()
            .into_iter()
            .filter(|t| !NOT_MCP.contains(&t.1.as_str()))
            .map(|(name, _, description, schema)| json!({"name": name, "description": description, "inputSchema": schema}))
            .collect::<Vec<_>>()})),
        "tools/call" => Ok(call(db, dry_run, params)),
        other => Err(json!({"code": -32601, "message": format!("no method {other}")})),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
    })
}

/// Serves MCP over stdin and stdout, one message per line, until stdin ends.
/// Requests are answered in order: calendar writes must not overlap.
pub fn serve(db: Option<&Path>, dry_run: bool) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(request) => answer(db, dry_run, &request),
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}})),
        };
        if let Some(reply) = reply {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: CLD-SRS-027
    #[test]
    fn every_command_has_a_schema_and_secrets_stay_off_mcp() {
        let names: Vec<String> = tools().into_iter().map(|t| t.1).collect();
        for n in WRITES.iter().chain(&DESTRUCTIVE).chain(&NOT_MCP) {
            assert!(names.iter().any(|x| x == n), "{n} is not a command");
        }
        let listed = answer(None, false, &json!({"id": 1, "method": "tools/list"})).unwrap();
        let listed = listed["result"]["tools"].to_string();
        assert!(listed.contains("\"event_delete\"") && !listed.contains("caldav"));
        for provider in ["anthropic", "openai", "gemini", "mcp"] {
            let offered = schema(Some(provider)).data.to_string();
            assert!(offered.contains("event_delete") && !offered.contains("caldav") && !offered.contains("icloud"), "{provider}");
        }
    }

    // Verifies: CLD-SRS-026
    #[test]
    fn a_tool_argument_cannot_become_a_flag() {
        let args = json!({"text": ["--yes", "lunch"], "calendar": "--db=/x"});
        let line = argv("event create", args.as_object().unwrap()).unwrap();
        assert_eq!(line, ["event", "create", "--calendar=--db=/x", "--", "--yes", "lunch"]);
        assert!(argv("event create", json!({"nope": 1}).as_object().unwrap()).is_err());
    }
}
