// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::IsTerminal;

use calinator::cli::{self, Cli, Command, Global};
use calinator::output::{self, Code, Done, Fail, Format, Text};
use calinator::settings::Settings;
use calinator::store::Store;
use calinator::{introspect, linear, protocols, update};
use clap::Parser;
use clap::error::ErrorKind;
use serde_json::json;

/// Global options whose value is the next argument.
const TAKES_VALUE: [&str; 6] = ["--db", "--format", "--fields", "--color", "--theme", "--term-protocols"];

/// The command's full name, e.g. `calinator event create`, however it was typed.
fn command_name(args: &[String]) -> String {
    let mut name = "calinator".to_string();
    let Ok(matches) = cli::tree().try_get_matches_from(args) else { return name };
    let mut at = &matches;
    while let Some((sub, next)) = at.subcommand() {
        name = format!("{name} {sub}");
        at = next;
    }
    name
}

/// What the command line was before parsing.
struct Invocation {
    args: Vec<String>,
    /// A `.ics` file or webcal link handed over by the desktop.
    open: Option<String>,
}

fn invocation() -> Result<Invocation, Fail> {
    let mut args: Vec<String> = std::env::args().collect();
    // Control characters have no place in an argument; they hide things.
    if args.iter().any(|a| a.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))) {
        return Err(Fail::usage("an argument holds a control character", "calinator --help"));
    }
    let file = |a: &String| a.ends_with(".ics") || a.starts_with("webcal") || a.starts_with("file://");
    // The first word that is neither an option nor an option's value.
    let mut at = 1;
    while args.get(at).is_some_and(|a| a.starts_with('-') && a != "--bar") {
        at += if TAKES_VALUE.contains(&args[at].as_str()) { 2 } else { 1 };
    }
    // `--bar` is what Waybar configs call; only where a command goes.
    if args.get(at).is_some_and(|a| a == "--bar") {
        args[at] = "bar".into();
    }
    let open = args.get(at).is_some_and(file).then(|| args.remove(at));
    Ok(Invocation { args, open })
}

/// `--format`, `--json`, or the default for this stdout. `schema` takes the
/// provider names in `--format` too.
fn format_of(global: &Global, command: Option<&Command>) -> Result<(Format, Option<String>), Fail> {
    let schema = matches!(command, Some(Command::Schema));
    let format = match global.format.as_deref() {
        None if global.json => Format::Json,
        None => output::default_format(),
        Some("json") => Format::Json,
        Some("jsonl") => Format::Jsonl,
        Some("yaml") => Format::Yaml,
        Some("csv") => Format::Csv,
        Some("explore") => {
            // There is no second browser to open: the app is it.
            output::warn(global.quiet, "explore is the app itself (run calinator); writing JSON");
            Format::Json
        }
        Some(p @ ("anthropic" | "openai" | "gemini" | "mcp")) if schema => return Ok((Format::Json, Some(p.to_string()))),
        Some(other) => return Err(Fail::usage(format!("no format {other}"), "use --format json, jsonl, yaml or csv")),
    };
    Ok((format, None))
}

/// Accessible mode: the flag, then `SPACECRAFT_A11Y`, then the settings file,
/// then a dumb terminal.
fn accessible(global: &Global) -> bool {
    if global.accessible || global.no_accessible {
        return global.accessible;
    }
    match std::env::var("SPACECRAFT_A11Y").as_deref() {
        Ok("1") => return true,
        Ok("0") => return false,
        _ => {}
    }
    if let Some(on) = Settings::from_file().and_then(Result::ok).and_then(|s| s.accessibility.enabled) {
        return on;
    }
    std::env::var("TERM").is_ok_and(|t| t == "dumb")
}

fn app(global: &Global, open: Option<String>) -> Result<(), Fail> {
    let db = cli::db_path(global);
    let linear = accessible(global);
    let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let mono = global.no_color || global.color.as_deref() == Some("never");
    calinator::app::theme::set_overrides(global.theme.clone(), linear, mono);
    if protocols::is_agent() || !(tty || linear) {
        return Err(Fail::usage("the app needs a person at a terminal", "calinator agenda --json"));
    }
    if global.dry_run && !linear {
        return Err(Fail::usage("--dry-run is for commands, not the app", "calinator event create lunch tomorrow 1pm --dry-run"));
    }
    let message = open.map(|what| cli::import(&db, &what, None, global.dry_run).unwrap_or_else(|e| format!("⚠ {e}")));
    let preview = global.dry_run;
    let store = if preview { Store::open_preview(&db) } else { Store::open(&db) }
        .and_then(|s| s.ensure_calendar().map(|()| s))
        .map_err(|e| Fail::from(Text(format!("cannot open the calendar file {}: {e}", db.display()))))?;
    if linear {
        drop(store);
        return linear::run(db, message, global).map_err(|e| Fail::from(Text(e)));
    }
    calinator::app::run(store, &db, message).map_err(|e| Fail::from(Text(e)))
}

