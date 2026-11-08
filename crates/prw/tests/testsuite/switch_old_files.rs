//! The first update after the switch deletes the old app's files, once. `prw` runs as a program in a temp HOME with a
//! fake launchctl, a fake tmux and real git on a temp bare remote. The switch release (v1.9.0) deletes nothing; the
//! first start of a newer one (v1.10.0) deletes the old app's names, its worktrees that hold no work, its old
//! backups, and what a back-out brought again; a second start and a still newer one change nothing. The test keeps
//! its own copy of the list of names.
use crate::common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

use common::gitworld::git;
use common::server::Server;
use common::switchworld::{old_settings, write, Old, LABEL};
use testkit::git_remote;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
/// 2026-10-20T10:00:00Z, when the switch was made; the update that follows is five days later.
const SWITCHED: &str = "2026-10-20T10:00:00Z";
const UPDATED: &str = "2026-10-25T10:00:00Z";
const SWITCHED_SECS: u64 = 1_792_490_400;
const DAY: u64 = 86_400;

/// (the name as the item lists it, a file or folder that matches it). 93 names, in the item's five kinds.
type Names = &'static [(&'static str, &'static str)];

const LOGS: Names = &[
    ("actions.log", "actions.log"),
    ("events.log", "events.log"),
    ("settings.log", "settings.log"),
    ("state-machine.log", "state-machine.log"),
    ("sessions.log", "sessions.log"),
    ("rebase-now.log", "rebase-now.log"),
    ("errors.log", "errors.log"),
    ("errors.log.1", "errors.log.1"),
    ("errors-history.log", "errors-history.log"),
    ("errors-history.log.1", "errors-history.log.1"),
    ("archive/", "archive/"),
];
const OUTPUT: Names = &[
    ("dashboard.out", "dashboard.out"),
    ("pr-watchd.out", "pr-watchd.out"),
    ("watcher-stuck-*.txt", "watcher-stuck-9.txt"),
];
const JSON: Names = &[
    ("at-once.json", "at-once.json"),
    ("review-count.json", "review-count.json"),
    (".reported.json", ".reported.json"),
    ("after.json", "after.json"),
    ("waits.json", "waits.json"),
    ("answerclock.json", "answerclock.json"),
    ("authors.json", "authors.json"),
    ("autofix.json", "autofix.json"),
    ("branchhold.json", "branchhold.json"),
    ("check-steps.json", "check-steps.json"),
    ("checksessions.json", "checksessions.json"),
    ("conflictsessions.json", "conflictsessions.json"),
    ("claimwait.json", "claimwait.json"),
    ("session-now.json", "session-now.json"),
    ("devstarts.json", "devstarts.json"),
    ("clashes.json", "clashes.json"),
    ("dashboard-cards.json", "dashboard-cards.json"),
    ("fixmove-seen.json", "fixmove-seen.json"),
    ("fixmove-told.json", "fixmove-told.json"),
    ("fixpush.json", "fixpush.json"),
    ("health.json", "health.json"),
    ("heard.json", "heard.json"),
    ("locks-left.json", "locks-left.json"),
    ("main-ci.json", "main-ci.json"),
    ("needsyou.json", "needsyou.json"),
    ("oldstate.json", "oldstate.json"),
    ("paused.json", "paused.json"),
    ("refs.json", "refs.json"),
    ("sessionnames.json", "sessionnames.json"),
    ("settle.json", "settle.json"),
    ("skill-clashes.json", "skill-clashes.json"),
    ("talk.json", "talk.json"),
    ("tell.json", "tell.json"),
    ("tell-unknown.json", "tell-unknown.json"),
    ("ticketroots.json", "ticketroots.json"),
    ("ticketsessions.json", "ticketsessions.json"),
    ("update.json", "update.json"),
    ("watch-owner.json", "watch-owner.json"),
];
const RECORDS: Names = &[
    ("background/", "background/"),
    ("review/", "review/"),
    ("runs/", "runs/"),
    ("jobs/", "jobs/old-copy.txt"),
    ("app-old/", "app-old/"),
    ("launch-settings/", "launch-settings/"),
    ("sessionmodes/", "sessionmodes/"),
    ("devgrants/", "devgrants/"),
    ("claims/", "claims/"),
    ("self-review/", "self-review/"),
    ("gh-etags/", "gh-etags/"),
    ("states/", "states/"),
    ("macwait/", "macwait/fix-1"),
    ("machold/", "machold/"),
    ("myprs/", "myprs/"),
    ("merged/", "merged/"),
    ("automerge/", "automerge/"),
    ("rebase/", "rebase/"),
    ("conflicts/", "conflicts/"),
    ("failing-checks/", "failing-checks/"),
    ("handed/", "handed/"),
    ("reviewask/", "reviewask/"),
    ("team-comments/", "team-comments/"),
    ("usage/", "usage/"),
    ("tickets/", "tickets/"),
    ("chats/", "chats/old.json"),
    ("newticket/", "newticket/"),
    ("channels/", "channels/"),
    ("refs-reads/", "refs-reads/"),
    ("sessions/*.offsets", "sessions/abc.offsets"),
    ("pulse/", "pulse/"),
];
const MARKS: Names = &[
    ("*.lock", "orders.json.lock"),
    ("*.broken", "talk.json.broken"),
    (".pr-watchd.*", ".pr-watchd.pid"),
    (".dashboard-pids", ".dashboard-pids"),
    ("config.dry-run.json", "config.dry-run.json"),
    (".dashboard.json", ".dashboard.json"),
    (".release-etag", ".release-etag"),
    (".update-*", ".update-lock"),
    (".scripts-gone", ".scripts-gone"),
    (".icon-poke", ".icon-poke"),
];
const KINDS: [(&str, Names); 5] = [
    ("logs and archives", LOGS),
    ("program output", OUTPUT),
    ("JSON state", JSON),
    ("record folders", RECORDS),
    ("marks and locks", MARKS),
];
/// prw's own table names this one, so it stays although the item's list has it (`paths::ENTRIES`: refs.json).
const PRW_OWN: &str = "refs.json";

