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
    // `--bar` is what Waybar configs call.
    for a in &mut args {
        if a == "--bar" {
            *a = "bar".into();
        }
    }
    let file = |a: &String| a.ends_with(".ics") || a.starts_with("webcal") || a.starts_with("file://");
    let open = match args.get(1) {
        Some(a) if file(a) => Some(args.remove(1)),
        _ => None,
    };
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
    let message = open.map(|what| cli::import(&db, &what, None).unwrap_or_else(|e| format!("⚠ {e}")));
    let linear = accessible(global);
    let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let mono = global.no_color || global.color.as_deref() == Some("never");
    let flag = if mono { Some(musinator_themes::steelbore::MONO.to_string()) } else { global.theme.clone() };
    calinator::app::theme::set_overrides(flag, linear);
    if protocols::is_agent() || !(tty || linear) {
        return Err(Fail::usage("the app needs a person at a terminal", "calinator agenda --json"));
    }
    let store = Store::open(&db)
        .and_then(|s| s.ensure_calendar().map(|()| s))
        .map_err(|e| Fail::from(Text(format!("cannot open the calendar file {}: {e}", db.display()))))?;
    if linear {
        drop(store);
        return linear::run(db, message).map_err(|e| Fail::from(Text(e)));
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

fn run(invocation: Invocation) -> i32 {
    let machine = if protocols::is_agent() || !std::io::stderr().is_terminal() { Format::Json } else { Format::Text };
    let cli = match Cli::try_parse_from(&invocation.args) {
        Ok(c) => c,
        Err(e) if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand) => {
            output::out(&e.render().to_string());
            return 0;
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
    let name = invocation.args.iter().skip(1).find(|a| !a.starts_with('-')).map_or("calinator".into(), |a| format!("calinator {a}"));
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
        None => match app(&global, invocation.open) {
            Ok(()) => return 0,
            Err(f) => Err(f),
        },
        Some(Command::Schema) => Ok(introspect::schema(provider.as_deref())),
        Some(Command::Describe) => Ok(introspect::describe()),
        Some(Command::Mcp) => match introspect::serve(global.db.as_deref()) {
            Ok(()) => return 0,
            Err(e) => Err(Fail::from(Text(e))),
        },
        Some(Command::Update) => update::command(global.dry_run),
        Some(c) => cli::execute(&global, c),
    };
    let result = result.and_then(|mut done| {
        if !global.fields.is_empty() {
            output::select(&mut done.data, &global.fields)?;
        }
        Ok(done)
    });
    match result {
        Ok(done) if bar => {
            output::out(&format!("{}\n", done.data));
            done.exit
        }
        Ok(done) => {
            let exit = done.exit;
            output::out(&output::render(format, &name, done, std::io::stdout().is_terminal(), global.print0));
            exit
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
