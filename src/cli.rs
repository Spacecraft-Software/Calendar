// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command line: parsing, and every command that works without the app.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, NaiveDate, Utc};
use chrono_tz::Tz;
use clap::{Args, CommandFactory, Parser, Subcommand};
use serde_json::{Value, json};

use crate::edit::{self, Changes, Scope, Target};
use crate::model::{Event, Occurrence, new_id};
pub use crate::output::plain;
use crate::output::{Code, Done, Fail, Text, utc};
use crate::protocols;
use crate::settings::Settings;
use crate::store::Store;
use crate::{quickadd, recur, tz};

type Result<T = Done, E = Fail> = std::result::Result<T, E>;

const EXAMPLES: &str = "Examples:
  calendar                                     open the app
  calendar agenda --days 3
  calendar agenda --json                       the same, for programs
  calendar event create lunch with Sarah tomorrow 1pm
  calendar event delete ID --scope this --start 2026-11-02T05:30:00Z --yes

Days: today, tomorrow, fri, nov 20, 2026-11-20.
Exit codes: 0 done, 1 failed, 2 usage, 3 not found, 4 not allowed, 5 conflict.

https://github.com/Spacecraft-Software/Calendar
Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

#[derive(Debug, Parser)]
#[command(name = "calendar", about = "A terminal calendar.", after_help = EXAMPLES, disable_version_flag = true)]
pub struct Cli {
    #[command(flatten)]
    pub global: Global,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Clone, Args)]
pub struct Global {
    /// Use another calendar file
    #[arg(long, global = true, value_name = "FILE")]
    pub db: Option<PathBuf>,
    /// Same as --format json
    #[arg(long, global = true)]
    pub json: bool,
    /// json, jsonl, yaml, csv or explore; `schema` also takes anthropic, openai, gemini, mcp
    #[arg(long, global = true, value_name = "FORMAT")]
    pub format: Option<String>,
    /// Keep only these fields
    #[arg(long, global = true, value_delimiter = ',')]
    pub fields: Vec<String>,
    /// Say what would happen; change nothing
    #[arg(long, global = true)]
    pub dry_run: bool,
    /// Don't ask before deleting
    #[arg(long, short = 'y', visible_alias = "force", global = true)]
    pub yes: bool,
    /// Say more on stderr
    #[arg(long, short, global = true, conflicts_with = "quiet")]
    pub verbose: bool,
    /// Only errors on stderr
    #[arg(long, short, global = true)]
    pub quiet: bool,
    /// Theme for this run of the app, e.g. steelbore-dawn
    #[arg(long, global = true, value_name = "SLUG")]
    pub theme: Option<String>,
    /// No color (commands print none; the app uses its mono theme)
    #[arg(long, global = true)]
    pub no_color: bool,
    /// never, always or auto
    #[arg(long, global = true, value_name = "WHEN", value_parser = ["never", "always", "auto"])]
    pub color: Option<String>,
    /// End each record with NUL
    #[arg(long, short = '0', global = true)]
    pub print0: bool,
    /// Times are never relative here; accepted for scripts
    #[arg(long, global = true)]
    pub absolute_time: bool,
    /// Plain line-by-line mode, for screen readers
    #[arg(long, global = true, overrides_with = "no_accessible")]
    pub accessible: bool,
    /// Turn accessible mode off
    #[arg(long, global = true)]
    pub no_accessible: bool,
    /// Terminal protocols to force, e.g. -all,+progress
    #[arg(long, global = true, value_name = "LIST", allow_hyphen_values = true)]
    pub term_protocols: Option<String>,
    /// Show the version
    #[arg(long, short = 'V', global = true)]
    pub version: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Events from today on
    Agenda {
        /// How many days
        #[arg(long, default_value_t = 7)]
        days: i64,
    },
    /// List, create, edit or delete events
    #[command(subcommand, visible_alias = "events")]
    Event(EventCommand),
    /// Find events by title, place or notes
    Search {
        #[arg(required = true)]
        text: Vec<String>,
    },
    /// List calendars
    #[command(visible_alias = "calendars")]
    Calendar {
        #[command(subcommand)]
        verb: Option<ListOnly>,
    },
    /// Add a .ics file's events, or subscribe to a webcal:// link
    Import {
        what: String,
        #[arg(long)]
        calendar: Option<String>,
    },
    /// Sync every account now
    Sync,
    /// Edits a server's version replaced
    #[command(visible_alias = "conflicts")]
    Conflict {
        #[command(subcommand)]
        verb: Option<ListOnly>,
    },
    /// List, add or remove accounts
    #[command(visible_alias = "accounts")]
    Account {
        #[command(subcommand)]
        verb: Option<AccountCommand>,
    },
    /// Next event for a status bar (Waybar JSON)
    Bar,
    /// Check that everything works
    Doctor,
    /// Install the newest version
    Update,
    /// Reminders with the app closed
    Daemon {
        #[arg(long, conflicts_with = "uninstall")]
        install: bool,
        #[arg(long)]
        uninstall: bool,
    },
    /// JSON Schema of every command
    Schema,
    /// What this program can do, as JSON
    Describe,
    /// Serve these commands over MCP (stdio)
    Mcp,
}

#[derive(Debug, Subcommand)]
pub enum ListOnly {
    /// List them
    List,
}

#[derive(Debug, Subcommand)]
pub enum EventCommand {
    /// Events between two days
    List {
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        to: Option<String>,
    },
    /// Add an event from plain words
    #[command(visible_alias = "add")]
    Create {
        #[arg(required = true)]
        text: Vec<String>,
        #[arg(long)]
        calendar: Option<String>,
    },
    /// Change an event, one instance or a series
    Edit {
        #[command(flatten)]
        pick: Pick,
        #[command(flatten)]
        change: Change,
    },
    /// Delete an event
    Delete {
        #[command(flatten)]
        pick: Pick,
    },
}

#[derive(Debug, Args)]
pub struct Pick {
    pub id: String,
    /// The instance_start of one instance of a series
    #[arg(long)]
    pub start: Option<String>,
    /// this, following or all; required for a repeating event
    #[arg(long, value_parser = ["this", "following", "all"])]
    pub scope: Option<String>,
}