/// What stays: yours, and prw's. (path, text)
const STAYS: [(&str, &str); 16] = [
    ("config.json.bak", "{\"me\": \"before\"}\n"),
    ("instructions/review.md", "my words\n"),
    ("presets.json", "{}\n"),
    ("ui.json", "{\"look\": \"dark\"}\n"),
    ("phone.json", "{}\n"),
    ("exports/prs.csv", "a,b\n"),
    ("support/bundle.zip", "zip\n"),
    ("docker/config.json", "{}\n"),
    ("docker-bin/docker", "#!/bin/sh\n"),
    ("skills/pr-fix/SKILL.md", "pr-fix, edited by me\n"),
    ("skills-base/pr-fix/SKILL.md", "pr-fix as it was\n"),
    ("skill-edits/20261001/note.md", "a kept edit\n"),
    ("hosts/v1.9.0/host", "host\n"),
    ("sessions/notes.txt", "notes\n"),
    ("macwait/777.json", "{}\n"),
    ("refs.json", "{\"orders\": \"abc\"}\n"),
];

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn plant(old: &Old, planted: &str) {
    if planted.ends_with('/') {
        write(&old.state(&format!("{planted}inner/file.txt")), "old\n");
    } else {
        write(&old.state(planted), "{}\n");
    }
}

fn every_name() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    KINDS.iter().flat_map(|(kind, names)| {
        names
            .iter()
            .map(move |(name, planted)| (*kind, *name, *planted))
    })
}

fn plant_all(old: &Old) {
    assert_eq!(every_name().count(), 93, "the item lists 93 names");
    for (_, _, planted) in every_name() {
        plant(old, planted);
    }
    // a link inside a folder is removed, never followed
    let outside = old.s.root().join("outside");
    write(&outside.join("keep.txt"), "not the old app's\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, old.state("background/link")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, old.state("jobs/a-job")).unwrap();
    for (path, text) in STAYS {
        write(&old.state(path), text);
    }
    write(&old.home(".config/jira/token"), "secret\n");
    write(&old.home(".config/jira/own-comments"), "10001\n");
    // the path of the old copy of PR Watch that the skills' helpers used
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        old.s.root().join("PR Watch.app"),
        old.state("skills/.pr-watch"),
    )
    .unwrap();
}

