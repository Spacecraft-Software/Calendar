// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Accessible mode: no full-screen drawing. Each answer is added below the last
//! one, so a screen reader reads it once, top to bottom.

use std::io::Write;
use std::path::PathBuf;

use clap::Parser;

use crate::cli::{self, Cli, Command, Global};
use crate::output::{self, Format, plain};

const HELP: &str = "Commands:
  today                  today's events
  agenda                 the next 7 days
  add TEXT               add an event, e.g. add lunch tomorrow 1pm
  search TEXT            find events
  delete ID              delete an event (add --scope all for a repeating one)
  sync                   sync every account
  quit                   leave
Other calinator commands work too, e.g. calendar list. Not here: update,
daemon, schema, describe and mcp. Put quotes around a value with spaces.";

/// Splits a typed line at spaces. A quote opens at the start of a word or
/// after `=`, so an apostrophe inside a word is just a letter.
fn split(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for c in line.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.get_or_insert_default().push(c),
            None if matches!(c, '"' | '\'') && word.as_ref().is_none_or(|w| w.ends_with('=')) => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            None if c.is_whitespace() => words.extend(word.take()),
            None => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    quote.is_none().then_some(words)
}

/// The words of a typed line as a command line. `None` for an open quote.
fn words(line: &str) -> Option<Vec<String>> {
    let mut w = split(line)?;
    let head: &[&str] = match w.first().map(String::as_str) {
        Some("today") => &["agenda", "--days", "1"],
        Some("add") => &["event", "create"],
        Some("delete") => &["event", "delete"],
        Some("list") => &["event", "list"],
        _ => return Some(w),
    };
    w.splice(0..1, head.iter().map(|s| s.to_string()));
    Some(w)
}

/// Runs one line. The session's own options apply to every line.
fn one(db: &std::path::Path, line: &str, session: &Global) {
    let Some(typed) = words(line) else {
        println!("[ERROR] A quote is not closed in “{}”.\n", plain(line));
        return;
    };
    let argv = ["calinator".to_string(), "--db".into(), db.display().to_string()].into_iter().chain(typed);
    match Cli::try_parse_from(argv) {
        Ok(Cli {
            command: Some(Command::Update | Command::Daemon { .. } | Command::Schema | Command::Describe | Command::Mcp), ..
        }) => {
            println!("[ERROR] Leave accessible mode to run that command.\n");
        }
        Ok(Cli { mut global, command: Some(command) }) => {
            global.dry_run |= session.dry_run;
            global.yes |= session.yes;
            global.quiet |= session.quiet;
            global.verbose |= session.verbose;
            match cli::execute(&global, &command) {
                Ok(done) => println!("{}\n", done.text),
                Err(f) => output::report(&f, Format::Text, "calinator"),
            }
        }
        _ => println!("[ERROR] I did not understand “{}”. Type help.\n", plain(line)),
    }
}

/// Reads commands until `quit` or the end of input.
pub fn run(db: PathBuf, message: Option<String>, session: &Global) -> std::io::Result<()> {
    println!("Calinator, accessible mode. Type help for commands, quit to leave.\n");
    if let Some(m) = message {
        println!("{}\n", plain(&m));
    }
    one(&db, "today", session);
    loop {
        print!("calinator> ");
        std::io::stdout().flush()?;
        // Stdin is not held locked: a command may ask a question of its own.
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line)? == 0 {
            return Ok(());
        }
        match line.trim() {
            "" => {}
            "quit" | "exit" | "q" => return Ok(()),
            "help" | "?" => println!("{HELP}\n"),
            typed => one(&db, typed, session),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_keep_words_together() {
        let words = |s| split(s).unwrap();
        assert_eq!(words(r#"event edit ID --title "Team lunch""#), ["event", "edit", "ID", "--title", "Team lunch"]);
        assert_eq!(words("add lunch with Sarah's mom"), ["add", "lunch", "with", "Sarah's", "mom"]);
        assert_eq!(words("--calendar='My work'"), ["--calendar=My work"]);
        assert_eq!(split("add \"open"), None);
    }
}
