//! `prw install --switch`: prw takes over from the old app, once. The old LaunchAgent is booted out and its plist
//! removed, the old tmux server ends once none of its sessions works, the release's skills go over the old copies
//! (your edits stay), the hook and the permission rules in Claude's settings name prw, and what you set per PR comes
//! into pr-watch.db (`carry`); only history starts empty. The old state, logs and records stay where they are: going
//! back to the old release finds them. Each step acts on what the old app left and nothing else, so a second run
//! changes nothing, and prw serve's first start runs it for you. The release that ran it and its time are kept in the
//! `memory` table (`switch-version`, `switch-time`) for the clean-up that follows the first update (`old_files`).
mod agent;
mod carry;
mod old_files;
mod tmux;

pub use old_files::{on_listen, run as old_files};

use prw_core::here::Here;
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::{clock, log, memory};
use prw_install::{hook, merge, release, rules};

const VERSION: &str = "switch-version";
const TIME: &str = "switch-time";
const CARRIED: &str = "switch-carry";
/// What became of the old tmux server: `waiting` for a session at work, `ended`.
const TMUX: &str = "switch-tmux";

/// The old app's files where it ran: its watcher's log or its LaunchAgent. Nothing outside the state folder is
/// touched without one of them (a sandbox or a fresh install has none).
fn old_app(state_dir: &StateDir) -> bool {
    state_dir.join("actions.log").is_file()
        || agent::plist(state_dir).is_some_and(|plist| plist.is_file())
}

/// The release's skills over the installed copies, as an update merges them.
fn skills(state_dir: &StateDir, dry: bool) -> Vec<String> {
    if dry {
        return vec!["skills: would be merged with the release's".into()];
    }
    let merged = release::folder().and_then(|folder| merge::update(state_dir, &folder));
    match merged {
        Ok(done) if done.clashes.is_empty() => vec![format!("skills: {} files taken from the release", done.merged)],
        Ok(done) => done
            .clashes
            .iter()
            .map(|clash| format!("skills: {}/{} was changed by you and by the release: yours is used, the release's waits beside it as .new", clash.skill, clash.file))
            .collect(),
        Err(why) => vec![format!("skills: not merged: {why}")],
    }
}

/// The old hook and rules in Claude's settings, in prw's words.
fn claude(state_dir: &StateDir, dry: bool) -> Vec<String> {
    let hook = if hook::on() {
        match hook::change(state_dir, false, dry) {
            Ok(done) => format!("waiting-PRs hook: {}", done.status),
            Err(why) => format!("the waiting-PRs hook was not changed: {why}"),
        }
    } else {
        "waiting-PRs hook: absent".into()
    };
    let rules = match rules::switch(state_dir, dry) {
        Ok(0) => "permission rules: none of the old ones".into(),
        Ok(count) => format!("permission rules: {count} old ones replaced by prw's"),
        Err(why) => format!("the permission rules were not changed: {why}"),
    };
    vec![hook, rules]
}

/// Keep `value` for `key` unless it is there already: the first run's word stays.
fn first(
    conn: &mut prw_core::store::Connection,
    key: &str,
    value: &str,
    now: i64,
) -> Result<(), String> {
    match memory::get(conn, key).map_err(|why| why.line)? {
        Some(_) => Ok(()),
        None => memory::set(conn, key, value, now).map_err(|why| why.line),
    }
}

/// The steps of the switch, one line each. `dry` writes and ends nothing. Err is why it could not start.
pub fn run(state_dir: &StateDir, registry: &Registry, dry: bool) -> Result<Vec<String>, String> {
    let old = old_app(state_dir);
    let mut lines = Vec::new();
    let mut conn = None;
    if !dry {
        conn = Some(carry::open(state_dir)?);
    }
    let now = clock::now();
    if old {
        lines.push(agent::retire(state_dir, dry));
        let step = tmux::end(dry);
        lines.push(step.line);
        if let (Some(conn), Some(state)) = (conn.as_mut(), step.state) {
            memory::set(conn, TMUX, state, now).map_err(|why| why.line)?;
        }
    }
    lines.extend(skills(state_dir, dry));
    lines.extend(claude(state_dir, dry));
    let plan = carry::plan(state_dir);
    match conn.as_mut() {
        None => lines.push(format!("carry-over: would copy {}", plan.words())),
        Some(conn)
            if memory::get(conn, CARRIED)
                .map_err(|why| why.line)?
                .is_some() =>
        {
            lines.push("carry-over: done before".into());
        }
        Some(conn) => {
            plan.apply(registry, conn, now)?;
            memory::set(conn, CARRIED, &clock::stamp(now), now).map_err(|why| why.line)?;
            lines.push(format!("carry-over: {}", plan.words()));
        }
    }
    if let Some(conn) = conn.as_mut() {
        first(conn, VERSION, &Here::running_version(), now)?;
        first(conn, TIME, &clock::stamp(now), now)?;
    }
    lines
        .iter()
        .for_each(|line| log::action(&format!("switch: {line}")));
    Ok(lines)
}

/// What prw serve does at its start: the whole switch when none was made yet. After it, only what a back-out may
/// have brought back: the old LaunchAgent (the old release's Install writes it again) and the old tmux server while a
/// session of it was at work. Never stops the start: what it could not do is in the actions log.
pub fn on_start(state_dir: &StateDir, registry: &Registry) {
    let Ok(mut conn) = carry::open(state_dir) else {
        return;
    };
    if memory::get(&conn, TIME).ok().flatten().is_none() {
        drop(conn);
        if let Err(why) = run(state_dir, registry, false) {
            log::action(&format!("switch: not made: {why}"));
        }
        return;
    }
    if !old_app(state_dir) {
        return;
    }
    if agent::plist(state_dir).is_some_and(|plist| plist.is_file()) {
        log::action(&format!("switch: {}", agent::retire(state_dir, false)));
    }
    if memory::get(&conn, TMUX).ok().flatten().as_deref() == Some("waiting") {
        let step = tmux::end(false);
        log::action(&format!("switch: {}", step.line));
        if let Some(state) = step.state {
            let _ = memory::set(&mut conn, TMUX, state, clock::now());
        }
    }
}
