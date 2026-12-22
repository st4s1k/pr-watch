use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use chrono::DateTime;
use prw_types::clock;
use reqwest::header::{HeaderMap, DATE, RETRY_AFTER};

const MIN_WAIT_SECS: i64 = 60;
const MAX_WAIT_SECS: i64 = 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Resource {
    Graphql,
    Rest,
}

#[derive(Clone, Copy)]
enum PauseKind {
    Primary,
    Secondary,
}

#[derive(Clone)]
struct Entry {
    until: Instant,
    until_wall: i64,
    kind: PauseKind,
}

impl Entry {
    fn why(&self) -> String {
        let until = clock::stamp(self.until_wall);
        match self.kind {
            PauseKind::Primary => format!("GitHub's rate limit is used up until {until}"),
            PauseKind::Secondary => format!("GitHub asks for a pause until {until}"),
        }
    }

    fn left(&self, now_instant: Instant, now_wall: i64) -> Option<u64> {
        if self.until <= now_instant || self.until_wall < now_wall {
            return None;
        }
        let awake = self.until.duration_since(now_instant).as_secs();
        Some(awake.min(self.until_wall.abs_diff(now_wall)))
    }
}

pub(super) struct Paused {
    pub why: String,
    pub left: u64,
}

#[derive(Default)]
pub(super) struct Pause {
    entries: Mutex<HashMap<(String, Resource), Entry>>,
}

impl Pause {
    fn lock(&self) -> MutexGuard<'_, HashMap<(String, Resource), Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn check(
        &self,
        host: &str,
        resource: Resource,
        now_instant: Instant,
        now_wall: i64,
    ) -> Option<Paused> {
        let key = (host.to_string(), resource);
        let mut entries = self.lock();
        let entry = entries.get(&key)?;
        if let Some(left) = entry.left(now_instant, now_wall) {
            Some(Paused {
                why: entry.why(),
                left,
            })
        } else {
            entries.remove(&key);
            None
        }
    }

    pub(super) fn record(
        &self,
        host: &str,
        resource: Resource,
        headers: &HeaderMap,
        body: &str,
        now_instant: Instant,
        now_wall: i64,
    ) -> Option<String> {
        if let Some(wait) = parse_retry_after(headers, now_wall) {
            return Some(self.set_both(host, PauseKind::Secondary, wait, now_instant, now_wall));
        }
        if let Some((target, wait)) = parse_primary(headers, resource, now_wall) {
            return Some(self.set_one(
                host,
                target,
                PauseKind::Primary,
                wait,
                now_instant,
                now_wall,
            ));
        }
        if body.to_lowercase().contains("secondary rate limit") {
            return Some(self.set_both(
                host,
                PauseKind::Secondary,
                MIN_WAIT_SECS,
                now_instant,
                now_wall,
            ));
        }
        None
    }

    fn set_one(
        &self,
        host: &str,
        resource: Resource,
        kind: PauseKind,
        wait: i64,
        now_instant: Instant,
        now_wall: i64,
    ) -> String {
        let entry = make_entry(kind, wait, now_instant, now_wall);
        let why = entry.why();
        self.lock().insert((host.to_string(), resource), entry);
        why
    }

    fn set_both(
        &self,
        host: &str,
        kind: PauseKind,
        wait: i64,
        now_instant: Instant,
        now_wall: i64,
    ) -> String {
        let entry = make_entry(kind, wait, now_instant, now_wall);
        let why = entry.why();
        let mut entries = self.lock();
        entries.insert((host.to_string(), Resource::Graphql), entry.clone());
        entries.insert((host.to_string(), Resource::Rest), entry);
        why
    }
}

fn make_entry(kind: PauseKind, wait: i64, now_instant: Instant, now_wall: i64) -> Entry {
    let wait_u64 = u64::try_from(wait).unwrap_or(u64::try_from(MIN_WAIT_SECS).unwrap_or(60));
    Entry {
        until: now_instant + Duration::from_secs(wait_u64),
        until_wall: now_wall + wait,
        kind,
    }
}

fn clamp_wait(wait: i64) -> i64 {
    if wait <= 0 {
        MIN_WAIT_SECS
    } else {
        wait.min(MAX_WAIT_SECS)
    }
}

fn header_date(headers: &HeaderMap) -> Option<i64> {
    let raw = headers.get(DATE)?.to_str().ok()?.trim();
    DateTime::parse_from_rfc2822(raw)
        .ok()
        .map(|at| at.timestamp())
}

fn parse_retry_after(headers: &HeaderMap, now_wall: i64) -> Option<i64> {
    let raw = headers.get(RETRY_AFTER)?;
    let value = raw.to_str().ok().map(str::trim).unwrap_or_default();
    let wait = value
        .parse::<i64>()
        .ok()
        .or_else(|| {
            let target = DateTime::parse_from_rfc2822(value).ok()?.timestamp();
            let base = header_date(headers).unwrap_or(now_wall);
            Some(target - base)
        })
        .unwrap_or(MIN_WAIT_SECS);
    Some(clamp_wait(wait))
}

fn parse_primary(
    headers: &HeaderMap,
    fallback: Resource,
    now_wall: i64,
) -> Option<(Resource, i64)> {
    let remaining = headers.get("x-ratelimit-remaining")?.to_str().ok()?.trim();
    if remaining != "0" {
        return None;
    }
    let reset_header = headers.get("x-ratelimit-reset")?;
    let wait = reset_header
        .to_str()
        .ok()
        .and_then(|value| value.trim().parse::<i64>().ok())
        .map_or(MIN_WAIT_SECS, |reset| {
            let base = header_date(headers).unwrap_or(now_wall);
            reset - base
        });
    let resource = match headers
        .get("x-ratelimit-resource")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
    {
        Some(name) if name.eq_ignore_ascii_case("graphql") => Resource::Graphql,
        Some(name) if !name.is_empty() => Resource::Rest,
        _ => fallback,
    };
    Some((resource, clamp_wait(wait)))
}
