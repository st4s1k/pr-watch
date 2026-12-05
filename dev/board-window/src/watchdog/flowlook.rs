use super::clock::Clock;
use super::health::Health;
use super::moves::Move;
use super::signal::Signal;
use super::sleep::SLEEP_FILE;
use super::state::WatchState;
use super::table::Table;
use crate::cmds::files::pretty;
use crate::reader::hang::notes;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde_json::{json, Value};

pub const EVERY: i64 = 600;
pub const FILE: &str = "flow.json";

pub struct FlowLook {
    pub at: i64,
    pub failed: String,
    pub signals: Vec<Signal>,
}

impl FlowLook {
    pub(crate) fn of(text: &str) -> FlowLook {
        let got: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let signals = got["signals"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| serde_json::from_value(s.clone()).ok())
            .collect();
        FlowLook {
            at: got["at"].as_i64().unwrap_or(0),
            failed: got["failed"].as_str().unwrap_or("").to_string(),
            signals,
        }
    }

    fn save(&self, state: &dyn WatchState) {
        state.write(
            FILE,
            &format!(
                "{}\n",
                pretty(&json!({"at": self.at, "failed": self.failed, "signals": self.signals}))
            ),
        );
    }

    fn reads(health: &dyn Health, now: Timestamp) -> Result<(Vec<Table>, Vec<Move>), Error> {
        let tables = Table::all_of(&health.tables()?)
            .ok_or_else(|| Error::Unread("prw tables gave no tables list".to_string()))?;
        let yesterday = (now - SignedDuration::from_hours(24))
            .to_zoned(TimeZone::UTC)
            .strftime("%Y-%m-%d")
            .to_string();
        let moves = Move::all_of(&health.moves(&yesterday)?)
            .ok_or_else(|| Error::Unread("prw state moves gave no moves list".to_string()))?;
        Ok((tables, moves))
    }

    pub fn run(clock: &dyn Clock, state: &dyn WatchState, health: &dyn Health) {
        let saved = FlowLook::of(&state.read(FILE));
        let at = clock.seconds();
        if at - saved.at < EVERY {
            return;
        }
        let now = Timestamp::from_second(at).unwrap_or_default();
        let (tables, moves) = match FlowLook::reads(health, now) {
            Ok(read) => read,
            Err(failed) => {
                let failed = failed.to_string();
                if failed != saved.failed {
                    state.say(&format!("watchdog: flow: {failed}"));
                }
                return FlowLook {
                    at,
                    failed,
                    ..saved
                }
                .save(state);
            }
        };
        let open = Signal::all_of(
            &moves,
            &tables,
            now,
            &notes(&state.read(SLEEP_FILE)),
            health.manual_checks(),
        );
        let signals = Signal::merged(
            &saved.signals,
            open,
            &now.strftime("%Y-%m-%dT%H:%M:%S.000Z").to_string(),
        );
        FlowLook {
            at,
            failed: String::new(),
            signals,
        }
        .save(state);
    }
}