#[derive(Debug, Args)]
pub struct Change {
    #[arg(long)]
    pub title: Option<String>,
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long)]
    pub location: Option<String>,
    /// Words like "fri 3pm-4pm"
    #[arg(long)]
    pub when: Option<String>,
    #[arg(long)]
    pub calendar: Option<String>,
    /// Email the guests
    #[arg(long)]
    pub notify: bool,
}

#[derive(Debug, Subcommand)]
pub enum AccountCommand {
    /// Accounts and their sync state
    List,
    /// Add an account
    #[command(subcommand)]
    Add(AddCommand),
    /// Forget an account (nothing is deleted on the server)
    Remove { id: String },
}

#[derive(Debug, Subcommand)]
pub enum AddCommand {
    /// A CalDAV server; the password is read from stdin
    Caldav { url: String, user: String },
    /// iCloud; the app password is read from stdin
    Icloud { apple_id: String },
    /// A folder vdirsyncer syncs
    Vdir {
        folder: String,
        #[arg(long, value_name = "EMAIL")]
        email: Vec<String>,
    },
}

impl<T, E: std::fmt::Display> OrFail<T> for std::result::Result<T, E> {
    fn or_fail(self) -> Result<T> {
        self.map_err(|e| Fail::from(Text(e)))
    }
}

trait OrFail<T> {
    fn or_fail(self) -> Result<T>;
}

struct Ctx {
    store: Store,
    settings: Settings,
    zone: Tz,
}

impl Ctx {
    /// `preview` works on a copy in memory, so a dry run writes nothing.
    fn open(db: &Path, preview: bool) -> Result<Self> {
        let open = if preview { Store::open_preview } else { Store::open };
        let store = open(db).map_err(|e| Fail::from(Text(format!("cannot open {}: {e}", db.display()))))?;
        store.ensure_calendar().or_fail()?;
        let settings = Settings::load(&store);
        let zone = settings.zone();
        Ok(Ctx { store, settings, zone })
    }

    fn shown_events(&self) -> Result<Vec<Event>> {
        let cals = self.store.calendars().or_fail()?;
        let on: Vec<&str> = cals.iter().filter(|c| c.enabled).map(|c| c.id.as_str()).collect();
        let events = self.settings.without_hidden(self.store.events().or_fail()?, &cals);
        Ok(events.into_iter().filter(|e| on.contains(&e.calendar.as_str())).collect())
    }

    /// Events that count for "next" (`--bar`): shown calendars less `next_skip_calendars`.
    fn next_events(&self) -> Result<Vec<Event>> {
        let cals = self.store.calendars().or_fail()?;
        let on = self.settings.next_calendars(&cals);
        let events = self.settings.without_hidden(self.store.events().or_fail()?, &cals);
        Ok(events.into_iter().filter(|e| on.contains(&e.calendar.as_str())).collect())
    }

    fn today(&self) -> NaiveDate {
        tz::local(Utc::now(), self.zone).date()
    }
}

fn day(ctx: &Ctx, s: &str) -> Result<NaiveDate> {
    quickadd::parse_date(s, ctx.today(), ctx.settings.day_first)
        .ok_or_else(|| Fail::usage(format!("can't read the day “{s}”"), "calendar event list --from 2026-11-20 --json"))
}

/// Times of a timed span: UTC for the record, plus the user's local reading.
fn times(ctx: &Ctx, m: &mut Value, key: &str, t: DateTime<Utc>) {
    m[key] = json!(utc(t));
    m[format!("{key}_local")] = json!(t.with_timezone(&ctx.zone).to_rfc3339());
}

/// An occurrence as data.
fn occ_json(ctx: &Ctx, o: &Occurrence, events: &[Event]) -> Value {
    let e = events.iter().find(|e| e.id == o.event_id);
    let cal = ctx.store.calendars().ok().and_then(|cs| cs.into_iter().find(|c| c.id == o.calendar));
    let rule = e.and_then(|e| events.iter().find(|x| x.uid == e.uid && x.is_series())).and_then(|m| m.rrule.clone());
    let mut v = json!({
        "id": o.event_id,
        "uid": o.uid,
        "calendar": cal.as_ref().map(|c| c.name.clone()),
        "calendar_id": o.calendar,
        "title": e.map(|e| e.title.clone()),
        "all_day": o.all_day,
        "timezone": e.filter(|_| !o.all_day).map(|e| recur::event_zone(e, ctx.zone).name().to_string()),
        "instance_start": o.original.map(|_| utc(o.start)),
        "recurring": o.recurring,
        "repeat": rule.as_deref().map(recur::describe),
        "rrule": rule,
        "location": e.map(|e| e.location.clone()).filter(|s| !s.is_empty()),
        "description": e.map(|e| e.description.clone()).filter(|s| !s.is_empty()),
        "video": e.and_then(|e| e.video_link()),
        "attendees": e.map(|e| e.attendees.iter().map(|a| json!({"email": a.email, "name": a.name, "status": a.status.label(), "me": a.me})).collect::<Vec<_>>()),
        "my_status": e.and_then(|e| e.my_status()).map(|s| s.label()),
        "reminders_minutes": e.map(|e| e.reminders.clone()),
    });
    match o.days {
        Some((a, b)) => {
            v["start"] = json!(a.to_string());
            v["end"] = json!((b - Duration::days(1)).to_string());
        }
        None => {
            times(ctx, &mut v, "start", o.start);
            times(ctx, &mut v, "end", o.end);
        }
    }
    v
}

fn line(ctx: &Ctx, o: &Occurrence, events: &[Event]) -> String {
    let title = events.iter().find(|e| e.id == o.event_id).map(|e| plain(&e.title)).unwrap_or_default();
    let h24 = ctx.settings.clock_24h;
    let when = match o.days {
        Some(_) => "all day".to_string(),
        None => format!(
            "{} – {}",
            crate::fmt::time_label(tz::local(o.start, ctx.zone).time(), h24),
            crate::fmt::time_label(tz::local(o.end, ctx.zone).time(), h24)
        ),
    };
    format!("  {when:<18} {title}  [{}]", o.event_id)
}

