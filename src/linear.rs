// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Accessible mode: no full-screen drawing. Each answer is added below the last
//! one, so a screen reader reads it once, top to bottom.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use clap::Parser;

use crate::cli::{self, Cli};
use crate::output::{self, Format, plain};

const HELP: &str = "Commands:
  today                  today's events
  agenda                 the next 7 days
  add TEXT               add an event, e.g. add lunch tomorrow 1pm
  search TEXT            find events
  delete ID              delete an event (add --scope all for a repeating one)
  sync                   sync every account
  quit                   leave
Any calinator command works too, e.g. calendar list.";

/// The words of a typed line as a command line.
fn words(line: &str) -> Vec<String> {
    let mut w: Vec<String> = line.split_whitespace().map(String::from).collect();
    let head: &[&str] = match w.first().map(String::as_str) {
        Some("today") => &["agenda", "--days", "1"],
        Some("add") => &["event", "create"],
        Some("delete") => &["event", "delete"],
        Some("list") => &["event", "list"],
        _ => return w,
    };
    w.splice(0..1, head.iter().map(|s| s.to_string()));
    w
}

fn one(db: &std::path::Path, line: &str) {
    let argv = ["calinator".to_string(), "--db".into(), db.display().to_string()].into_iter().chain(words(line));
    match Cli::try_parse_from(argv) {
        Ok(Cli { global, command: Some(command) }) => match cli::execute(&global, &command) {
            Ok(done) => println!("{}\n", done.text),
            Err(f) => output::report(&f, Format::Text, "calinator"),
        },
        _ => println!("[ERROR] I did not understand “{}”. Type help.\n", plain(line)),
    }
}

/// Reads commands until `quit` or the end of input.
pub fn run(db: PathBuf, message: Option<String>) -> std::io::Result<()> {
    println!("Calinator, accessible mode. Type help for commands, quit to leave.\n");
    if let Some(m) = message {
        println!("{}\n", plain(&m));
    }
    one(&db, "today");
    let mut input = std::io::stdin().lock().lines();
    loop {
        print!("calinator> ");
        std::io::stdout().flush()?;
        let Some(line) = input.next().transpose()? else { return Ok(()) };
        match line.trim() {
            "" => {}
            "quit" | "exit" | "q" => return Ok(()),
            "help" | "?" => println!("{HELP}\n"),
            typed => one(&db, typed),
        }
    }
}