fn set_time(path: &Path, secs: u64) {
    let file = fs::File::open(path).unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

/// One old and one new Claude-settings backup, by the day they were made against the switch: 3 days old at the switch, 8 at the update.
fn backups(old: &Old) {
    write(&old.state("backups/claude-settings-old.json"), "{}\n");
    write(&old.state("backups/claude-settings-new.json"), "{}\n");
    set_time(
        &old.state("backups/claude-settings-old.json"),
        SWITCHED_SECS - 3 * DAY,
    );
    set_time(
        &old.state("backups/claude-settings-new.json"),
        SWITCHED_SECS + DAY,
    );
}

/// A clone in `checkouts/` and three worktrees of it: clean, with a change, with a commit no remote has.
fn worktrees(old: &Old) -> PathBuf {
    let s = &old.s;
    let root = s.root();
    git(s, root, &["config", "--global", "user.name", "t"]);
    git(s, root, &["config", "--global", "user.email", "t@t"]);
    let remote = git_remote(root);
    let seed = root.join("seed");
    fs::create_dir_all(&seed).unwrap();
    git(s, &seed, &["init", "-q", "-b", "main"]);
    write(&seed.join("a.txt"), "one\n");
    git(s, &seed, &["add", "."]);
    git(s, &seed, &["commit", "-q", "-m", "one"]);
    git(s, &seed, &["push", "-q", &remote.to_string_lossy(), "main"]);
    let clone = old.state("checkouts/orders");
    fs::create_dir_all(clone.parent().unwrap()).unwrap();
    git(
        s,
        root,
        &[
            "clone",
            "-q",
            "-b",
            "main",
            &remote.to_string_lossy(),
            &clone.to_string_lossy(),
        ],
    );
    for (folder, branch) in [
        (".dev", "clean"),
        (".passes", "changed"),
        (".private", "unpushed"),
    ] {
        let at = old.state(&format!("checkouts/{folder}/{branch}"));
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        git(
            s,
            &clone,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                &at.to_string_lossy(),
                "origin/main",
            ],
        );
    }
    write(&old.state("checkouts/.passes/changed/a.txt"), "two\n");
    let unpushed = old.state("checkouts/.private/unpushed");
    write(&unpushed.join("b.txt"), "b\n");
    git(s, &unpushed, &["add", "."]);
    git(s, &unpushed, &["commit", "-q", "-m", "local only"]);
    clone
}

/// Every path under `dir`, links not followed.
fn listing(dir: &Path) -> BTreeSet<String> {
    fn walk(base: &Path, dir: &Path, into: &mut BTreeSet<String>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            into.insert(rel);
            if fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir()) {
                walk(base, &path, into);
            }
        }
    }
    let mut into = BTreeSet::new();
    walk(dir, dir, &mut into);
    into
}

/// The listing without what prw's own start writes.
fn old_and_yours(old: &Old) -> BTreeSet<String> {
    listing(&old.state(""))
        .into_iter()
        .filter(|rel| {
            !["logs", "pr-watch.db", "serve."]
                .iter()
                .any(|own| rel.starts_with(own))
        })
        .collect()
}

fn env_at<'a>(old: &'a Old, version: &'a str, now: &'a str) -> Vec<(&'a str, &'a str)> {
    let mut env = old.env();
    env.push(("PRW_VERSION", version));
    env.push(("PRW_NOW", now));
    env
}