fn listed(ctx: &Ctx, occs: &[Occurrence], events: &[Event]) -> Done {
    // By day, all-day first within a day (expand sorts all-day first overall).
    let day = |o: &Occurrence| o.days.map(|(a, _)| a).unwrap_or_else(|| tz::local(o.start, ctx.zone).date());
    let mut sorted: Vec<Occurrence> = occs.to_vec();
    sorted.sort_by_key(|o| (day(o), !o.all_day, o.start));
    let mut text = Vec::new();
    let mut last = None;
    for o in &sorted {
        let d = day(o);
        if last != Some(d) {
            text.push(d.format(if ctx.settings.day_first { "%A, %-d %B" } else { "%A, %B %-d" }).to_string());
            last = Some(d);
        }
        text.push(line(ctx, o, events));
    }
    if text.is_empty() {
        text.push("No events.".into());
    }
    Done::new(Value::Array(sorted.iter().map(|o| occ_json(ctx, o, events)).collect()), text.join("\n"))
}

fn range(ctx: &Ctx, from: NaiveDate, to_excl: NaiveDate) -> Result<(Vec<Occurrence>, Vec<Event>)> {
    let events = ctx.shown_events()?;
    let a = tz::day_bounds(from, ctx.zone).0;
    let b = tz::day_bounds(to_excl, ctx.zone).0;
    Ok((recur::expand(&events, a, b, ctx.zone), events))
}

fn agenda(ctx: &Ctx, days: i64) -> Result {
    let today = ctx.today();
    let (mut occs, events) = range(ctx, today, today + Duration::days(days.clamp(1, 3660)))?;
    // Today: leave out what already ended.
    let now = Utc::now();
    occs.retain(|o| o.all_day || o.end > now);
    Ok(listed(ctx, &occs, &events))
}

fn event_list(ctx: &Ctx, from: Option<&str>, to: Option<&str>) -> Result {
    let from = from.map(|s| day(ctx, s)).transpose()?.unwrap_or(ctx.today());
    let to = to.map(|s| day(ctx, s)).transpose()?.unwrap_or(from + Duration::days(6));
    if to < from {
        return Err(Fail::usage("--to is before --from", "calendar event list --from today --to fri --json"));
    }
    let (occs, events) = range(ctx, from, to + Duration::days(1))?;
    Ok(listed(ctx, &occs, &events))
}

/// A writable calendar by name or id, or the default one.
fn writable_calendar(ctx: &Ctx, name: Option<&str>) -> Result<crate::model::Calendar> {
    let cals = ctx.store.calendars().or_fail()?;
    let cal = match name {
        Some(name) => cals
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(name) || c.id == name)
            .ok_or_else(|| Fail::new(Code::NotFound, format!("no calendar “{name}”"), "calendar calendar list --json"))?,
        None => cals
            .iter()
            .find(|c| c.default && !c.read_only)
            .or_else(|| cals.iter().find(|c| !c.read_only))
            .ok_or_else(|| Fail::new(Code::NotFound, "no calendar to add to", "calendar calendar list --json"))?,
    };
    if cal.read_only {
        return Err(Fail::new(Code::Denied, format!("“{}” is read-only", cal.name), "calendar calendar list --json"));
    }
    Ok(cal.clone())
}

fn event_create(ctx: &mut Ctx, text: &[String], calendar: Option<&str>, dry_run: bool) -> Result {
    let text = text.join(" ");
    let cal = writable_calendar(ctx, calendar)?;
    let now = tz::local(Utc::now(), ctx.zone);
    let p = quickadd::parse(&text, now, ctx.settings.day_first);
    if p.title.trim().is_empty() {
        return Err(Fail::usage("the event needs a title", "calendar event create lunch tomorrow 1pm"));
    }
    let d = p.date.unwrap_or(now.date());
    let mut e = Event {
        id: new_id(),
        uid: new_id(),
        calendar: cal.id.clone(),
        title: p.title.clone(),
        tz: ctx.zone.name().into(),
        rrule: p.rrule.clone(),
        reminders: if ctx.settings.default_reminder >= 0 { vec![ctx.settings.default_reminder] } else { vec![] },
        updated: Utc::now(),
        ..Default::default()
    };
    match (p.start, p.all_day) {
        (Some(st), false) => {
            e.start = d.and_time(st);
            e.end = match (p.end, p.minutes) {
                (Some(en), _) => {
                    let mut x = d.and_time(en);
                    if x <= e.start {
                        x += Duration::days(1);
                    }
                    x
                }
                (None, Some(m)) => e.start + Duration::minutes(m),
                (None, None) => e.start + Duration::minutes(ctx.settings.default_duration),
            };
        }
        _ => {
            e.all_day = true;
            e.start = d.and_hms_opt(0, 0, 0).expect("midnight");
            e.end = e.start + Duration::days(1);
        }
    }
    if !dry_run {
        ctx.store.apply(&Changes::new(vec![e.clone()], vec![])).or_fail()?;
    }
    let events = vec![e.clone()];
    let at = tz::resolve(e.start, ctx.zone);
    let occ = recur::expand(&events, at - Duration::days(2), at + Duration::days(2), ctx.zone);
    let verb = if dry_run { "Would add" } else { "Added" };
    let mut done = match occ.first() {
        Some(o) => Done::new(occ_json(ctx, o, &events), format!("{verb}:\n{}", line(ctx, o, &events))),
        None => Done::new(json!({"id": e.id, "title": e.title}), format!("{verb} “{}” [{}]", plain(&e.title), e.id)),
    };
    if dry_run {
        done.data["dry_run"] = json!(true);
    }
    Ok(done)
}

/// The event an `event edit|delete` command means: the row, its series, the
/// instance (`--start`) and the scope. A repeating event has no default scope.
fn picked(ctx: &Ctx, pick: &Pick) -> Result<(Event, Vec<Event>, Target, Scope)> {
    let id = &pick.id;
    let e = ctx
        .store
        .event(id)
        .or_fail()?
        .ok_or_else(|| Fail::new(Code::NotFound, format!("no event with id {id}"), "calendar event list --json"))?;
    let group = ctx.store.group(&e.uid).or_fail()?;
    let repeating = group.iter().any(|x| x.is_series());
    let scope = match pick.scope.as_deref() {
        Some("this") => Scope::This,
        Some("following") => Scope::Following,
        Some(_) => Scope::All,
        None if repeating => {
            return Err(Fail::usage(
                "a repeating event needs --scope this, following or all",
                format!("calendar event list --json  # then add --scope this --start <instance_start> for {id}"),
            ));
        }
        None => Scope::All,
    };
    let original = match pick.start.as_deref() {
        Some(s) => {
            let at = DateTime::parse_from_rfc3339(s)
                .map_err(|_| Fail::usage("--start is the instance_start of an instance", "calendar event list --json"))?
                .with_timezone(&Utc);
            Some(tz::local(at, recur::event_zone(&e, ctx.zone)))
        }
        None if repeating && scope != Scope::All => {
            return Err(Fail::usage("this scope needs --start (the instance_start)", "calendar event list --json"));
        }
        None => e.recurrence_id.or(repeating.then_some(e.start)),
    };
    Ok((e, group, Target { event_id: id.clone(), original }, scope))
}

