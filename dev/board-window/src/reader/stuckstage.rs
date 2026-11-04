// The stage of an item in flight that is stuck, and what the card says of it (the read in Rust, part 7): the rule is hang.rs's;
// here are the signs of life of the lane (its sessions' newest steps), the stage the ship or the build is in, and the words
// the watchdog's state gives. Twin of devboard/hooks/reader/stuckstage.ts, which /progress still uses.
use super::flight::Ctx;
use super::hang::{self, Step};
use super::lanes::stamp_at;
use super::shipping::{Ship, StageState};
use super::stages::{Stage, StageName};
use jiff::Timestamp;
use std::collections::HashMap;

/// This lane's runner sessions' newest step, by label (build, fix, rebase, triage): a build that reviews its diff, a new step
/// every minute, is no hang, though its lane writes no line
pub(super) fn steps(c: &Ctx) -> HashMap<String, Option<Timestamp>> {
    let mut by: HashMap<String, Option<Timestamp>> = HashMap::new();
    for s in c.with.sessions.runner.iter().filter(|s| s.lane == c.row.own) {
        let at = by.get(&s.label).copied().flatten();
        by.insert(s.label.clone(), hang::newest(at, hang::last_step(&s.step, c.now)));
    }
    by
}

/// What the watchdog does about a stuck stage
pub(super) fn watchdog_words(c: &Ctx) -> &'static str {
    match c.with.watchdog {
        Err(_) => "the watchdog is not known",
        Ok(false) => "the watchdog is not running",
        Ok(true) if hang::gave_up(c.with.log, c.row.dog) => "the watchdog gave up",
        Ok(true) => "the watchdog is on it",
    }
}

/// The stage that is stuck now, if one is: its name, how long it ran awake and its usual minutes
pub(super) fn stuck_ship(c: &Ctx, u: &hang::Usual, ship: &Ship) -> Option<(StageName, f64, f64)> {
    let r = hang::ship_stage(c.lines, hang::since(c.now, ship.secs?), u)?;
    let life = hang::newest(hang::last_at(c.lines), r.session.and_then(|s| steps(c).get(s).copied().flatten()));
    if hang::waits(&r, c.held, c.theirs, c.cargo) || !hang::stuck(c.now, r.since, life, r.usual, &c.asleep) {
        return None;
    }
    let name = match r.step {
        Step::Check | Step::Tests => StageName::Check, // the changed files' tests are part of the Check
        Step::Push => StageName::Push,
        Step::Release => StageName::Release,
    };
    Some((name, hang::awake(r.since, c.now, &c.asleep), r.usual))
}

/// The Build is stuck: it began at the last "start:" line, past its usual time with no sign of life
pub(super) fn stuck_build(c: &Ctx, expected: f64) -> Option<(StageName, f64, f64)> {
    let since = stamp_at(c.lines.iter().rfind(|l| l.contains(" start: "))?).filter(|_| !c.held)?;
    let life = hang::newest(hang::last_at(c.lines), steps(c).get("build").copied().flatten());
    hang::stuck(c.now, since, life, expected, &c.asleep).then(|| (StageName::Build, hang::awake(since, c.now, &c.asleep), expected))
}

/// Marks the stuck stage (the first of its name that is not done)
pub(super) fn mark(c: &Ctx, stages: &mut [Stage], stuck: Option<(StageName, f64, f64)>) {
    let Some((name, ran, usual)) = stuck else { return };
    if let Some(s) = stages.iter_mut().find(|s| s.name == name && s.state != StageState::Done) {
        *s = s.clone().stuck(ran, usual, watchdog_words(c));
    }
}
