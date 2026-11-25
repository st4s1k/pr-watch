// The installed PR Watch's new error records, for the errors loop to triage (mod.rs; the maintainer, 2026-10-06: "why isn't
// it auto handled by the main job ... orchestrator"), and what became of each, for the devboard's Errors card (store.rs,
// state/errors.json). Twin of runner/ts/errorwatch.ts, which is gone.
//
//   prw-dev run errorwatch --take        the records to triage now, as JSON, marked told and kept, each with the PR Watch
//                                         version it happened on (its "version" field, else null); [] when none yet
//   ... --outcome ID KIND TEXT            the triage's word on one: KIND bug, already, network, known or other; for bug and
//                                         already TEXT is the item's exact bold title
//   ... --back ID ITEM VERSION COMMIT FIX one that came back after its fix shipped: when it happened on VERSION (the fix's) or
//                                         later, ITEM opens with the fix (FIX, its title; COMMIT, its commit), is queued
//                                         (queue-add --force error-ID) and kind back is recorded; else it says "not back"
//   ... --settle ID…                      after a triage that ended READY: those with an outcome acknowledged in PR Watch (as
//                                         --ack), those without given back (as --untake); prints the batch in words
//   ... --lines ID…                       after the settle: the dev chat's line for each of those with an outcome and not told
//                                         yet (Error: <source>: <what>. Queued: ...), marked told; one line each
//   ... --ack ID…                         acknowledged in PR Watch's own Errors; prints how many
//   ... --untake [ID…]                    given back: they come again in the next batch; no ID: every one taken and not
//                                         settled (a loop stopped mid-batch)
//   ... --clear-shown ID…                 the devboard's × and Clear done: those records' decided entries out of the store, as
//                                         the devboard saw them finished; prints how many
//
// The runner depends on PR Watch, never the other way (the maintainer: "it's important that PR Watch doesn't depend on
// devboard, devboard is for development only"): it uses PR Watch's public command, `prw errors --json` and `prw errors-ack`.
// Pure: the world comes in as a WatchWorld, the real one in world.rs. The `--back` verb is cameback.rs's.
use super::cameback::CameBack;
use super::store::{Entry, Store, KINDS};
use super::world::Real;
use crate::cmds::livestream::{py_json, py_str, truthy, words};
use crate::queue::checks::Checks;
use crate::reader::holds::iso;
use crate::Error;
use jiff::Zoned;
use serde_json::{json, Map, Value};
use std::path::Path;

const DROP_WINDOW: f64 = 5.0; // minutes: drops this close to a told one are the same drop

pub const USAGE: &str = "errorwatch: the installed PR Watch's new error records, for the runner's errors loop to triage (prw-dev run errorwatch --take|--outcome|--back|--settle|--lines|--ack|--untake|--clear-shown ...)";
pub const EVERY: f64 = 600.0; // s: at most one batch per 10 min
const SEVERE: [&str; 3] = ["warning", "error", "critical"];
const SHOWN: [&str; 10] = [
    "id",
    "severity",
    "source",
    "message",
    "detail",
    "fixHint",
    "link",
    "firstSeen",
    "failingSince",
    "count",
];

/// state/.errors-told.json: since when each record told fails, and when the last batch went (null: none yet)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub told: Map<String, Value>,
    pub sent: Value,
}

pub trait WatchWorld {
    fn now(&mut self) -> Zoned;
    /// PR Watch's command: its exit status and what it printed; (2, "") when it cannot run
    fn ctl(&mut self, args: &[String]) -> (i32, String);
    /// None when there is no file or no JSON in it
    fn told(&mut self) -> Option<Told>;
    fn save_told(&mut self, told: &Told);
    fn store(&mut self) -> Vec<Entry>;
    fn save_store(&mut self, entries: &[Entry]);
    /// state/health.json, none when there is none or no JSON in it
    fn health(&mut self) -> Option<Value>;
    /// Why PR Watch's errors cannot be read, none when they can
    fn read_failed(&mut self, why: Option<&str>);
    /// An item's text
    fn read(&mut self, path: &str) -> Result<String, Error>;
    fn write(&mut self, path: &str, text: &str) -> Result<(), Error>;
    /// queue-add --force: its exit status and what it said
    fn queue_add(&mut self, name: &str, item: &str) -> (i32, String);
    /// The runners' own red errors now (runner.rs); none when the board cannot be read
    fn runner_errors(&mut self) -> Option<Vec<Value>>;
    fn print(&mut self, line: &str);
    /// On stderr: the run fails (exit 1)
    fn fail(&mut self, line: &str);
}