/// Asks before destroying something. A program must say `--yes`.
fn confirm(global: &Global, what: &str) -> Result<()> {
    if global.yes {
        return Ok(());
    }
    let refused = || Fail::usage(format!("{what} needs confirmation"), "run the same command with --yes (preview it with --dry-run)");
    if protocols::is_agent() || !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
        return Err(refused());
    }
    eprint!("{what}? [y/N] ");
    let mut answer = String::new();
    let _ = std::io::stderr().flush();
    std::io::stdin().read_line(&mut answer).or_fail()?;
    if matches!(answer.trim(), "y" | "Y" | "yes") { Ok(()) } else { Err(refused()) }
}

fn event_delete(ctx: &mut Ctx, pick: &Pick, global: &Global) -> Result {
    let (e, group, target, scope) = picked(ctx, pick)?;
    let scope_name = scope.label().to_lowercase();
    let data = json!({"id": e.id, "title": e.title, "scope": scope_name, "dry_run": global.dry_run});
    if global.dry_run {
        return Ok(Done::new(data, format!("Would delete “{}” ({scope_name})", plain(&e.title))));
    }
    confirm(global, &format!("Delete “{}” ({scope_name})", plain(&e.title)))?;
    let ch = edit::delete(&group, &target, scope, ctx.zone, Utc::now());
    ctx.store.apply(&ch).or_fail()?;
    Ok(Done::new(data, format!("Deleted “{}” ({scope_name})", plain(&e.title))))
}

/// `event edit`: change fields of an event, one instance or the series.
fn event_edit(ctx: &mut Ctx, pick: &Pick, change: &Change, dry_run: bool) -> Result {
    let (e, group, target, scope) = picked(ctx, pick)?;
    let cals = ctx.store.calendars().or_fail()?;
    if cals.iter().any(|c| c.id == e.calendar && c.read_only) {
        return Err(Fail::new(Code::Denied, format!("“{}” is in a read-only calendar", e.title), "calendar calendar list --json"));
    }
    // The picked instance as it is now: its own start and end, in the event's zone.
    let mut edited = e.clone();
    if let Some(original) = target.original.filter(|_| e.recurrence_id.is_none()) {
        edited.end = original + (e.end - e.start);
        edited.start = original;
    }
    if [&change.title, &change.description, &change.location, &change.when, &change.calendar].iter().all(|v| v.is_none()) {
        return Err(Fail::usage(
            "nothing to change: give --title, --description, --location, --when or --calendar",
            "calendar event edit --help",
        ));
    }
    if let Some(t) = &change.title {
        edited.title = t.clone();
    }
    if let Some(d) = &change.description {
        edited.description = d.clone();
    }
    if let Some(l) = &change.location {
        edited.location = l.clone();
    }
    if let Some(name) = &change.calendar {
        edited.calendar = writable_calendar(ctx, Some(name))?.id;
    }
    if let Some(when) = &change.when {
        retime(ctx, &mut edited, when)?;
    }
    let mut ch = edit::edit(&group, &target, &edited, scope, ctx.zone, Utc::now());
    edit::move_group(&mut ch, &group, &edited.calendar);
    ch.notify = change.notify;
    if !dry_run {
        ctx.store.apply(&ch).or_fail()?;
    }
    let repeating = group.iter().any(|x| x.is_series());
    let what = if repeating { format!(" ({})", scope.label().to_lowercase()) } else { String::new() };
    let mut text = format!("{} “{}”{what}", if dry_run { "Would save" } else { "Saved" }, plain(&edited.title));
    if group.iter().any(|x| x.has_guests()) && !ch.notify {
        text.push_str("\nGuests were not emailed. Add --notify to email them.");
    }
    Ok(Done::new(
        json!({"id": e.id, "title": edited.title, "scope": scope.label().to_lowercase(), "notify": ch.notify, "dry_run": dry_run}),
        text,
    ))
}

/// New day and time from words like "fri 3pm", "3pm-4pm", "dec 9 all day",
/// "tomorrow" or "for 45m". What is not said stays: the day, the length.
fn retime(ctx: &Ctx, e: &mut Event, when: &str) -> Result<()> {
    let now = tz::local(Utc::now(), ctx.zone);
    let p = quickadd::parse(when, now, ctx.settings.day_first);
    if p.date.is_none() && p.start.is_none() && p.minutes.is_none() && !p.all_day {
        return Err(Fail::usage(format!("can't read the time “{when}”"), "calendar event edit ID --when 'fri 3pm-4pm'"));
    }
    let day = p.date.unwrap_or(e.start.date());
    if p.all_day {
        let days = if e.all_day { (e.end - e.start).num_days().max(1) } else { 1 };
        e.all_day = true;
        e.start = day.and_hms_opt(0, 0, 0).expect("midnight");
        e.end = e.start + Duration::days(days);
        return Ok(());
    }
    let length = if e.all_day { Duration::minutes(ctx.settings.default_duration) } else { e.end - e.start };
    let start = match p.start {
        Some(t) => day.and_time(t),
        None if e.all_day => {
            return Err(Fail::usage("the event is all-day now: give a time too", "calendar event edit ID --when 'fri 3pm'"));
        }
        None => day.and_time(e.start.time()),
    };
    e.all_day = false;
    e.start = start;
    e.end = match (p.end, p.minutes) {
        (Some(t), _) => {
            let mut end = day.and_time(t);
            if end <= start {
                end += Duration::days(1);
            }
            end
        }
        (None, Some(m)) => start + Duration::minutes(m),
        (None, None) => start + length,
    };
    Ok(())
}