fn version() -> Done {
    let version = env!("CARGO_PKG_VERSION");
    Done::new(
        json!({"version": version, "maintainer": output::MAINTAINER, "website": output::WEBSITE}),
        format!("calinator {version}\nMaintained by {}\n{}", output::MAINTAINER, output::WEBSITE),
    )
}

/// Writes the result; `exit` if it got out.
fn print(s: &str, exit: i32) -> i32 {
    match output::out(s) {
        Ok(()) => exit,
        Err(e) => {
            eprintln!("[ERROR] cannot write the result: {e}");
            Code::General.exit()
        }
    }
}

fn run(invocation: Invocation) -> i32 {
    let machine = if protocols::is_agent() || !std::io::stderr().is_terminal() { Format::Json } else { Format::Text };
    let cli = match Cli::try_parse_from(&invocation.args) {
        Ok(c) => c,
        Err(e) if e.kind() == ErrorKind::DisplayHelp => return print(&e.render().to_string(), 0),
        Err(e) if e.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            if machine == Format::Text {
                eprint!("{}", e.render());
            }
            output::report(&Fail::usage("a subcommand is missing", "calinator describe --json"), machine, "calinator");
            return Code::Usage.exit();
        }
        Err(e) => {
            let message = e.render().to_string();
            let first = message.lines().next().unwrap_or_default().trim_start_matches("error: ");
            output::report(&Fail::usage(first, "calinator --help"), machine, "calinator");
            return Code::Usage.exit();
        }
    };
    let Cli { global, command } = cli;
    if let Some(list) = &global.term_protocols {
        protocols::set_flag(list);
    }
    let name = command_name(&invocation.args);
    // A desktop file with --dry-run is just a preview of the import.
    let mut open = invocation.open;
    let command = match command {
        None if global.dry_run && open.is_some() => open.take().map(|what| Command::Import { what, calendar: None }),
        c => c,
    };
    // --version stays plain text unless a format is asked for: the updater reads it.
    let asked = global.json || global.format.is_some();
    let (format, provider) = match format_of(&global, command.as_ref()) {
        Ok(f) => f,
        Err(f) => {
            output::report(&f, machine, &name);
            return f.code.exit();
        }
    };
    let error_format = if format == Format::Text { Format::Text } else { Format::Json };
    let format = if global.version && !asked { Format::Text } else { format };
    // Waybar defines the bar's JSON, so it is written as it is.
    let bar = matches!(command, Some(Command::Bar));
    let result = match &command {
        _ if global.version => Ok(version()),
        None => match app(&global, open) {
            Ok(()) => return 0,
            Err(f) => Err(f),
        },
        Some(Command::Schema) => Ok(introspect::schema(provider.as_deref())),
        Some(Command::Describe) => Ok(introspect::describe()),
        Some(Command::Mcp) => match introspect::serve(global.db.as_deref(), global.dry_run) {
            Ok(()) => return 0,
            Err(e) => Err(Fail::from(Text(e))),
        },
        Some(Command::Update) => update::command(global.dry_run),
        Some(c) => cli::execute(&global, c),
    };
    // Once something is saved, a bad --fields must not turn success into a
    // failure: a retry would do it twice.
    let saved = !global.dry_run && introspect::writes(name.trim_start_matches("calinator "));
    let result = result.and_then(|mut done| {
        if !global.fields.is_empty() {
            let mut data = done.data.clone();
            match output::select(&mut data, &global.fields) {
                Ok(()) => done.data = data,
                Err(f) if saved => output::warn(global.quiet, &format!("{}; all fields are shown", f.message)),
                Err(f) => return Err(f),
            }
        }
        Ok(done)
    });
    match result {
        Ok(done) if bar => print(&format!("{}\n", done.data), done.exit),
        Ok(done) => {
            let exit = done.exit;
            print(&output::render(format, &name, done, std::io::stdout().is_terminal(), global.print0), exit)
        }
        Err(f) => {
            output::report(&f, error_format, &name);
            f.code.exit()
        }
    }
}

fn main() {
    let code = match invocation() {
        Ok(i) => run(i),
        Err(f) => {
            output::report(&f, Format::Text, "calinator");
            f.code.exit()
        }
    };
    std::process::exit(code);
}
