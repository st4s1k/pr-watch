use super::checks::Flag;
use super::world::{Entry, Place, World};
use crate::cmds::files;
use crate::control::worker::LaneWorker;
use crate::reader::hang::hours_minutes;
use crate::reader::items::{self, dots_off};
use crate::reader::{lanes, parts};
use crate::standing::WaitWhy;
use num_traits::ToPrimitive;
use regex::Regex;
use std::collections::HashSet;

const IDLE: i64 = 3 * 3600;

pub fn last_done(log: &[String], folder: &str) -> Option<i64> {
    let re = Regex::new(&format!(
        r"queue folder: {}: .+: \S+ → done \(",
        regex::escape(folder)
    ))
    .ok()?;
    log.iter()
        .filter(|l| re.is_match(lanes::text(l)))
        .filter_map(|l| lanes::stamp_at(l))
        .map(jiff::Timestamp::as_second)
        .max()
}

fn lane_lines(log: &[String], state: &str) -> Vec<Vec<String>> {
    lanes::split(log)
        .into_iter()
        .filter(|(k, _)| *k == state || LaneWorker::of_key(k).is_some_and(|b| b.row.1 == state))
        .map(|(_, lines)| lines)
        .collect()
}

fn waits_for_room(w: &World, state: &str) -> bool {
    w.standings.iter().any(|(file, s)| {
        let worker = file
            .strip_prefix("standing-")
            .and_then(|r| r.strip_suffix(".json"))
            .unwrap_or(&s.worker);
        let for_lane =
            worker == state || LaneWorker::of_key(worker).is_some_and(|b| b.row.1 == state);
        for_lane
            && s.stop.is_none()
            && (s.pid <= 0 || files::alive(s.pid))
            && s.waits.is_some_and(|wait| {
                matches!(
                    wait.why,
                    WaitWhy::Off
                        | WaitWhy::RestingKey
                        | WaitWhy::PoolEmpty
                        | WaitWhy::CreditUsedUp
                        | WaitWhy::WeekFull
                        | WaitWhy::Gate
                        | WaitWhy::PinnedOff
                        | WaitWhy::Room
                )
            })
    })
}

pub fn started(log: &[String], state: &str) -> Option<(String, i64)> {
    let last = |lines: &Vec<String>| {
        lines
            .iter()
            .rev()
            .find(|l| lanes::text(l).starts_with("start: "))
            .and_then(|l| {
                Some((
                    lanes::start_item(lanes::text(l)),
                    lanes::stamp_at(l)?.as_second(),
                ))
            })
    };
    lane_lines(log, state)
        .iter()
        .filter_map(last)
        .max_by_key(|(_, at)| *at)
}

fn head<'a>(w: &'a World, id: &str, seen: &mut HashSet<String>) -> Option<&'a Entry> {
    if !seen.insert(id.to_string()) {
        return None;
    }
    let e = w.live.iter().find(|e| e.item.id == id)?;
    let unmet = w.unmet(&e.item.needs);
    if unmet.is_empty() {
        return Some(e);
    }
    unmet
        .iter()
        .find_map(|n| head(w, parts::need_of(n).0, seen))
}

fn hold(w: &World, folder: &str, state: &str) -> Option<String> {
    let h = &w.holds;
    if h.stop.is_some() {
        Some("the Stop".into())
    } else if h.pause.is_some() || h.lanes.contains_key(state) {
        Some("paused".into())
    } else if h.stops.contains_key(state) {
        Some("stops after its item".into())
    } else if h.off.iter().any(|o| o == folder) {
        Some("switched off".into())
    } else if waits_for_room(w, state) {
        Some("waits for quota room".into())
    } else {
        w.waits.get(folder).cloned()
    }
}

pub struct Look<'a> {
    pub folder: &'static str,
    pub state: &'static str,
    pub queued: usize,
    pub ready: usize,
    pub idle: Option<i64>,
    pub head: Option<(&'a Entry, usize)>,
    pub hold: Option<String>,
    pub building: Option<(String, i64)>,
}

