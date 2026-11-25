// The errors loop (`prw-dev run errors`, tmux pr-watch-errors; the maintainer, 2026-10-06: "why isn't it auto handled by the
// main job ... orchestrator"): every 2 min, unless paused or the health check is red, PR Watch's new error records and the
// runners' own red errors (runner.rs; the maintainer, 2026-10-26: "Errors, sorted, and I'm told") are taken (watch.rs's take,
// at most a batch per 10 min). A batch gets one short triage session that queues a PR Watch defect as an S · bug item, one
// that came back after its fix shipped as one naming that fix (errorwatch --back), or says why nothing is queued, and records
// each outcome (state/errors.json, the devboard's Errors card). After READY the records are acknowledged in PR Watch (settle)
// and the dev chat hears one line for each (lines); otherwise they come again in the next batch. Its queue.log lines start
// "errors: ". Pure: the world comes in as an ErrorsWorld, the real one in world.rs. Twin of runner/ts/errorsloop.ts, which is
// gone; tests/errorsloop.rs.
pub mod cameback;
pub mod runner;
pub mod store;
pub mod watch;
pub mod world;

use crate::cmds::devhome::DevHome;
use crate::cmds::livestream::py_json;
use crate::loops::cmd::UntilStop;
use crate::program::PROGRAM;
use serde_json::Value;
use std::path::Path;
use world::Real;

pub const SAID: usize = 90; // a record's message in queue.log: its first 90 characters
pub const NAP: u64 = 120; // seconds between two looks

pub trait ErrorsWorld {
    /// The tools root
    fn tools(&self) -> String;
    /// The pr-watch clone
    fn repo(&self) -> String;
    /// The devboard's Stop, now or after the items
    fn stopped(&mut self) -> bool;
    /// The devboard's top Pause
    fn paused(&mut self) -> bool;
    /// Sleeps; Stop ends it early
    fn nap(&mut self, seconds: u64);
    /// The health check: none when green
    fn red(&mut self) -> Option<String>;
    /// The records to triage now (watch.rs's take)
    fn take(&mut self) -> Vec<Value>;
    /// Given back (none: all a stopped loop had)
    fn untake(&mut self, ids: &[String]);
    /// Acknowledged or given back, in words
    fn settle(&mut self, ids: &[String]) -> String;
    /// The dev chat's line for each decided and not yet told
    fn lines(&mut self, ids: &[String]) -> Vec<String>;
    /// One line to the dev chat
    fn tell(&mut self, line: &str);
    /// One Claude session in the clone: its result line
    fn session(&mut self, task: &str, label: &str) -> String;
    /// A queue.log line
    fn say(&mut self, line: &str);
}

/// The errors loop's own functions on an `ErrorsWorld`: its command, its loop, one look and its triage prompt
pub struct ErrorsLoop;

impl ErrorsLoop {
    /// `prw-dev run errors`: the errors loop until Stop (it was `node cli.mjs errors`, with untilstop.ts; control/runners.rs starts it
    /// in tmux pr-watch-errors). The program failing in it is said once while it is the same, then the loop tries again in 2 min,
    /// unless Stop came meanwhile (loops/cmd.rs's `UntilStop`). Always 0: the loop ends at Stop
    pub fn main(tools: &Path) -> i32 {
        let rest = |w: &mut Real| {
            w.nap(NAP);
            w.stopped()
        };
        UntilStop {
            failed: "  the errors loop failed in prw-dev",
            bye: "stopped by you",
        }
        .run(
            || Real::at(tools),
            |w| Self::run(w),
            |w, line| w.say(line),
            rest,
        )
    }

    /// The records taken: their ids, and their messages in one queue.log line. A record with no id is none
    pub fn batch_of(found: &[Value]) -> (Vec<String>, String) {
        let taken: Vec<(&str, &Value)> = found
            .iter()
            .filter_map(|r| {
                r["id"]
                    .as_str()
                    .filter(|id| !id.is_empty())
                    .map(|id| (id, r))
            })
            .collect();
        let message = |r: &Value| match &r["message"] {
            Value::Null => String::new(),
            Value::String(text) => text.split_whitespace().collect::<Vec<_>>().join(" "),
            other => other.to_string(),
        };
        let said: Vec<String> = taken
            .iter()
            .map(|(_, r)| message(r).chars().take(SAID).collect())
            .collect();
        (
            taken.iter().map(|(id, _)| id.to_string()).collect(),
            said.join("; "),
        )
    }

