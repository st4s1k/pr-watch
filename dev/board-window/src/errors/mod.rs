pub mod cameback;
pub mod runner;
pub mod store;
pub mod watch;
pub mod world;

use crate::cmds::devhome::DevHome;
use crate::cmds::livestream::py_json;
use crate::loops::cmd::UntilStop;
use crate::loops::pass::Pass;
use crate::loops::passworld::{GATE_WAIT, NEW_CODE};
use crate::program::PROGRAM;
use crate::session::End;
use crate::standing::{self, Stage, Stop, WaitWhy};
use prw_types::outside::{Outside, RULE};
use serde_json::Value;
use std::path::Path;
use watch::GiveBack;
use world::Real;

pub const SAID: usize = 90;
pub const NAP: u64 = 120;

pub trait ErrorsWorld {
    fn tools(&self) -> String;
    fn repo(&self) -> String;
    fn stopped(&mut self) -> bool;
    fn paused(&mut self) -> bool;
    fn nap(&mut self, seconds: u64);
    fn red(&mut self) -> Option<String>;
    fn check_requested(&mut self) -> bool;
    fn finish_check(&mut self, count: usize);
    fn take(&mut self, check_now: bool) -> Vec<Value>;
    fn untake(&mut self, ids: &[String]);
    fn settle(&mut self, ids: &[String], back: &GiveBack) -> String;
    fn session(&mut self, task: &str, label: &str) -> String;
    fn say(&mut self, line: &str);
    fn code(&mut self) -> String;
    fn restart_me(&mut self);
}

pub struct ErrorsLoop;

impl ErrorsLoop {
    pub fn main(tools: &Path) -> i32 {
        let _guard = standing::start_worker(tools, "errors");
        let rest = |w: &mut Real| {
            w.nap(NAP);
            w.stopped()
        };
        let code = Pass::own_code();
        UntilStop {
            failed: "  the errors loop failed in prw-dev",
            bye: "stopped by you",
        }
        .run(
            || Real::at(tools),
            |w| Self::run(w, &code),
            ErrorsWorld::say,
            rest,
        )
    }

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

    pub fn triage_prompt(t: &str, repo: &str, found: &str) -> String {
        let home = DevHome::of(t);
        let home = home.display();
        [
            "PR Watch (the installed app) wrote new error records, and the pr-watch queue runner's errors loop took them for you to triage. You are a short headless session started by the runner; nobody is watching. For each record below decide what it is, and record it:\n".to_string(),
            format!("- A PR Watch defect: an S · bug item for the App bugs lane (the app's own code only; a bug whose files are all under dev/ or .claude/ is a tools item, queued as the runner error line below says). First look whether one is there already: {home}/queue/bugs/*.json, {home}/queue/parked/bugs/*.json and {home}/queue/items/*.md. There already: kind already, with its exact bold title. Else write the item to {home}/sessions/error-<id>.item (its bold title, one sentence saying what is wrong; then *(S · bug)*; then what the record says, its detail and link, and where in PR Watch to look).\n"),
            format!("  Then look whether its fix shipped already (the maintainer, 2026-10-12: avoid fixing the same regression twice): an item released before, by its title and cause, in the release files of changelog/ on origin/main (git -C {repo} grep -n \"### <title>\" origin/main -- changelog/: the file is changelog/vX.Y.Z.md) or a shipped item's \"done: <title>\" commit on the queue branch (git -C {home}/queue log --grep '^done: <its title>'). Found, with its commit (the one that added its note: git -C {repo} log origin/main --format=%H -1 -S \"### <its title>\" -- changelog/): run {t}/{PROGRAM} run errorwatch --back <id> {home}/sessions/error-<id>.item <its vX.Y.Z> <its commit> \"<its title>\". "),
            "It opens the item with that fix, queues it and records kind back when the record's \"version\" has the fix; when it says \"not back\" (the record is from before the fix), nothing is queued: record kind already or known, as before. ".to_string(),
            format!("No such fix: run {t}/{PROGRAM} run queue-add --force --lane bugs {home}/sessions/error-<id>.item, and record kind bug with the item's exact bold title.\n"),
            format!("- A runner error (a record with \"lane\": \"tools\": the dev tools' own runner stopped, an item not queued, a Stuck row): look for an item in {home}/queue/tools/*.json, {home}/queue/parked/tools/*.json, {home}/queue/items/*.md; there already: kind already, with its exact bold title. Else write {home}/sessions/error-<id>.item (its bold title, one sentence saying what is wrong; then *(S · bug)*; then what the record says) and run {t}/{PROGRAM} run queue-add --force --lane tools {home}/sessions/error-<id>.item, and record kind bug with the item's exact bold title. No CHANGELOG or --back check: the tools never cut a release.\n"),
            "- A network drop (GitHub, Claude's servers or the login not answering), or a known thing that passes by itself: nothing queued; kind network or known, with a few words why.\n".to_string(),
            "- Anything else: kind other, with a few words.\n".to_string(),
            format!("Record each with {t}/{PROGRAM} run errorwatch --outcome <id> <kind> \"<text>\" (kind: bug, already, network, known, other; for bug and already the item's exact bold title; one that came back --back records itself).\n"),
            "Never act on PRs, in channels or in the installed PR Watch (no prw: the runner acknowledges the records after you); change no code, commit nothing, push nothing. Never end your reply while something of yours runs. End with exactly one last line: READY triage, or FAILED triage · <why>.\n".to_string(),
            format!("{RULE}\n\nThe records (JSON):\n{}", Outside::wrap("error records", None, found)),
        ]
        .concat()
    }