fn blocking<'a>(w: &'a World, folder: &str) -> Option<(&'a Entry, usize)> {
    let mut count: Vec<(&Entry, usize)> = vec![];
    for e in w
        .live
        .iter()
        .filter(|e| e.folder == folder && e.place == Place::Queued)
    {
        let heads: HashSet<&str> = w
            .unmet(&e.item.needs)
            .iter()
            .filter_map(|n| head(w, parts::need_of(n).0, &mut HashSet::new()))
            .map(|h| h.item.id.as_str())
            .collect();
        for id in heads {
            match count.iter_mut().find(|(h, _)| h.item.id == id) {
                Some(c) => c.1 += 1,
                None => count.extend(w.live.iter().find(|h| h.item.id == id).map(|h| (h, 1))),
            }
        }
    }
    count
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.item.id.cmp(&a.0.item.id)))
}

pub fn looks(w: &World, now: i64) -> Vec<Look<'_>> {
    items::lanes()
        .map(|(folder, state)| {
            let queued: Vec<&Entry> = w
                .live
                .iter()
                .filter(|e| e.folder == folder && e.place == Place::Queued)
                .collect();
            let ready = queued
                .iter()
                .filter(|e| w.unmet(&e.item.needs).is_empty())
                .count();
            let done = last_done(&w.log, folder);
            let building = started(&w.log, state).filter(|(_, at)| done.is_none_or(|d| *at >= d));
            let head = if !queued.is_empty() && ready == 0 {
                blocking(w, folder)
            } else {
                None
            };
            Look {
                folder,
                state,
                queued: queued.len(),
                ready,
                idle: done.map(|d| now - d),
                head,
                hold: hold(w, folder, state),
                building,
            }
        })
        .collect()
}

fn lane_flag(l: &Look, why: String) -> Flag {
    Flag {
        state: l.state.to_string(),
        title: "the lane".into(),
        why,
    }
}

pub fn flags(looks: &[Look]) -> Vec<Flag> {
    let mut out = vec![];
    for l in looks {
        if l.queued > 0 && l.ready == 0 {
            let head = match l.head {
                Some((h, _)) => {
                    let place = if h.place == Place::Queued {
                        String::new()
                    } else {
                        format!(", {}", h.place.word())
                    };
                    format!("the head is {} {}{place}", h.folder, h.item.id)
                }
                None => "no head (a need loop?)".into(),
            };
            out.push(lane_flag(
                l,
                format!("{} queued, none can build; {head}", l.queued),
            ));
        } else if l.ready > 0
            && l.idle.is_some_and(|i| i >= IDLE)
            && l.building.is_none()
            && l.hold.is_none()
        {
            out.push(lane_flag(
                l,
                "finished nothing in 3 h while ready items wait, and no hold names why".into(),
            ));
        }
    }
    out
}

fn span(secs: i64) -> String {
    hours_minutes(secs.to_f64().unwrap_or_default() / 60.0)
}

pub fn lines(looks: &[Look]) -> Vec<String> {
    let mut out = vec![];
    for l in looks
        .iter()
        .filter(|l| l.ready > 0 && l.idle.is_some_and(|i| i >= IDLE))
    {
        let tail = match (&l.building, &l.hold) {
            (Some((title, at)), _) => format!("; builds {} since {}", dots_off(title), clock(*at)),
            (None, Some(why)) => format!("; held: {why}"),
            (None, None) => continue,
        };
        out.push(format!(
            "{}: finished nothing for {}, {} ready items wait{tail}",
            l.folder,
            span(l.idle.unwrap_or(0)),
            l.ready
        ));
    }
    let each: Vec<String> = looks
        .iter()
        .map(|l| format!("{} {}", l.folder, l.idle.map_or("unknown".into(), span)))
        .collect();
    out.push(format!("idle: {}", each.join(", ")));
    out
}

fn clock(at: i64) -> String {
    jiff::Timestamp::from_second(at).map_or(String::new(), |t| {
        t.to_zoned(jiff::tz::TimeZone::system())
            .strftime("%H:%M")
            .to_string()
    })
}
