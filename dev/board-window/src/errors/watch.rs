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

pub const USAGE: &str = "errorwatch: the installed PR Watch's new error records, for the runner's errors loop to triage (prw-dev run errorwatch --take|--outcome|--back|--settle|--ack|--untake|--clear-shown|--check-now ...)";
pub const EVERY: f64 = 600.0;
const EVERY_SECS: i64 = 600;
pub const AGAIN: &str = "again in the next batch";
pub const CHECK_NOW: &str = "errors-check-now";
pub const CHECKED: &str = "errors-checked.json";
pub const CHECK_FRESH: f64 = 600.0;
pub const CHECKED_SHOWN: f64 = 10.0;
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub told: Map<String, Value>,
    pub sent: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GiveBack {
    pub why: Option<String>,
    pub wait_secs: u64,
}

impl GiveBack {
    pub fn words(&self) -> &str {
        self.why
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(AGAIN)
    }
}

pub trait WatchWorld {
    fn now(&mut self) -> Zoned;
    fn ctl(&mut self, args: &[String]) -> (i32, String);
    fn told(&mut self) -> Option<Told>;
    fn save_told(&mut self, told: &Told);
    fn store(&mut self) -> Vec<Entry>;
    fn save_store(&mut self, entries: &[Entry]);
    fn health(&mut self) -> Option<Value>;
    fn read_failed(&mut self, why: Option<&str>);
    fn read(&mut self, path: &str) -> Result<String, Error>;
    fn write(&mut self, path: &str, text: &str) -> Result<(), Error>;
    fn queue_add(&mut self, item: &str) -> (i32, String);
    fn runner_errors(&mut self) -> Option<Vec<Value>>;
    fn request_check(&mut self);
    fn print(&mut self, line: &str);
    fn fail(&mut self, line: &str);
}

pub struct ErrorWatch;

impl ErrorWatch {
    pub fn run(w: &mut dyn WatchWorld, argv: &[String]) {
        let (cmd, args) = argv
            .split_first()
            .map_or(("", argv), |(cmd, args)| (cmd.as_str(), args));
        match cmd {
            "--take" => {
                let taken = Self::take(w, false);
                w.print(&py_json(&Value::Array(taken)));
            }
            "--outcome" if args.len() >= 3 => {
                Self::outcome(w, &args[0], &args[1], &args[2..].join(" "));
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
                let told = Self::settle(w, args, &GiveBack::default());
                w.print(&told);
            }
            "--ack" => {
                let n = if args.is_empty() {
                    0
                } else {
                    Self::ack(w, args)
                };
                w.print(&n.to_string());
            }
            "--untake" => Self::untake(w, args, &GiveBack::default()),
            "--clear-shown" => {
                let mut kept = Store::from(w.store());
                let n = kept.clear_shown(args);
                w.save_store(&kept);
                w.print(&n.to_string());
            }
            "--check-now" => w.request_check(),
            _ => w.fail(USAGE),
        }
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let (out, errs) = Self::call(tools, args);
        for line in &out {
            println!("{line}");
        }
        for line in &errs {
            eprintln!("{line}");
        }
        i32::from(!errs.is_empty())
    }

    pub fn press(tools: &Path, args: &[String]) -> Result<String, Error> {
        let (out, errs) = Self::call(tools, args);
        if errs.is_empty() {
            Ok(out.join("\n"))
        } else {
            Err(Error::Failed(errs.join("\n")))
        }
    }

    fn call(tools: &Path, args: &[String]) -> (Vec<String>, Vec<String>) {
        let mut w = Real::at(tools);
        w.ship.loud = false;
        w.locked(|w| Self::run(w, args));
        (w.out, w.errs)
    }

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

    fn failing(r: &Value) -> Value {
        let own = r["lane"] == "tools";
        Store::or_null(if own || !truthy(r.get("failingSince")) {
            r.get("firstSeen")
        } else {
            r.get("failingSince")
        })
    }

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
            out.insert("lane".into(), r["lane"].clone());
        }
        out
    }

    fn key_of(r: &Value) -> String {
        Store::said(r.get("id"))
    }

    pub fn take(w: &mut dyn WatchWorld, check_now: bool) -> Vec<Value> {
        let state = w.told();
        let read = Self::look(w);
        w.read_failed(read.as_ref().err().map(Error::to_string).as_deref());
        let Ok(app) = read else { return vec![] };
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
                w.save_store(&kept);
            }
        }
        let Some(mut state) = state else {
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
            || (!check_now
                && sent
                    .is_some_and(|sent| now.timestamp().duration_since(sent).as_secs_f64() < EVERY))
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
        };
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

    pub fn ack(w: &mut dyn WatchWorld, ids: &[String]) -> u64 {
        let (code, out) = w.ctl(&[&["errors-ack".to_string()], ids].concat());
        let said = out.trim();
        if code == 0 && !said.is_empty() && said.bytes().all(|b| b.is_ascii_digit()) {
            said.parse().unwrap_or(0)
        } else {
            0
        }
    }

    pub fn untake(w: &mut dyn WatchWorld, given: &[String], back: &GiveBack) {
        let mut kept = Store::from(w.store());
        let ids = if given.is_empty() {
            kept.pending()
        } else {
            given.to_vec()
        };
        let now = w.now();
        if let Some(mut state) = w.told() {
            state.told.retain(|i, _| !ids.contains(i));
            state.sent = if back.wait_secs > 0 {
                let shift = back.wait_secs.cast_signed() - EVERY_SECS;
                let at = now
                    .checked_add(jiff::SignedDuration::from_secs(shift))
                    .unwrap_or_else(|_| now.clone());
                json!(Store::at(&at))
            } else {
                Value::Null
            };
            w.save_told(&state);
        }
        kept.give_back(&ids, &now, back.why.as_deref());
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

    fn word_of(kind: &str) -> &str {
        match kind {
            "bug" => "bug queued",
            "already" => "already queued",
            "back" => "came back",
            other => other,
        }
    }

    pub fn settle(w: &mut dyn WatchWorld, ids: &[String], back: &GiveBack) -> String {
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
            .collect();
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
            Self::untake(w, &left, back);
        }
        let mut told: Vec<String> = counts
            .iter()
            .map(|(k, n)| format!("{n} {}", Self::word_of(k)))
            .collect();
        if !left.is_empty() {
            told.push(format!("{} with no outcome: {}", left.len(), back.words()));
        }
        if told.is_empty() {
            "nothing to settle".to_string()
        } else {
            told.join(", ")
        }
    }
}