fn search(ctx: &Ctx, text: &[String]) -> Result {
    let q = text.join(" ").to_lowercase();
    if q.trim().is_empty() {
        return Err(Fail::usage("search for what?", "calendar search dentist --json"));
    }
    let events = ctx.shown_events()?;
    let now = Utc::now();
    let mut hits = Vec::new();
    for e in events
        .iter()
        .filter(|e| e.recurrence_id.is_none() && [&e.title, &e.location, &e.description].iter().any(|t| t.to_lowercase().contains(&q)))
    {
        let group: Vec<Event> = events.iter().filter(|x| x.uid == e.uid).cloned().collect();
        let next = recur::expand(&group, now - Duration::days(1), now + Duration::days(730), ctx.zone).into_iter().find(|o| o.end >= now);
        hits.extend(next.or_else(|| recur::expand(&group, now - Duration::days(3650), now, ctx.zone).pop()));
    }
    hits.sort_by_key(|o| o.start);
    Ok(listed(ctx, &hits, &events))
}

fn calendar_list(ctx: &Ctx) -> Result {
    let cals = ctx.store.calendars().or_fail()?;
    let mut text = Vec::new();
    for c in &cals {
        let notes: Vec<&str> = [(c.default, "default"), (!c.enabled, "hidden"), (c.read_only, "read-only")]
            .iter()
            .filter_map(|&(on, n)| on.then_some(n))
            .collect();
        let notes = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join(", ")) };
        text.push(format!("{} {}{notes}", if c.enabled { "●" } else { "○" }, plain(&c.name)));
    }
    let data = cals
        .iter()
        .map(|c| json!({"id": c.id, "name": c.name, "color": c.color, "shown": c.enabled, "default": c.default, "read_only": c.read_only, "account": c.account}))
        .collect();
    Ok(Done::new(Value::Array(data), text.join("\n")))
}

