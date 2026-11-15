//! The watcher as the page reads it: the chip's facts, the interval picker and the after-hours note, and the chip's
//! own colour and words. `power`, `mode`, `paused`, `last` and `checks` are the words' own (`prw status`).

use prw_core::clock;
use prw_core::config::Settings;
use prw_core::power::Power;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

use crate::net::Place;
use crate::schedule::Timing;
use crate::steps::Steps;

/// What the loop knows of itself now.
pub struct Facts {
    pub off: bool,
    pub asked: bool,
    pub checking: bool,
    /// Since when, and for what, a place cannot be reached.
    pub paused: Option<(i64, Place)>,
    /// When the last check ended, what it said and whether it went well.
    pub last: Option<(i64, String, bool)>,
    pub checks: u64,
}

/// The first of two stamps in the time they name (stamps sort as times).
fn later(a: Option<&str>, b: Option<&str>) -> Option<String> {
    a.into_iter().chain(b).max().map(String::from)
}

impl Facts {
    /// The watcher's block of /api/status.
    pub(crate) fn watcher(
        &self,
        state_dir: &StateDir,
        timing: &Timing,
        minutes: u32,
        now: i64,
    ) -> Value {
        let facts = self;
        let round = Steps::new(state_dir).shown();
        let (started, ended) = (round["startedAt"].as_str(), round["endedAt"].as_str());
        let latest = later(started, ended);
        let ago = latest
            .as_deref()
            .and_then(clock::parse)
            .map(|at| (now - at).max(0));
        let night = timing.interval() != 0 && !timing.working(minutes);
        let next = ended.and_then(clock::parse).map_or(now, |end| {
            end + i64::try_from(timing.after_hours()).unwrap_or(0)
        });
        let finished = facts.last.as_ref().is_none_or(|(_, _, ok)| *ok);
        json!({
            "power": if facts.off { "shut down" } else { "on" }, "mode": timing.words(minutes),
            "paused": facts.paused.map(|(since, place)| json!({"since": clock::stamp(since), "text": place.text(), "waitingFor": [place.name()]})),
            "last": facts.last.as_ref().map(|(at, said, ok)| json!({"at": clock::stamp(*at), "said": said, "ok": ok})),
            "checks": facts.checks,
            "running": !facts.off, "installed": true, "elsewhere": false,
            "lastCheck": started, "lastFinished": ended.filter(|_| finished), "lastEnd": ended, "secondsAgo": ago,
            "interval": timing.interval(), "checking": facts.checking,
            "afterHours": night.then(|| json!({"every": timing.after_hours(), "next": clock::stamp(next), "from": timing.hours_from()})),
            "steps": round,
            "off": facts.off.then(|| json!({"since": clock::stamp(Power::of(state_dir).off_since().unwrap_or(now))})),
            "pauseNote": null, "asked": facts.asked, "notify": Settings::of(state_dir).notifications_on(),
        })
    }

    /// The header's chip for a watcher block: grey when shut down, amber while GitHub cannot be reached, red when the last
    /// check failed, else green.
    pub fn health(watcher: &Value) -> Value {
        if let Some(off) = watcher["off"].as_object() {
            return json!({"level": "grey", "kind": "off", "text": "Off", "since": off["since"], "detail": ""});
        }
        if let Some(paused) = watcher["paused"].as_object() {
            let place = paused["waitingFor"][0].as_str().unwrap_or("GitHub");
            return json!({"level": "amber", "kind": "down", "text": format!("Can't reach {place} · VPN?"), "since": paused["since"], "detail": paused["text"]});
        }
        match watcher["last"].as_object() {
            Some(last) if last["ok"] == false => {
                json!({"level": "red", "kind": "plain", "text": "Last check failed", "detail": last["said"]})
            }
            _ => json!({"level": "green", "kind": "ok", "text": "OK", "detail": ""}),
        }
    }
}