/// The error watch's calls: each verb of `prw-dev run errorwatch`, on a `WatchWorld`
pub struct ErrorWatch;

impl ErrorWatch {
    /// One call, as its command line says it
    pub fn run(w: &mut dyn WatchWorld, argv: &[String]) {
        let (cmd, args) = argv
            .split_first()
            .map_or(("", argv), |(cmd, args)| (cmd.as_str(), args));
        match cmd {
            "--take" => {
                let taken = Self::take(w);
                w.print(&py_json(&Value::Array(taken)));
            }
            "--outcome" if args.len() >= 3 => {
                Self::outcome(w, &args[0], &args[1], &args[2..].join(" "))
            }
            "--back" if args.len() >= 5 => CameBack::back(
                w,
                &args[0],
                &args[1],
                &args[2],
                &args[3],
                &args[4..].join(" "),
            ),
            "--settle" => {
                let told = Self::settle(w, args);
                w.print(&told);
            }
            "--lines" => Self::lines(w, args).iter().for_each(|line| w.print(line)),
            "--ack" => {
                let n = if args.is_empty() {
                    0
                } else {
                    Self::ack(w, args)
                };
                w.print(&n.to_string());
            }
            "--untake" => Self::untake(w, args),
            "--clear-shown" => {
                let mut kept = Store::from(w.store());
                let n = kept.clear_shown(args);
                w.save_store(&kept);
                w.print(&n.to_string());
            }
            _ => w.fail(USAGE),
        }
    }