/// Start `prw serve` and wait for it to listen and for the clean-up behind it, if one is to run.
fn serve(old: &Old, version: &str, now: &str, until_done: bool) {
    let env = env_at(old, version, now);
    // An earlier day's log moves to the archive before the server starts, so the daily step moves nothing and the
    // clean-up's lines stay in actions.log.
    assert_eq!(old.s.prw_with(&env, "", &["logs", "rotate"]).code, 0);
    let server = Server::start(&old.s, &env);
    let by = Instant::now();
    while until_done && old.memory("old-files-deleted").is_none() {
        assert!(
            by.elapsed() < Duration::from_secs(30),
            "the clean-up never finished"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // a clean-up that should not run has had its time to start
    std::thread::sleep(Duration::from_millis(600));
    server.stop();
}

/// Waits up to 30 s for `done`: a loaded machine runs the clean-up late.
fn wait_for(what: &str, done: impl Fn() -> bool) {
    let by = Instant::now();
    while !done() {
        assert!(
            by.elapsed() < Duration::from_secs(30),
            "{what}: never happened"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn old_files_lines(old: &Old) -> Vec<String> {
    fs::read_to_string(old.state("logs/actions.log"))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("old files:"))
        .map(String::from)
        .collect()
}

#[test]
fn the_first_update_after_the_switch_deletes_the_old_apps_files_once() {
    let old = Old::new(CONFIG);
    plant_all(&old);
    backups(&old);
    let clone = worktrees(&old);
    let config = fs::read(old.state("config.json")).unwrap();
    let bak = fs::read(old.state("config.json.bak")).unwrap();

    // the switch release deletes nothing
    let run = old.s.prw_with(
        &env_at(&old, "v1.9.0", SWITCHED),
        "",
        &["install", "--switch"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(old.memory("switch-version").as_deref(), Some("v1.9.0"));
    let before = old_and_yours(&old);
    serve(&old, "v1.9.0", SWITCHED, false);
    assert_eq!(
        old_and_yours(&old),
        before,
        "the switch release deletes nothing"
    );
    assert!(old.memory("old-files-deleted").is_none());
    assert!(old_files_lines(&old).is_empty());
    // the update starts on a later day: its daily step would move this day's log to the archive while the clean-up
    // writes to it, and the first lines would be in the archive, not in actions.log
    fs::remove_file(old.state("logs/actions.log")).unwrap();

    // a back-out brings the old LaunchAgent, a tmux server and the old rules in Claude's settings again
    old.launch_agent();
    old.tmux(&[("review-1", "❯ done")]);
    old.claude_settings(&old_settings());

    serve(&old, "v1.10.0", UPDATED, true);
    for (kind, name, planted) in every_name() {
        if name == PRW_OWN {
            assert!(exists(&old.state(planted)), "{name} is prw's own and stays");
        } else {
            let gone = planted.trim_end_matches('/');
            assert!(!exists(&old.state(gone)), "{kind}: {name} is still there");
        }
    }
    // a folder of the old app's goes whole, but prw's table names paths in three of them: only the old part goes
    assert!(!exists(&old.state("jobs")) && !exists(&old.state("chats")));
    assert!(!exists(&old.state("jobs/a-job")) && exists(&old.s.root().join("outside/keep.txt")));
    assert!(
        exists(&old.state("macwait/777.json")),
        "prw's own file in a folder of the old app's"
    );
    assert!(
        exists(&old.state("sessions/notes.txt")),
        "the folder stays: prw may use the name"
    );
    assert!(
        exists(&old.s.root().join("outside/keep.txt")),
        "a link is removed, not followed"
    );
    assert!(!exists(&old.state("skills/.pr-watch")));
    assert!(!exists(&old.state("backups/claude-settings-old.json")));
    assert!(exists(&old.state("backups/claude-settings-new.json")));

    // what stays
    for (path, _) in STAYS {
        assert!(exists(&old.state(path)), "{path} was deleted");
    }
    assert_eq!(fs::read(old.state("config.json")).unwrap(), config);
    assert_eq!(fs::read(old.state("config.json.bak")).unwrap(), bak);
    assert!(exists(&old.home(".config/jira/token")));
    assert!(exists(&old.home(".config/jira/own-comments")));
    assert!(exists(&clone.join("a.txt")), "the clone");
    assert!(exists(&old.state("pr-watch.db")));

    // the worktrees: the clean one is gone and the clone does not name it; the other two hold work
    assert!(!exists(&old.state("checkouts/.dev/clean")));
    assert!(exists(&old.state("checkouts/.passes/changed/a.txt")));
    assert!(exists(&old.state("checkouts/.private/unpushed/b.txt")));
    let listed = git(&old.s, &clone, &["worktree", "list"]);
    assert!(!listed.contains(".dev/clean"), "{listed}");
    assert!(
        listed.contains(".passes/changed") && listed.contains(".private/unpushed"),
        "{listed}"
    );

    // the back-out's leavings: the plist, the tmux server, the old rules
    assert!(!exists(
        &old.home(&format!("Library/LaunchAgents/{LABEL}.plist"))
    ));
    assert!(old
        .calls("launchctl.log")
        .iter()
        .any(|call| call[0] == "bootout"));
    assert!(old
        .calls("tmux.log")
        .iter()
        .any(|call| call.contains(&"kill-server".to_string())));
    let rules = old.settings()["permissions"]["allow"].to_string();
    assert!(!rules.contains("pr-watch-ctl.sh"), "{rules}");

    // the log: one line per kind, one per worktree kept
    let lines = old_files_lines(&old);
    for (kind, _) in KINDS {
        let found = lines
            .iter()
            .filter(|line| line.contains(&format!("old files: {kind}:")))
            .count();
        assert_eq!(found, 1, "{kind}: {lines:?}");
    }
    for kind in ["skills path", "old backups", "worktrees"] {
        let found = lines
            .iter()
            .filter(|line| line.contains(&format!("old files: {kind}:")))
            .count();
        assert_eq!(found, 1, "{kind}: {lines:?}");
    }
    let kept: Vec<_> = lines.iter().filter(|line| line.contains("kept")).collect();
    assert_eq!(kept.len(), 2, "{lines:?}");
    assert!(
        kept.iter().any(|line| line.contains("changed"))
            && kept.iter().any(|line| line.contains("unpushed"))
    );
    let version = old.memory("old-files-deleted").unwrap();
    assert!(version.starts_with("v1.10.0 "), "{version}");

    // a second start, and a still newer one, change nothing
    let after = old_and_yours(&old);
    serve(&old, "v1.10.0", UPDATED, false);
    serve(&old, "v1.11.0", UPDATED, false);
    assert_eq!(old_and_yours(&old), after);
    assert_eq!(old_files_lines(&old), lines);
    assert_eq!(old.memory("old-files-deleted").unwrap(), version);
}

#[test]
fn with_no_switch_nothing_is_deleted_and_a_dry_run_lists_and_changes_nothing() {
    let old = Old::new(CONFIG);
    plant_all(&old);
    backups(&old);
    let before = old_and_yours(&old);

    // no switch-version row: no old app to speak of
    let run = old.s.prw_with(
        &env_at(&old, "v1.10.0", UPDATED),
        "",
        &["install", "--old-files"],
    );
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert_eq!(old_and_yours(&old), before);
    let run = old.s.prw_with(
        &env_at(&old, "v1.10.0", UPDATED),
        "",
        &["install", "--old-files", "--dry-run"],
    );
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(!run.out.contains("waits.json"), "{}", run.out);
    assert_eq!(old_and_yours(&old), before);

    // the switch is made: a dry run names what would go and deletes nothing
    let run = old.s.prw_with(
        &env_at(&old, "v1.9.0", SWITCHED),
        "",
        &["install", "--switch"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let before = old_and_yours(&old);
    let run = old.s.prw_with(
        &env_at(&old, "v1.10.0", UPDATED),
        "",
        &["install", "--old-files", "--dry-run"],
    );
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    for (_, name, planted) in every_name().filter(|(_, name, _)| *name != PRW_OWN) {
        let named = if name.ends_with('/') { name } else { planted };
        assert!(
            run.out.contains(named),
            "{named} is not named:\n{}",
            run.out
        );
    }
    assert_eq!(old_and_yours(&old), before);
    assert!(old.memory("old-files-deleted").is_none());
}

#[test]
fn a_state_folder_that_is_the_home_folder_is_refused() {
    let old = Old::new(CONFIG);
    let home = old.home("");
    let run = old.s.prw_with(
        &env_at(&old, "v1.10.0", UPDATED),
        "",
        &[
            "install",
            "--old-files",
            "--state-dir",
            &home.to_string_lossy(),
        ],
    );
    assert_ne!(run.code, 0, "{}", run.out);
    assert!(run.err.contains("home folder"), "{}{}", run.out, run.err);
}

/// Two Claude-settings backups, 6 and 8 days before `UPDATED`.
fn week_backups(old: &Old) {
    let now = SWITCHED_SECS + 5 * DAY;
    write(&old.state("backups/claude-settings-6d.json"), "{}\n");
    write(&old.state("backups/claude-settings-8d.json"), "{}\n");
    set_time(&old.state("backups/claude-settings-6d.json"), now - 6 * DAY);
    set_time(&old.state("backups/claude-settings-8d.json"), now - 8 * DAY);
}

#[test]
fn a_backup_goes_once_it_is_a_week_old_at_any_start_and_a_dry_run_deletes_nothing() {
    let old = Old::new(CONFIG);
    let run = old.s.prw_with(
        &env_at(&old, "v1.9.0", SWITCHED),
        "",
        &["install", "--switch"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    week_backups(&old);

    // a dry run names the 8 days old backup and deletes nothing
    let run = old.s.prw_with(
        &env_at(&old, "v1.10.0", UPDATED),
        "",
        &["install", "--old-files", "--dry-run"],
    );
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert!(run.out.contains("claude-settings-8d.json"), "{}", run.out);
    assert!(!run.out.contains("claude-settings-6d.json"), "{}", run.out);
    assert!(exists(&old.state("backups/claude-settings-8d.json")));

    // the first start after the switch: the 6 days old stays, the 8 days old goes
    serve(&old, "v1.10.0", UPDATED, true);
    wait_for("the 8 days old backup goes", || {
        !exists(&old.state("backups/claude-settings-8d.json"))
    });
    assert!(exists(&old.state("backups/claude-settings-6d.json")));
    wait_for("the log names the backup", || {
        old_files_lines(&old)
            .iter()
            .any(|line| line.contains("claude-settings-8d.json"))
    });
    let lines = old_files_lines(&old);
    assert!(
        lines
            .iter()
            .any(|line| line.contains("claude-settings-8d.json")),
        "the log names each backup it deletes: {lines:?}"
    );

    // a later start, the clean-up long done: the 6 days old is 8 days old now, and goes on that day
    let env = env_at(&old, "v1.10.0", "2026-10-27T10:00:00Z");
    let server = Server::start(&old.s, &env);
    wait_for("the 6 days old backup goes", || {
        !exists(&old.state("backups/claude-settings-6d.json"))
    });
    server.stop();
}
