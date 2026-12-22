use num_traits::ToPrimitive;
use prw_core::config::Settings;
use prw_store::power::Power;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::net::Place;
use crate::schedule::{Timing, PAUSED_EVERY};
use crate::steps::Steps;

pub struct Facts {
    pub off: bool,
    pub asked: bool,
    pub checking: bool,
    pub paused: Option<(i64, Place)>,
    pub tried: Option<i64>,
    pub last: Option<(i64, String, bool)>,
    pub checks: u64,
}

fn later(a: Option<&str>, b: Option<&str>) -> Option<String> {
    a.into_iter().chain(b).max().map(String::from)
}

impl Facts {
    pub fn watcher(&self, state_dir: &StateDir, timing: &Timing, minutes: u32, now: i64) -> Value {
        let facts = self;
        let round = Steps::new(state_dir).shown();
        let (started, ended) = (round["startedAt"].as_str(), round["endedAt"].as_str());
        let latest = later(started, ended);
        let ago = latest
            .as_deref()
            .and_then(clock::parse)
            .map(|at| (now - at).max(0));
        let night = !timing.working(minutes);
        let end = ended.and_then(clock::parse);
        let secs = timing.secs(minutes);
        let next_try = (facts.paused.is_some() && secs != 0).then(|| {
            let wait = PAUSED_EVERY.to_u64().unwrap_or_default().min(secs);
            facts.tried.or(end).unwrap_or(now) + i64::try_from(wait).unwrap_or(0)
        });
        let next = next_try.or_else(|| {
            (timing.after_hours() != 0).then(|| {
                end.map_or(now, |end| {
                    end + i64::try_from(timing.after_hours()).unwrap_or(0)
                })
            })
        });
        let finished = facts.last.as_ref().is_none_or(|(_, _, ok)| *ok);
        json!({
            "power": if facts.off { "shut down" } else { "on" }, "mode": timing.words(minutes),
            "paused": facts.paused.map(|(since, place)| json!({"since": clock::stamp(since), "text": place.text(), "waitingFor": [place.name()], "next": next_try.map(clock::stamp)})),
            "last": facts.last.as_ref().map(|(at, said, ok)| json!({"at": clock::stamp(*at), "said": said, "ok": ok})),
            "checks": facts.checks,
            "running": !facts.off, "installed": true, "elsewhere": false,
            "lastCheck": started, "lastFinished": ended.filter(|_| finished), "lastEnd": ended, "secondsAgo": ago,
            "interval": timing.interval(), "manual": timing.manual(minutes), "checking": facts.checking,
            "afterHours": night.then(|| json!({"every": timing.after_hours(), "next": next.map(clock::stamp), "from": timing.hours_from()})),
            "steps": round,
            "off": facts.off.then(|| json!({"since": clock::stamp(Power::of(state_dir).off_since().unwrap_or(now))})),
            "pauseNote": null, "asked": facts.asked, "notify": Settings::of(state_dir).notifications_on(),
        })
    }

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
