use num_traits::ToPrimitive;
use prw_answers::panel::PanelTone;
use prw_answers::watcher::{
    HealthKind, WatcherAfterHours, WatcherHealth, WatcherLast, WatcherPaused, WatcherState,
};
use prw_core::config::Settings;
use prw_store::power::Power;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::net::Place;
use crate::schedule::{Timing, PAUSED_EVERY};
use crate::steps::Steps;

pub struct Facts {
    pub off: bool,
    pub checking: bool,
    pub paused: Option<(i64, Place)>,
    pub tried: Option<i64>,
    pub last: Option<(i64, String, bool)>,
    pub checks: u64,
}

impl Facts {
    pub fn watcher(
        &self,
        state_dir: &StateDir,
        timing: &Timing,
        minutes: u32,
        now: i64,
    ) -> WatcherState {
        let facts = self;
        let round = Steps::new(state_dir).shown();
        let end = round["endedAt"].as_str().and_then(clock::parse);
        let night = !timing.working(minutes);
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
        WatcherState {
            off_since: facts
                .off
                .then(|| Power::of(state_dir).off_since().unwrap_or(now)),
            paused: facts.paused.map(|(since, place)| WatcherPaused {
                since,
                text: place.text(),
                waiting_for: vec![place.name().to_owned()],
                next: next_try,
            }),
            last: facts.last.as_ref().map(|(at, said, ok)| WatcherLast {
                at: *at,
                said: said.clone(),
                ok: *ok,
            }),
            checks: facts.checks,
            last_finished: end.filter(|_| finished),
            last_end: end,
            interval: i64::try_from(timing.interval()).unwrap_or(0),
            manual: timing.manual(minutes),
            checking: facts.checking,
            after_hours: night.then(|| WatcherAfterHours {
                every: i64::try_from(timing.after_hours()).unwrap_or(0),
                next,
                from: timing.hours_from(),
            }),
            steps: round,
            notify: Settings::of(state_dir).notifications_on(),
        }
    }

    pub fn health(watcher: &WatcherState) -> WatcherHealth {
        if let Some(since) = watcher.off_since {
            return WatcherHealth {
                level: PanelTone::Grey,
                kind: HealthKind::Off,
                text: "Off".into(),
                since: Some(since),
                detail: String::new(),
            };
        }
        if let Some(paused) = &watcher.paused {
            let place = paused.waiting_for.first().map_or("GitHub", String::as_str);
            return WatcherHealth {
                level: PanelTone::Amber,
                kind: HealthKind::Down,
                text: format!("Can't reach {place} · VPN?"),
                since: Some(paused.since),
                detail: paused.text.clone(),
            };
        }
        match &watcher.last {
            Some(last) if !last.ok => WatcherHealth {
                level: PanelTone::Red,
                kind: HealthKind::Plain,
                text: "Last check failed".into(),
                since: None,
                detail: last.said.clone(),
            },
            _ => WatcherHealth {
                level: PanelTone::Green,
                kind: HealthKind::Ok,
                text: "OK".into(),
                since: None,
                detail: String::new(),
            },
        }
    }
}