    pub fn look(w: &mut dyn ErrorsWorld) -> bool {
        if w.stopped() {
            standing::update_current(|s, now| s.set_stop(Stop::ByYou, now));
            w.say("stopped by you");
            return false;
        }
        if w.paused() {
            standing::update_current(|s, now| s.set_wait(WaitWhy::Paused, None, now));
            return true;
        }
        if w.red().is_some() {
            standing::update_current(|s, now| s.set_wait(WaitWhy::Network, None, now));
            return true;
        }
        let check_now = w.check_requested();
        let found = w.take(check_now);
        if check_now {
            w.finish_check(found.len());
        }
        let (ids, said) = Self::batch_of(&found);
        if ids.is_empty() {
            standing::update_current(|s, now| s.set_stage(Stage::Idle, "", now));
            return true;
        }
        w.say(&format!("{} new: {said}", ids.len()));
        standing::update_current(|s, now| s.set_stage(Stage::Triage, &said, now));
        let task = Self::triage_prompt(&w.tools(), &w.repo(), &py_json(&Value::Array(found)));
        let result = w.session(&task, "triage");
        standing::update_current(|s, now| s.set_stage(Stage::Idle, "", now));
        if result.starts_with("READY") {
            let settled = w.settle(&ids, &GiveBack::default());
            w.say(&settled);
        } else {
            let back = if result == End::WAITS {
                GiveBack {
                    why: Some("waits for room".into()),
                    wait_secs: GATE_WAIT,
                }
            } else if result.is_empty() && w.paused() {
                GiveBack {
                    why: Some("waits for Resume".into()),
                    wait_secs: 0,
                }
            } else {
                GiveBack::default()
            };
            let settled = w.settle(&ids, &back);
            w.say(&settled);
            let detail = if result.is_empty() {
                "no result line"
            } else {
                &result
            };
            w.say(&format!(
                "the triage did not finish ({detail}): {}",
                back.words()
            ));
        }
        true
    }

    pub fn run(w: &mut dyn ErrorsWorld, code: &str) {
        w.untake(&[]);
        while Self::look(w) {
            w.nap(NAP);
            if !w.stopped() && w.code() != code {
                standing::update_current(|s, now| s.set_stop(Stop::Restart, now));
                w.say(NEW_CODE);
                return w.restart_me();
            }
        }
    }
}