/// Waybar reads the bar's text and tooltip as Pango markup: event titles
/// must show as typed, not be read as markup.
fn markup(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Waybar / Omarchy bar JSON: next event with a countdown.
pub fn bar(db: &Path, preview: bool) -> Result {
    let ctx = Ctx::open(db, preview)?;
    if !ctx.settings.show_in_bar {
        return Ok(Done::new(json!({"text": "", "tooltip": "", "class": "off"}), ""));
    }
    let now = Utc::now();
    let events = ctx.next_events()?;
    let occs = recur::expand(&events, now - Duration::hours(12), now + Duration::days(2), ctx.zone);
    let timed: Vec<&Occurrence> = occs.iter().filter(|o| !o.all_day && o.end > now).collect();
    let title = |o: &Occurrence| events.iter().find(|e| e.id == o.event_id).map(|e| e.title.clone()).unwrap_or_default();
    let h24 = ctx.settings.clock_24h;
    let (text, class) = match timed.iter().min_by_key(|o| o.start) {
        Some(o) if o.start <= now => (format!("󰃭 {} · ends {}", title(o), crate::fmt::countdown((o.end - now).num_minutes())), "now"),
        Some(o) => {
            let mins = (o.start - now).num_minutes();
            let class = if mins <= 15 { "soon" } else { "later" };
            let when = if mins < 1440 { crate::fmt::countdown(mins) } else { format!("{}", tz::local(o.start, ctx.zone).format("%a")) };
            (format!("󰃭 {} {when}", title(o)), class)
        }
        None => (String::new(), "none"),
    };
    let today = ctx.today();
    let mut tip: Vec<String> = occs
        .iter()
        .filter(|o| o.on_day(today, ctx.zone) && (o.all_day || o.end > now))
        .map(|o| match o.days {
            Some(_) => format!("all day  {}", title(o)),
            None => format!("{}  {}", crate::fmt::time_label(tz::local(o.start, ctx.zone).time(), h24), title(o)),
        })
        .collect();
    if tip.is_empty() {
        tip.push("Nothing else today".into());
    }
    Ok(Done::new(json!({"text": markup(&text), "tooltip": markup(&tip.join("\n")), "class": class, "alt": class}), ""))
}

/// Imports a `.ics` file (into `--calendar NAME` or the default calendar) or
/// subscribes to a link. Returns what happened. With `dry_run` it happens to a
/// copy of the calendar that is thrown away.
pub fn import(db: &Path, what: &str, calendar: Option<&str>, dry_run: bool) -> Result<String> {
    let mut ctx = Ctx::open(db, dry_run)?;
    if crate::webcal::is_link(what) {
        crate::webcal::subscribe(&mut ctx.store, what, ctx.zone).or_fail()
    } else {
        let p = what.strip_prefix("file://").unwrap_or(what);
        if !Path::new(p).is_file() {
            return Err(Fail::new(Code::NotFound, format!("no file {p}"), "calendar import /path/to/file.ics --dry-run"));
        }
        crate::webcal::import_file(&mut ctx.store, Path::new(p), calendar, ctx.zone).or_fail()
    }
}

/// How long `calendar sync` waits for another Calendar's sync to end.
const SYNC_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// `calendar sync`: sync every account now and say what happened.
fn sync(db: &Path, dry_run: bool) -> Result {
    use crate::sync::runner::{Outcome, summary, sync_all};
    if dry_run {
        let names: Vec<String> = Ctx::open(db, true)?.store.accounts().or_fail()?.into_iter().map(|a| a.name).collect();
        return Ok(Done::new(json!({"dry_run": true, "accounts": names}), format!("Would sync {} account(s)", names.len())));
    }
    let _spinner = protocols::progress();
    let begun = std::time::Instant::now();
    let outcome = loop {
        match sync_all(db, None).or_fail()? {
            Outcome::Busy if begun.elapsed() < SYNC_WAIT => std::thread::sleep(std::time::Duration::from_millis(500)),
            o => break o,
        }
    };
    match outcome {
        Outcome::NoAccounts => Ok(Done::new(json!([]), "No online accounts. Add one in the app (@) or with: calendar account add")),
        Outcome::Busy => Err(Fail::new(Code::Conflict, "another Calendar is still syncing", "calendar sync --json")),
        Outcome::Done(results) => {
            let data = results
                .iter()
                .map(|r| json!({"account": r.name, "up": r.report.up, "down": r.report.down, "conflicts": r.report.conflicts, "errors": r.report.errors, "notes": r.report.notes}))
                .collect();
            let mut text = Vec::new();
            for r in &results {
                text.push(plain(&summary(r)));
                text.extend(r.report.notes.iter().map(|n| format!("  {}", plain(n))));
            }
            let mut done = Done::new(Value::Array(data), text.join("\n"));
            done.exit = i32::from(results.iter().any(|r| !r.report.errors.is_empty()));
            Ok(done)
        }
    }
}

/// An event as stored (a series once, with its rule), for `conflict list`.
fn event_json(ctx: &Ctx, e: &Event) -> Value {
    let zone = recur::event_zone(e, ctx.zone);
    let mut v = json!({
        "title": e.title,
        "all_day": e.all_day,
        "repeat": e.rrule.as_deref().map(recur::describe),
        "rrule": e.rrule,
        "location": Some(&e.location).filter(|s| !s.is_empty()),
        "description": Some(&e.description).filter(|s| !s.is_empty()),
        "attendees": e.attendees.iter().map(|a| json!({"email": a.email, "name": a.name, "status": a.status.label(), "me": a.me})).collect::<Vec<_>>(),
        "reminders_minutes": e.reminders,
    });
    let spans = [("start", Some(e.start)), ("end", Some(e.end)), ("instance_start", e.recurrence_id)];
    for (key, t) in spans {
        let Some(t) = t else { continue };
        if e.all_day {
            let t = if key == "end" { (t - Duration::days(1)).max(e.start) } else { t };
            v[key] = json!(t.date().to_string());
        } else {
            times(ctx, &mut v, key, tz::resolve(t, zone));
        }
    }
    v
}

/// Every kept conflict: `yours` was replaced, `current` is in the calendar now.
fn conflicts_json(ctx: &Ctx) -> Result<Vec<Value>> {
    let cals = ctx.store.calendars().or_fail()?;
    let versions = |events: &[Event]| events.iter().map(|e| event_json(ctx, e)).collect::<Vec<_>>();
    let list = ctx.store.conflicts().or_fail()?;
    list.iter()
        .map(|c| {
            let current = ctx.store.object(&c.calendar, &c.uid).or_fail()?;
            let cal = cals.iter().find(|x| x.id == c.calendar);
            Ok(json!({
                "id": c.id,
                "uid": c.uid,
                "calendar": cal.map(|x| &x.name),
                "calendar_id": c.calendar,
                "account_id": cal.map(|x| &x.account),
                "title": c.title,
                "at": utc(c.at),
                "note": c.note,
                "yours": versions(&c.mine),
                "current": versions(&current),
            }))
        })
        .collect()
}

fn conflict_list(ctx: &Ctx) -> Result {
    let list = conflicts_json(ctx)?;
    let text = |v: &Value| plain(v.as_str().unwrap_or_default());
    let mut out = Vec::new();
    for c in &list {
        let cal = if c["calendar"].is_null() { "calendar removed".into() } else { text(&c["calendar"]) };
        out.push(format!("{}  ({cal}, {})", text(&c["title"]), text(&c["at"])));
        out.push(format!("  {}", text(&c["note"])));
        for (label, none) in [("yours", "deleted"), ("current", "not in the calendar")] {
            let versions = c[label].as_array().map(Vec::as_slice).unwrap_or_default();
            if versions.is_empty() {
                out.push(format!("  {label:<8} {none}"));
            }
            for e in versions {
                let at = |k: &str| text(if e[format!("{k}_local")].is_null() { &e[k] } else { &e[format!("{k}_local")] });
                out.push(format!("  {label:<8} {} – {}  {}", at("start"), at("end"), text(&e["title"])));
            }
        }
    }
    out.push(if list.is_empty() {
        "No conflicts.".into()
    } else {
        "To keep your version or dismiss one: open calendar and press !".into()
    });
    Ok(Done::new(Value::Array(list), out.join("\n")))
}

fn account_list(ctx: &Ctx) -> Result {
    let list = ctx.store.accounts().or_fail()?;
    // Changes waiting to go up, and conflicts kept, per account.
    let cals = ctx.store.calendars().or_fail()?;
    let owner = |cal: &str| cals.iter().find(|c| c.id == cal).map(|c| c.account.clone()).unwrap_or_default();
    let pending = ctx.store.pending().or_fail()?;
    let conflicts = ctx.store.conflicts().or_fail()?;
    let mut data = Vec::new();
    let mut text = Vec::new();
    for a in &list {
        let waiting: i64 = pending.iter().filter(|(c, _)| owner(c) == a.id).map(|(_, n)| n).sum();
        let kept = conflicts.iter().filter(|c| owner(&c.calendar) == a.id).count();
        data.push(json!({"id": a.id, "kind": a.kind.label(), "name": a.name, "url": a.url, "user": a.username, "last_sync": a.last_sync.map(utc), "error": a.error, "pending": waiting, "conflicts": kept}));
        let state = a.error.as_ref().map(|e| format!("[WARN] {e}")).unwrap_or_else(|| "[OK]".into());
        let mut extra = String::new();
        if waiting > 0 {
            extra += &format!(" · {waiting} waiting to sync");
        }
        if kept > 0 {
            extra += &format!(" · {kept} conflict{}", if kept == 1 { "" } else { "s" });
        }
        text.push(format!("{} {} ({}) [{}]{extra}", plain(&state), plain(&a.name), a.kind.label(), a.id));
    }
    if text.is_empty() {
        text.push("No online accounts.".into());
    }
    Ok(Done::new(Value::Array(data), text.join("\n")))
}

/// `mailto:` stripped, checked and without repeats.
fn addresses(raw: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for r in raw {
        let s = r.trim();
        let mail = if s.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("mailto:")) { &s[7..] } else { s }.trim();
        if !mail.contains('@') || mail.starts_with('@') || mail.ends_with('@') {
            return Err(Fail::usage(
                format!("--email needs an email address, got “{r}”"),
                "calendar account add vdir FOLDER --email you@example.org",
            ));
        }
        if !out.iter().any(|m| m.eq_ignore_ascii_case(mail)) {
            out.push(mail.to_string());
        }
    }
    Ok(out)
}

fn calendars_word(n: usize) -> &'static str {
    if n == 1 { "calendar" } else { "calendars" }
}

