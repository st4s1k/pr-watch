//! The first update after the switch deletes the old app's files, once (`names` lists them). The switch leaves them
//! where they are, so going back to the old release works; the first start of a newer prw deletes them. The `memory`
//! rows decide: `switch-version` says the switch was made (and so that what you set per PR was copied), the running
//! version must be newer than it, and `old-files-deleted` says the clean-up is done. `prw install --old-files` is the
//! same step by hand. The old Claude-settings copies in `backups/` are a separate rule: one goes once it is 7 days old,
//! checked at every start.
mod names;
mod remove;
mod worktrees;

use std::fs;
use std::path::Path;

use prw_core::here::Here;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, home, log, memory, version};

use self::names::{KINDS, SKILLS_PATH};
use self::remove::Tally;
use crate::claude::Claude;
use crate::switch::{TMUX, VERSION};
use crate::{agent, carry, tmux};

/// Kept with the version that deleted the files and the time.
const DONE: &str = "old-files-deleted";

fn read(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    memory::get(conn, key).map_err(|why| why.line)
}

/// True when this start is the first one after the switch: the switch was made by an older release and the
/// clean-up has not run.
fn due(conn: &Connection) -> bool {
    let switched = read(conn, VERSION).ok().flatten();
    let done = read(conn, DONE).ok().flatten();
    switched.is_some_and(|was| version::newer(&Here::running_version(), &was)) && done.is_none()
}

/// What `prw serve` does once it listens: the backups a week old go at every start; the rest of the clean-up, when
/// this start is the first after the switch. Never stops
/// the server: what it could not do is in the actions log.
pub fn on_listen(state_dir: &StateDir) {
    let due_now = carry::open(state_dir).is_ok_and(|conn| due(&conn));
    if !due_now {
        clear_backups(state_dir, false);
        return;
    }
    match run(state_dir, false) {
        Ok(_) => {}
        Err(why) => log::action(&format!("old files: not deleted: {why}")),
    }
}

/// The state folder must be a folder of prw's own: never your home folder, never the root.
fn refuse_wide(state_dir: &StateDir) -> Result<(), String> {
    let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    };
    if state_dir.parent().is_none() || home::user_dir().is_some_and(|dir| same(state_dir, &dir)) {
        return Err(format!(
            "{} is the home folder or the root, not prw's state folder: nothing is deleted",
            state_dir.display()
        ));
    }
    Ok(())
}

/// A Claude-settings copy in `backups/` is kept this long, then deleted.
const KEPT_SECS: i64 = 7 * 24 * 3600;

/// The Claude-settings copies in `backups/` that are a week old or older at `now`.
fn old_backups(state_dir: &StateDir, now: i64) -> Vec<std::path::PathBuf> {
    let mut found: Vec<_> = fs::read_dir(state_dir.join("backups"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry
                .metadata()
                .ok()
                .filter(|meta| meta.is_file())
                .and_then(|meta| meta.modified().ok())
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .is_some_and(|age| now - age.as_secs() as i64 >= KEPT_SECS)
        })
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

/// Delete the backups a week old, naming each in the log. `dry` deletes nothing and lists them. One line each.
fn clear_backups(state_dir: &StateDir, dry: bool) -> Vec<String> {
    let mut tally = Tally::default();
    let mut lines = Vec::new();
    for path in old_backups(state_dir, clock::now()) {
        if dry {
            lines.push(format!("old backup: {}", path.display()));
        } else if remove::file(&path, &mut tally) {
            tally.deleted += 1;
            log::action(&format!("old files: old backup {} deleted", path.display()));
        }
    }
    if !dry {
        said("old backups", &tally);
        lines.push(format!("old backups: {}", tally.words()));
    }
    lines
}

/// One line of the log per kind that had something to delete.
fn said(label: &str, tally: &Tally) {
    if tally.deleted > 0 {
        log::action(&format!("old files: {label}: {}", tally.words()));
    }
    for (path, why) in &tally.failed {
        log::action(&format!(
            "old files: {} was not deleted: {why}",
            path.display()
        ));
    }
}

/// The steps, one line each. `dry` deletes nothing and lists what would go. Err is why it did not start.
pub fn run(state_dir: &StateDir, dry: bool) -> Result<Vec<String>, String> {
    refuse_wide(state_dir)?;
    if !state_dir.db().is_file() {
        return Ok(vec![
            "no switch was made here, so there are no old app's files".into(),
        ]);
    }
    let mut conn = carry::open(state_dir)?;
    if read(&conn, VERSION)?.is_none() {
        return Ok(vec![
            "no switch was made here, so there are no old app's files".into(),
        ]);
    }
    let mut lines = Vec::new();

    for kind in &KINDS {
        let (tally, listed) = remove::kind(state_dir, kind.names, dry);
        if dry {
            lines.push(format!("{}: {}", kind.label, listed.join(", ")));
        } else {
            said(kind.label, &tally);
            lines.push(format!("{}: {}", kind.label, tally.words()));
        }
    }

    let (tally, listed) = remove::kind(state_dir, &[SKILLS_PATH], dry);
    if dry {
        lines.push(format!("skills path: {}", listed.join(", ")));
    } else {
        said("skills path", &tally);
        lines.push(format!("skills path: {}", tally.words()));
    }

    lines.extend(clear_backups(state_dir, dry));

    let (tally, kept) = worktrees::remove(state_dir, dry);
    if !dry {
        said("worktrees", &tally);
        lines.push(format!("worktrees: {}", tally.words()));
    }
    for line in kept {
        log::action(&format!("old files: {line}"));
        lines.push(line);
    }

    // what a back-out brings again: the LaunchAgent, the old tmux server, the old rules in Claude's settings
    if agent::plist(state_dir).is_some_and(|plist| plist.is_file()) {
        lines.push(agent::retire(state_dir, dry));
    }
    let step = tmux::end(dry);
    lines.push(step.line);
    if let (false, Some(state)) = (dry, step.state) {
        memory::set(&mut conn, TMUX, state, clock::now()).map_err(|why| why.line)?;
    }
    lines.extend(Claude::new(state_dir).lines(dry));

    if !dry {
        let now = clock::now();
        memory::set(
            &mut conn,
            DONE,
            &format!("{} {}", Here::running_version(), clock::stamp(now)),
            now,
        )
        .map_err(|why| why.line)?;
    }
    Ok(lines)
}