    /// `errorwatch <verb> ...`: exit 1 when a line failed, else 0
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let (out, errs) = Self::call(tools, args);
        out.iter().for_each(|line| println!("{line}"));
        errs.iter().for_each(|line| eprintln!("{line}"));
        i32::from(!errs.is_empty())
    }

    /// The devboard's press (Clear on its Errors card), in the window's own process: what it printed, or what it failed with
    pub fn press(tools: &Path, args: &[String]) -> Result<String, Error> {
        let (out, errs) = Self::call(tools, args);
        if errs.is_empty() {
            Ok(out.join("\n"))
        } else {
            Err(Error::Failed(errs.join("\n")))
        }
    }

    /// One call under the lock: what it printed, and what it failed with
    fn call(tools: &Path, args: &[String]) -> (Vec<String>, Vec<String>) {
        let mut w = Real::at(tools);
        w.ship.loud = false; // a queue.log line is not printed: `--take` prints JSON alone
        w.locked(|w| Self::run(w, args));
        (w.out, w.errs)
    }

    /// PR Watch's error records (the "errors" list of `prw errors --json`): the list, or why it cannot be read
    pub fn look(w: &mut dyn WatchWorld) -> Result<Vec<Value>, Error> {
        let (code, out) = w.ctl(&["errors".to_string(), "--json".to_string()]);
        if code != 0 {
            return Err(Error::Failed(if code == 2 && out.is_empty() {
                "prw did not run".to_string()
            } else {
                format!("prw errors exited {code}")
            }));
        }
        let found: Value = serde_json::from_str(&out)
            .map_err(|_| Error::Unread("prw errors printed no JSON".to_string()))?;
        let list = found
            .get("errors")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::Unread("prw errors gave no \"errors\" list".to_string()))?;
        Ok(list.iter().filter(|r| r.is_object()).cloned().collect())
    }

    /// failingSince, else firstSeen. A runner's own error is the same one while its key is (its time is only HH:MM: a stop that
    /// lasts into the next day is no new failure)
    fn failing(r: &Value) -> Value {
        let own = r["lane"] == "tools";
        Store::or_null(if own || !truthy(r.get("failingSince")) {
            r.get("firstSeen")
        } else {
            r.get("failingSince")
        })
    }

    /// A value JavaScript counts as true, as text; "" for one it does not
    fn text_of(v: &Value) -> String {
        if truthy(Some(v)) {
            Store::said(Some(v))
        } else {
            String::new()
        }
    }

    pub fn is_open(r: &Value) -> bool {
        let (since, recovered) = (
            Self::text_of(&Self::failing(r)),
            Self::text_of(&r["recoveredAt"]),
        );
        let severe = r["severity"].as_str().is_some_and(|s| SEVERE.contains(&s));
        severe
            && !truthy(r.get("acknowledged"))
            && (recovered.is_empty() || recovered.encode_utf16().lt(since.encode_utf16()))
    }

    /// The health check green, or too old to hold for, or none (no health loop: nothing to hold for)
    pub fn green(health: Option<&Value>, now: &Zoned) -> bool {
        let Some(h) = health.and_then(Value::as_object) else {
            return true;
        };
        let Some(at) = h.get("at").and_then(|at| {
            iso(&if at.is_null() {
                String::new()
            } else {
                Store::said(Some(at))
            })
        }) else {
            return true;
        };
        let fresh = now.timestamp().duration_since(at).as_secs_f64() < 300.0;
        h.get("green").is_none_or(|green| truthy(Some(green))) || !fresh
    }

    /// A record as the triage reads it: each field as text, its first 600 characters
    fn shown(r: &Value) -> Entry {
        let mut out: Entry = SHOWN
            .iter()
            .map(|k| {
                (
                    k.to_string(),
                    r.get(*k)
                        .filter(|v| !v.is_null())
                        .map_or(Value::Null, |v| json!(Checks::cut(&py_str(v), 600))),
                )
            })
            .collect();
        if truthy(r.get("lane")) {
            out.insert("lane".into(), r["lane"].clone()); // a runner's own error says its lane
        }
        out
    }

    /// A record's key in the told file
    fn key_of(r: &Value) -> String {
        Store::said(r.get("id"))
    }

    pub fn take(w: &mut dyn WatchWorld) -> Vec<Value> {
        let state = w.told();
        let read = Self::look(w);
        w.read_failed(read.as_ref().err().map(Error::to_string).as_deref());
        let Ok(app) = read else { return vec![] }; // cannot read PR Watch's errors: no triage for it (queue.log says why)
        let (mut kept, now) = (Store::from(w.store()), w.now());
        let board = w.runner_errors();
        let found: Vec<Value> = app
            .into_iter()
            .chain(board.clone().unwrap_or_default())
            .filter(|r| truthy(r.get("id")))
            .collect();
        if board.is_some() {
            let open: Vec<Value> = found
                .iter()
                .filter(|r| Self::is_open(r))
                .map(|r| r["id"].clone())
                .collect();
            if kept.gone(&open, &now) {
                w.save_store(&kept); // given back, then closed meanwhile (in PR Watch, or off the board): settled
            }
        }
        let Some(mut state) = state else {
            // the first run: what is there is known, nothing is said
            w.save_told(&Told {
                told: found
                    .iter()
                    .map(|r| (Self::key_of(r), Self::failing(r)))
                    .collect(),
                sent: Value::Null,
            });
            return vec![];
        };
        if let Some(board) = &board {
            // a runner error off the board is forgotten: it is news if it comes again
            let before = state.told.len();
            state.told.retain(|i, _| {
                !i.starts_with("runner-") || board.iter().any(|r| r["id"].as_str() == Some(i))
            });
            if state.told.len() != before {
                w.save_told(&state);
            }
        }
        if !Self::green(w.health().as_ref(), &now) {
            return vec![];
        }
        let fresh: Vec<&Value> = found
            .iter()
            .filter(|r| {
                Self::is_open(r)
                    && !Store::same(
                        &Store::or_null(state.told.get(&Self::key_of(r))),
                        &Self::failing(r),
                    )
            })
            .collect();
        let sent = if truthy(Some(&state.sent)) {
            iso(&Store::said(Some(&state.sent)))
        } else {
            None
        };
        if fresh.is_empty()
            || sent.is_some_and(|sent| now.timestamp().duration_since(sent).as_secs_f64() < EVERY)
        {
            return vec![];
        }
        for r in &fresh {
            state.told.insert(Self::key_of(r), Self::failing(r));
        }
        state.sent = json!(Store::at(&now));
        w.save_told(&state);
        let version = |r: &Value| {
            if truthy(r.get("version")) {
                json!(Store::said(r.get("version")))
            } else {
                Value::Null
            }
        }; // its release, when PR Watch writes it
        let taken: Vec<Value> = fresh
            .iter()
            .map(|r| {
                Value::Object(
                    Self::shown(r)
                        .into_iter()
                        .chain([("version".to_string(), version(r))])
                        .collect(),
                )
            })
            .collect();
        kept.remember(&taken, &now);
        w.save_store(&kept);
        taken
    }

    /// Acknowledged through PR Watch's own command: how many (a record that fails again later is no longer acknowledged there,
    /// and is taken again here)
    pub fn ack(w: &mut dyn WatchWorld, ids: &[String]) -> u64 {
        let (code, out) = w.ctl(&[&["errors-ack".to_string()], ids].concat());
        let said = out.trim();
        if code == 0 && !said.is_empty() && said.bytes().all(|b| b.is_ascii_digit()) {
            said.parse().unwrap_or(0)
        } else {
            0
        }
    }

    pub fn untake(w: &mut dyn WatchWorld, given: &[String]) {
        let mut kept = Store::from(w.store());
        let ids = if given.is_empty() {
            kept.pending()
        } else {
            given.to_vec()
        };
        if let Some(mut state) = w.told() {
            state.told.retain(|i, _| !ids.contains(i));
            state.sent = Value::Null;
            w.save_told(&state);
        }
        kept.give_back(&ids, &w.now());
        w.save_store(&kept);
    }

    pub fn outcome(w: &mut dyn WatchWorld, i: &str, kind: &str, text: &str) {
        if !KINDS.contains(&kind) || kind == "back" {
            let kinds = KINDS
                .iter()
                .filter(|k| **k != "back")
                .copied()
                .collect::<Vec<_>>()
                .join(", ");
            return w.fail(&format!("errorwatch --outcome: the kind is one of {kinds}, not {} (one that came back: --back)", Checks::py_repr(kind)));
        }
        let mut kept = Store::from(w.store());
        if !kept.decide(
            i,
            kind,
            &Checks::cut(&words(text), 300),
            &w.now(),
            Map::new(),
        ) {
            return w.fail(&format!("errorwatch --outcome: no record {i} was taken"));
        }
        w.save_store(&kept);
    }

    /// A kind in the settle's words
    fn word_of(kind: &str) -> &str {
        match kind {
            "bug" => "bug queued",
            "already" => "already queued",
            "back" => "came back",
            other => other,
        }
    }

    /// After READY: what has an outcome acknowledged in PR Watch, what has none given back; the batch in words
    pub fn settle(w: &mut dyn WatchWorld, ids: &[String]) -> String {
        let kept = Store::from(w.store());
        let kind_of = |i: &String| {
            kept.newest(i)
                .and_then(|place| kept[place].get("outcome"))
                .filter(|o| truthy(Some(o)))
                .map(|o| Store::said(o.get("kind")))
        };
        let (done, left): (Vec<String>, Vec<String>) =
            ids.iter().cloned().partition(|i| kind_of(i).is_some());
        let app: Vec<String> = done
            .iter()
            .filter(|i| !i.starts_with("runner-"))
            .cloned()
            .collect(); // a runner's own error is not in PR Watch
        let mut counts: Vec<(String, usize)> = vec![];
        for kind in done.iter().filter_map(kind_of) {
            match counts.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, n)) => *n += 1,
                None => counts.push((kind, 1)),
            }
        }
        if !app.is_empty() {
            Self::ack(w, &app);
        }
        if !left.is_empty() {
            Self::untake(w, &left);
        }
        let mut told: Vec<String> = counts
            .iter()
            .map(|(k, n)| format!("{n} {}", Self::word_of(k)))
            .collect();
        if !left.is_empty() {
            told.push(format!(
                "{} with no outcome: again in the next batch",
                left.len()
            ));
        }
        if told.is_empty() {
            "nothing to settle".to_string()
        } else {
            told.join(", ")
        }
    }

    /// The queued item a decided record belongs to: its title, none when it has no item
    fn item_title(e: &Entry) -> Option<String> {
        let title = e.get("outcome")?.get("title")?.as_str()?;
        (!title.is_empty()).then(|| Checks::cut(&words(title), 60))
    }

    /// The dev chat's lines for those records the triage decided, each once (marked told, saved)
    pub fn lines(w: &mut dyn WatchWorld, ids: &[String]) -> Vec<String> {
        let (mut kept, now) = (Store::from(w.store()), w.now());
        let mut told: Vec<(Option<String>, Vec<String>)> = vec![]; // per queued item (None: no item), its records' lines
        let mut drops: Vec<String> = vec![]; // the sources of the network drops, each once
        let sent_lately = Self::drop_sent_lately(&kept, &now);
        for i in ids {
            let Some(e) = kept.newest_mut(i) else {
                continue;
            };
            if !truthy(e.get("outcome")) || truthy(e.get("toldDev")) {
                continue;
            }
            if Self::is_drop(e) {
                let source = Store::said(e.get("source"));
                if !drops.contains(&source) {
                    drops.push(source);
                }
                e.insert("toldDev".into(), json!(Store::at(&now)));
                continue;
            }
            let (title, line) = (Self::item_title(e), Store::dev_line(e));
            match told
                .iter_mut()
                .find(|(t, _)| title.is_some() && *t == title)
            {
                Some((_, lines)) => lines.push(line),
                None => told.push((title, vec![line])),
            }
            e.insert("toldDev".into(), json!(Store::at(&now)));
        }
        if !told.is_empty() || !drops.is_empty() {
            w.save_store(&kept);
        }
        let mut said: Vec<String> = told
            .into_iter()
            .map(
                |(title, mut lines)| match title.filter(|_| lines.len() > 1) {
                    Some(t) => {
                        format!("{} records fold into the queued item \"{t}\".", lines.len())
                    } // one message per item
                    None => lines.remove(0),
                },
            )
            .collect();
        if !drops.is_empty() && !sent_lately {
            said.push(format!(
                "Network drop: {} read{} failed ({}), nothing queued.",
                drops.len(),
                if drops.len() > 1 { "s" } else { "" },
                drops.join(", ")
            ));
        }
        said
    }

    /// A record the triage called a network drop
    fn is_drop(e: &Entry) -> bool {
        e.get("outcome")
            .and_then(|o| o.get("kind"))
            .and_then(Value::as_str)
            == Some("network")
    }

    /// A network drop was told in the last `DROP_WINDOW` minutes: the drop goes on, it is not told again
    fn drop_sent_lately(kept: &Store, now: &Zoned) -> bool {
        let now = now.datetime();
        kept.iter()
            .filter(|e| Self::is_drop(e))
            .filter_map(|e| {
                e.get("toldDev")?
                    .as_str()?
                    .parse::<jiff::civil::DateTime>()
                    .ok()
            })
            .any(|t| {
                now.since(t).is_ok_and(|d| {
                    d.total((jiff::Unit::Minute, t))
                        .is_ok_and(|m| (0.0..DROP_WINDOW).contains(&m))
                })
            })
    }
}