fn account_add(db: &Path, ctx: &Ctx, add: &AddCommand, dry_run: bool) -> Result {
    use crate::accounts::{self as acc, Account, ICLOUD_URL, Kind};
    use crate::sync::Provider;
    let taken = |existing: &str| Fail::new(Code::Conflict, format!("{existing} is already added"), "calendar account list --json");
    let (kind, url, user) = match add {
        AddCommand::Vdir { folder, email } => {
            let mail = addresses(email)?;
            let path = crate::sync::vdir::expand(folder).to_string_lossy().into_owned();
            let n = crate::sync::vdir::Vdir::new(&path).folders().or_fail()?.len();
            if n == 0 {
                return Err(Fail::new(Code::NotFound, "no calendar folders there", "use the \"path\" from vdirsyncer's config"));
            }
            let name = format!("Folder {folder}");
            if dry_run {
                return Ok(Done::new(
                    json!({"dry_run": true, "name": name, "calendars": n}),
                    format!("Would add {name}: {n} {}", calendars_word(n)),
                ));
            }
            let a = Account {
                id: new_id(),
                kind: Kind::Vdir,
                name: name.clone(),
                url: path.clone(),
                username: path,
                addresses: mail,
                ..Default::default()
            };
            if let Some(existing) = ctx.store.add_account(&a).or_fail()? {
                if a.addresses.is_empty() {
                    let mut f = taken(&existing);
                    f.message.push_str(". To set your email addresses for invites, add --email EMAIL");
                    return Err(f);
                }
                let accounts = ctx.store.accounts().or_fail()?;
                let old = accounts.iter().find(|x| x.kind == Kind::Vdir && x.url == a.url).ok_or_else(|| taken(&existing))?;
                crate::sync::runner::set_addresses(db, &old.id, &a.addresses).or_fail()?;
                return Ok(Done::new(
                    json!({"id": old.id, "name": existing, "addresses": a.addresses}),
                    format!("{} was already added. Your addresses there are now: {}", plain(&existing), plain(&a.addresses.join(", "))),
                ));
            }
            return Ok(Done::new(
                json!({"id": a.id, "name": name, "calendars": n}),
                format!("Added {name}: {n} {}. Run calendar sync (or open the app).", calendars_word(n)),
            ));
        }
        AddCommand::Caldav { url, user } => (Kind::CalDav, url.clone(), user.clone()),
        AddCommand::Icloud { apple_id } => (Kind::ICloud, ICLOUD_URL.to_string(), apple_id.clone()),
    };
    let name = if kind == Kind::ICloud {
        format!("iCloud ({user})")
    } else {
        url.split("://").nth(1).unwrap_or(&url).split('/').next().unwrap_or("CalDAV").to_string()
    };
    if dry_run {
        return Ok(Done::new(json!({"dry_run": true, "name": name, "url": url, "user": user}), format!("Would add {name}")));
    }
    let mut password = String::new();
    std::io::stdin().read_line(&mut password).or_fail()?;
    let password = password.trim().replace(if kind == Kind::ICloud { ' ' } else { '\u{0}' }, "");
    let mut p = crate::sync::caldav::CalDav::new(&url, &user, &password).or_fail()?;
    let n = p.calendars().or_fail()?.len();
    let a = Account {
        id: new_id(),
        kind,
        name: name.clone(),
        url,
        username: user,
        addresses: p.my_addresses().unwrap_or_default(),
        ..Default::default()
    };
    acc::set_secret(&a.id, &password).or_fail()?;
    if let Some(existing) = ctx.store.add_account(&a).or_fail()? {
        acc::delete_secret(&a.id).or_fail()?;
        return Err(taken(&existing));
    }
    Ok(Done::new(
        json!({"id": a.id, "name": name, "calendars": n}),
        format!("Added {name}: {n} {}. Run calendar sync (or open the app).", calendars_word(n)),
    ))
}

fn account_remove(ctx: Ctx, id: &str, global: &Global) -> Result {
    use crate::accounts::{self as acc, Kind};
    let mut store = ctx.store;
    let a = store
        .accounts()
        .or_fail()?
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| Fail::new(Code::NotFound, "no such account", "calendar account list --json"))?;
    let data = json!({"id": a.id, "name": a.name, "dry_run": global.dry_run});
    if global.dry_run {
        return Ok(Done::new(data, format!("Would remove {}", plain(&a.name))));
    }
    confirm(global, &format!("Remove {} from this computer", plain(&a.name)))?;
    store.delete_account(id).or_fail()?;
    if a.kind != Kind::Vdir {
        acc::delete_secret(id).or_fail()?;
    }
    let place = if a.kind == Kind::Vdir { "the folder" } else { "the server" };
    Ok(Done::new(data, format!("Removed {} from this computer (nothing was deleted in {place}).", plain(&a.name))))
}

fn doctor(db: &Path, preview: bool) -> Done {
    let checks = crate::doctor::run(db, preview);
    let text: Vec<String> =
        checks.iter().map(|c| format!("{:<7}{:<17} {}", if c.ok { "[OK]" } else { "[WARN]" }, c.name, plain(&c.detail))).collect();
    let data = checks.iter().map(|c| json!({"ok": c.ok, "name": c.name, "detail": c.detail})).collect();
    let mut done = Done::new(Value::Array(data), text.join("\n"));
    done.exit = i32::from(checks.iter().any(|c| !c.ok));
    done
}

fn daemon(db: &Path, custom_db: bool, install: bool, uninstall: bool, dry_run: bool) -> Result {
    use crate::daemon as d;
    let action = if install {
        "install"
    } else if uninstall {
        "uninstall"
    } else {
        "run"
    };
    if dry_run {
        return Ok(Done::new(json!({"dry_run": true, "action": action}), format!("Would {action} the reminder service")));
    }
    let message = if install {
        d::install(custom_db.then_some(db))
    } else if uninstall {
        d::uninstall()
    } else {
        d::run(db)
    }
    .or_fail()?;
    Ok(Done::new(json!({"action": action, "message": message}), message))
}

/// The database a command works on. Unless `--dry-run`, the calendar and
/// settings from the old name are copied over the first time.
pub fn db_path(global: &Global) -> std::result::Result<PathBuf, Fail> {
    if !global.dry_run {
        crate::legacy::copy_config(&crate::settings::config_path());
    }
    if let Some(db) = &global.db {
        return Ok(db.clone());
    }
    let folder = if global.dry_run { crate::store::data_path } else { crate::store::data_dir };
    crate::legacy::database(folder().join("calendar.db"), global.dry_run).map_err(|e| Fail::from(Text(e)))
}