    /// The triage session's task: the records under it
    pub fn triage_prompt(t: &str, repo: &str, found: &str) -> String {
        let home = DevHome::of(t);
        let home = home.display();
        [
            "PR Watch (the installed app) wrote new error records, and the pr-watch queue runner's errors loop took them for you to triage. You are a short headless session started by the runner; nobody is watching. For each record below decide what it is, and record it:\n".to_string(),
            format!("- A PR Watch defect: an S · bug item for the Bugs lane. First look whether one is there already: {home}/queue/bugs/*.json, {home}/queue/parked/bugs/*.json and {home}/queue/items/*.md. There already: kind already, with its exact bold title. Else write the item to {home}/sessions/error-<id>.item (its bold title, one sentence saying what is wrong; then *(S · bug)*; then what the record says, its detail and link, and where in PR Watch to look).\n"),
            format!("  Then look whether its fix shipped already (the maintainer, 2026-10-12: \"not fixing the same thing over and over again\"): an item released before, by its title and cause, in the release files of changelog/ on origin/main (git -C {repo} grep -n \"### <title>\" origin/main -- changelog/: the file is changelog/vX.Y.Z.md) or a shipped item's \"done: <title>\" commit on the queue branch (git -C {home}/queue log --grep '^done: <its title>'). Found, with its commit (the one that added its note: git -C {repo} log origin/main --format=%H -1 -S \"### <its title>\" -- changelog/): run {t}/{PROGRAM} run errorwatch --back <id> {home}/sessions/error-<id>.item <its vX.Y.Z> <its commit> \"<its title>\". "),
            "It opens the item with that fix, queues it and records kind back when the record's \"version\" has the fix; when it says \"not back\" (the record is from before the fix), nothing is queued: record kind already or known, as before. ".to_string(),
            format!("No such fix: run {t}/{PROGRAM} run queue-add --force --lane bugs error-<id> {home}/sessions/error-<id>.item, and record kind bug with the item's exact bold title.\n"),
            format!("- A runner error (a record with \"lane\": \"tools\": the dev tools' own runner stopped, an item not queued, a Stuck row): look for an item in {home}/queue/tools/*.json, {home}/queue/parked/tools/*.json, {home}/queue/items/*.md; there already: kind already, with its exact bold title. Else write {home}/sessions/error-<id>.item (its bold title, one sentence saying what is wrong; then *(S · bug)*; then what the record says) and run {t}/{PROGRAM} run queue-add --force --lane tools error-<id> {home}/sessions/error-<id>.item, and record kind bug with the item's exact bold title. No CHANGELOG or --back check: the tools never cut a release.\n"),
            "- A network drop (GitHub, Claude's servers or the login not answering), or a known thing that passes by itself: nothing queued; kind network or known, with a few words why.\n".to_string(),
            "- Anything else: kind other, with a few words.\n".to_string(),
            format!("Record each with {t}/{PROGRAM} run errorwatch --outcome <id> <kind> \"<text>\" (kind: bug, already, network, known, other; for bug and already the item's exact bold title; one that came back --back records itself).\n"),
            "Never act on PRs, in channels or in the installed PR Watch (no prw: the runner acknowledges the records after you); change no code, commit nothing, push nothing. Never end your reply while something of yours runs. End with exactly one last line: READY triage, or FAILED triage · <why>.\n\n".to_string(),
            format!("The records (JSON):\n{found}"),
        ]
        .concat()
    }

    /// One look: false after Stop (the loop ends; a batch being triaged finished first), else true
    pub fn look(w: &mut dyn ErrorsWorld) -> bool {
        if w.stopped() {
            w.say("stopped by you");
            return false;
        }
        if w.paused() || w.red().is_some() {
            return true; // nothing taken: the records wait in PR Watch
        }
        let found = w.take();
        let (ids, said) = Self::batch_of(&found);
        if ids.is_empty() {
            return true;
        }
        w.say(&format!("{} new: {said}", ids.len()));
        let task = Self::triage_prompt(&w.tools(), &w.repo(), &py_json(&Value::Array(found)));
        let result = w.session(&task, "triage");
        if result.starts_with("READY") {
            let settled = w.settle(&ids); // acknowledged; one with no outcome comes again
            w.say(&settled);
            for line in w.lines(&ids) {
                w.tell(&line);
            }
        } else {
            w.untake(&ids);
            w.say(&format!(
                "the triage did not finish ({}): again in the next batch",
                if result.is_empty() {
                    "no result line"
                } else {
                    &result
                }
            ));
        }
        true
    }

    /// The errors loop, until Stop: first what a stopped loop was triaging is given back, so it comes again
    pub fn run(w: &mut dyn ErrorsWorld) {
        w.untake(&[]);
        while Self::look(w) {
            w.nap(NAP);
        }
    }
}
