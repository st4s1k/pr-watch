// The flow watch's look (the watchdog hosts it, at most once per 10 min): PR Watch's tables and the last day's moves in, read
// through prw, the open signals (flow.rs) out, kept in state/flow.json. Each new one is told to the dev chat in one line, once.
// A chat that cannot be reached leaves them unsaid for the next look. A read that fails is said once in queue.log with its
// reason, and the signals stay as they were. No AI runs for a look that has nothing new. Twin of runner/ts/flowlook.ts, which
// is gone; tests/flowlook.rs.
use super::flow::{merged, moves_of, signals_of, tables_of, Move, Signal, Table, EVERY, FILE};
use super::sleep::SLEEP_FILE;
use super::WatchWorld;
use crate::Error;
use crate::cmds::files::pretty;
use crate::devchat::NAME as DEV;
use crate::reader::hang::notes;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde_json::{json, Value};

/// What state/flow.json holds: the look's time, why its last read failed ("": it did not), the open signals
struct Kept {
    at: i64,
    failed: String,
    signals: Vec<Signal>,
}

fn kept_of(text: &str) -> Kept {
    let got: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let signals = got["signals"].as_array().into_iter().flatten().filter_map(|s| serde_json::from_value(s.clone()).ok()).collect();
    Kept { at: got["at"].as_i64().unwrap_or(0), failed: got["failed"].as_str().unwrap_or("").to_string(), signals }
}

fn save(w: &mut dyn WatchWorld, kept: &Kept) {
    w.write(FILE, &format!("{}\n", pretty(&json!({"at": kept.at, "failed": kept.failed, "signals": kept.signals}))));
}

/// The tables and the moves of this look, or the one reason a read failed
fn reads(w: &mut dyn WatchWorld, now: Timestamp) -> Result<(Vec<Table>, Vec<Move>), Error> {
    let tables = tables_of(&w.tables()?).ok_or_else(|| Error::Unread("prw tables gave no tables list".to_string()))?;
    let yesterday = (now - SignedDuration::from_hours(24)).to_zoned(TimeZone::UTC).strftime("%Y-%m-%d").to_string(); // UTC, as prw reads it
    let moves = moves_of(&w.moves(&yesterday)?).ok_or_else(|| Error::Unread("prw state moves gave no moves list".to_string()))?;
    Ok((tables, moves))
}

pub fn flow_look(w: &mut dyn WatchWorld) {
    let saved = kept_of(&w.read(FILE));
    let at = w.seconds();
    if at - saved.at < EVERY {
        return;
    }
    let now = Timestamp::from_second(at).unwrap_or_default();
    let (tables, moves) = match reads(w, now) {
        Ok(read) => read,
        Err(failed) => {
            let failed = failed.to_string();
            if failed != saved.failed {
                w.say(&format!("watchdog: flow: {failed}")); // said once; the signals stay as they were
            }
            return save(w, &Kept { at, failed, ..saved });
        }
    };
    let open = signals_of(&moves, &tables, now, &notes(&w.read(SLEEP_FILE)), w.manual_checks());
    let mut signals = merged(&saved.signals, open, &now.strftime("%Y-%m-%dT%H:%M:%S.000Z").to_string());
    let unsaid: Vec<&str> = signals.iter().filter(|s| !s.said).map(|s| s.line.as_str()).collect();
    if !unsaid.is_empty() {
        match w.tell(&unsaid.join("\n")) {
            None => signals.iter_mut().for_each(|s| s.said = true),
            Some(why) => w.say(&format!("watchdog: flow: {DEV} not reached ({why})")),
        }
    }
    save(w, &Kept { at, failed: String::new(), signals });
}