/// Runs one headless command. The app, `update`, `schema`, `describe` and
/// `mcp` are started by the program itself.
pub fn execute(global: &Global, command: &Command) -> Result {
    let db = db_path(global)?;
    let dry = global.dry_run;
    match command {
        Command::Agenda { days } => agenda(&Ctx::open(&db, dry)?, *days),
        Command::Event(EventCommand::List { from, to }) => event_list(&Ctx::open(&db, dry)?, from.as_deref(), to.as_deref()),
        Command::Event(EventCommand::Create { text, calendar }) => event_create(&mut Ctx::open(&db, dry)?, text, calendar.as_deref(), dry),
        Command::Event(EventCommand::Edit { pick, change }) => event_edit(&mut Ctx::open(&db, dry)?, pick, change, dry),
        Command::Event(EventCommand::Delete { pick }) => event_delete(&mut Ctx::open(&db, dry)?, pick, global),
        Command::Search { text } => search(&Ctx::open(&db, dry)?, text),
        Command::Calendar { .. } => calendar_list(&Ctx::open(&db, dry)?),
        Command::Import { what, calendar } => {
            let m = import(&db, what, calendar.as_deref(), dry)?;
            let text = if dry { format!("Dry run, nothing saved. It would report: {}", plain(&m)) } else { plain(&m) };
            Ok(Done::new(json!({"message": m, "dry_run": dry}), text))
        }
        Command::Sync => sync(&db, dry),
        Command::Conflict { .. } => conflict_list(&Ctx::open(&db, dry)?),
        Command::Account { verb } => {
            let ctx = Ctx::open(&db, dry)?;
            match verb {
                None | Some(AccountCommand::List) => account_list(&ctx),
                Some(AccountCommand::Add(add)) => account_add(&db, &ctx, add, dry),
                Some(AccountCommand::Remove { id }) => account_remove(ctx, id, global),
            }
        }
        Command::Bar => bar(&db, dry),
        Command::Doctor => Ok(doctor(&db, dry)),
        Command::Daemon { install, uninstall } => daemon(&db, global.db.is_some(), *install, *uninstall, dry),
        Command::Update | Command::Schema | Command::Describe | Command::Mcp => {
            Err(Fail::usage("that command is not headless", "calendar --help"))
        }
    }
}

/// The clap command tree, for `schema`, `describe` and `mcp`.
pub fn tree() -> clap::Command {
    Cli::command()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: CLD-SRS-028
    #[test]
    fn invite_text_cannot_drive_the_terminal() {
        assert_eq!(plain("Lunch\x1b]0;pwned\x07 \x1b[2J\rTeam"), "Lunch ]0;pwned   [2J Team");
        assert_eq!(plain("Café 🎉 – 3pm"), "Café 🎉 – 3pm");
        assert!(!plain("a\u{9b}31mb\u{7f}").chars().any(char::is_control));
    }

    #[test]
    fn conflicts_list_shows_your_version_and_the_current_one() {
        use crate::model::Calendar;
        use crate::sync::state::Conflict;
        let at = |h| NaiveDate::from_ymd_opt(2026, 12, 7).unwrap().and_hms_opt(h, 0, 0).unwrap();
        let ev = |id: &str, title: &str, h| Event {
            id: id.into(),
            uid: "u1".into(),
            calendar: "c".into(),
            title: title.into(),
            start: at(h),
            end: at(h + 1),
            tz: "Europe/Berlin".into(),
            ..Default::default()
        };
        let mut store = Store::open_in_memory().unwrap();
        let work = Calendar {
            id: "c".into(),
            name: "Work".into(),
            color: "#89b4fa".into(),
            enabled: true,
            default: false,
            account: "acc".into(),
            read_only: false,
            remote: None,
        };
        store.save_calendar(&work).unwrap();
        // An upload that met a newer copy stores no server version (`theirs`).
        store.replace_from_server("c", "u1", &[ev("e1", "Standup", 10)]).unwrap();
        let kept = |id: &str, uid: &str, mine| Conflict {
            id: id.into(),
            calendar: "c".into(),
            uid: uid.into(),
            title: "Standup".into(),
            at: Utc::now(),
            note: "Changed here and on the server.".into(),
            mine,
            theirs: vec![],
        };
        let holiday = Event { all_day: true, start: at(0), end: at(0) + Duration::days(2), ..ev("e3", "Trip", 0) };
        store.add_conflict(&kept("k1", "u1", vec![ev("e1", "Standup, my room", 9)])).unwrap();
        store.add_conflict(&kept("k2", "gone", vec![holiday])).unwrap();
        store.add_conflict(&kept("k3", "u1", vec![])).unwrap();
        let ctx = Ctx { store, settings: Settings::default(), zone: chrono_tz::Europe::Berlin };

        let v = conflicts_json(&ctx).unwrap();
        let by = |id: &str| v.iter().find(|c| c["id"] == id).unwrap();
        let k1 = by("k1");
        assert_eq!((k1["calendar"].as_str(), k1["account_id"].as_str()), (Some("Work"), Some("acc")));
        assert_eq!(k1["yours"][0]["title"], "Standup, my room");
        assert_eq!(k1["yours"][0]["start"], "2026-12-07T08:00:00Z");
        assert_eq!(k1["yours"][0]["start_local"], "2026-12-07T09:00:00+01:00");
        assert_eq!(k1["current"][0]["title"], "Standup");
        assert_eq!(k1["current"][0]["start"], "2026-12-07T09:00:00Z");
        // All-day: plain dates, last day included. Not in the calendar any more.
        let k2 = by("k2");
        assert_eq!((&k2["yours"][0]["start"], &k2["yours"][0]["end"]), (&json!("2026-12-07"), &json!("2026-12-08")));
        assert_eq!(k2["current"], json!([]));
        // Deleted here, changed on the server.
        assert_eq!(by("k3")["yours"], json!([]));
    }

    #[test]
    fn bar_text_is_not_read_as_markup() {
        assert_eq!(markup("Tom & Jerry <b>live</b>"), "Tom &amp; Jerry &lt;b&gt;live&lt;/b&gt;");
        // Already-escaped text is escaped again, so it shows exactly as typed.
        assert_eq!(markup("&amp;"), "&amp;amp;");
        assert_eq!(markup("Standup 9:30 – 10:00"), "Standup 9:30 – 10:00");
    }
}
