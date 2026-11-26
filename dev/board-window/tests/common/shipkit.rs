// A made-up shipping world for the tests of src/ship/ (it was runner/ts/tests/shipkit.mjs): each step it took, in order, in
// `steps`; each queue.log line in `said`; what it answers comes from its fields, which a test changes before the call. Everything
// goes well unless a test says otherwise. Used by park.rs, release.rs, push.rs, shipmark.rs and ship.rs.
#![allow(dead_code)] // each test file uses some of these

use prw_dev::ship::cargo::Checks;
use prw_dev::ship::flight::Flight;
use prw_dev::ship::macwait::MacWait;
use prw_dev::ship::parsed::Parsed;
use prw_dev::ship::sessionend::SessionEnd;
use prw_dev::ship::suite::Suite;
use prw_dev::ship::{Commit, Replayed, ShipWorld, World};
use prw_dev::Error;
use std::collections::BTreeMap;

pub struct Kit {
    pub steps: Vec<String>,
    pub adds: Vec<String>,  // the ids a red suite queues in the tests lane
    pub trail: Vec<String>, // every step and every said line ("said: <line>"), in order
    pub said: Vec<String>,
    pub slept: Vec<u64>,
    pub holds: Vec<(String, String)>, // each step the ship lock was held for: what, next
    pub changelogs: Vec<(String, String)>, // CHANGELOG.md at a sha; any other sha has `changelog`
    pub changelog: String,
    pub tag: String,
    pub tag_out: bool,      // a cut puts its tag out, whether it ends well or not
    pub cuts: Vec<bool>,    // each cut's outcome, true when none left
    pub heads: Vec<String>, // origin/main at each look, main0 when none left
    pub item: (String, String), // what the queue folder finds by a name it matches: its title and slug
    pub matches: fn(&str) -> bool, // the queue folder has an item by that name
    pub shipped_files: Vec<String>, // the files the app ships that changed since the newest tag
    pub kind: String,           // state/.release-kind: "", minor or patch
    pub macs: Vec<Result<Vec<MacWait>, String>>, // the ticket sessions that wait at each look; the last stays
    pub subject: String,                         // every commit's subject
    pub ancestors: Vec<bool>, // whether main is under the sha at each look, true when none left
    pub replays: Vec<String>, // each replay's new sha ("" it could not), the sha with a ' when none left
    pub waits: Vec<bool>,
    pub rooms: Vec<bool>,
    pub locked: bool,
    pub pushes: Vec<bool>,              // each push, true when none left
    pub flights: Vec<(String, Flight)>, // the in-flight record of a queue folder
    pub queued: Vec<(String, String)>,  // a queue folder and the one title queued there
    pub not_last: Vec<String>,          // titles that still have parts left after this build
    pub done_whys: Vec<String>,         // why each mark failed, "" (marked) when none left
    pub changed: Vec<String>,           // the files every commit changed
    pub files: Vec<(String, String)>,   // a changed file's text; any other is removed
    pub parses: Vec<Parsed>,            // each parse, ok when none left
    pub written: Vec<(String, String)>, // each file written: its path and text
    pub fix_trees: Vec<bool>,           // each fix folder checkout, true when none left
    pub cargos: Vec<Vec<String>>, // each cargo run's failing step and tests, none when none left
    pub commits: Vec<Commit>,     // the commits of every build's branch
    pub names: fn(&str) -> bool,  // a queued item has that subject as its title
    pub texts: Vec<Option<String>>, // the item's text at each look; the last stays
    pub dones: Vec<bool>, // whether the item is done with the commit at each look; the last stays
    pub parked_as: Option<String>, // the slug of the item when it is parked
    pub bugs: usize,      // the Bugs queue's size
    pub ends: Vec<SessionEnd>, // each fix session's end
    pub prompts: Vec<String>, // each fix session's prompt
    pub bugs_now: BTreeMap<String, Vec<String>>, // by queue folder, the ids queued now; no entry: the look failed
    pub freeze: BTreeMap<String, Vec<String>>, // by queue folder, the ids queued at the last release; no entry: no list yet
    pub gate: Option<i64>, // seconds the usage gate holds the bug runner's builds still
    pub seconds: i64,      // now
    pub tag_at: i64,       // when the newest release was cut
    pub suites: Vec<Suite>, // each release suite's end, Green when none left
    pub parked: BTreeMap<String, (String, String)>, // by id, a parked item of the tests lane: its title and text
    pub topics: Vec<(String, String)>,              // each topic written: its name and text
    pub swept_at: Option<i64>, // when the last docs sweep began; the default is after the newest tag
    pub docs_stop: Option<String>, // why the docs sweep may not start
    pub docs: Vec<Result<Vec<String>, String>>, // each docs sweep's end, Ok(none) when none left
    pub docs_wait_at: Option<i64>, // when the docs item was queued (the wait for it counts from here)
    pub not_commits: Vec<String>,  // the words that are no commit
}

/// A fix session that ended with that last line on that model
pub fn ended(result: &str, model: &str) -> SessionEnd {
    SessionEnd {
        result: result.into(),
        model: model.into(),
        ..SessionEnd::default()
    }
}

/// The next of a list of looks: the last one stays
fn look<T: Clone>(looks: &mut Vec<T>, none: T) -> T {
    if looks.len() > 1 {
        looks.remove(0)
    } else {
        looks.first().cloned().unwrap_or(none)
    }
}

pub fn kit() -> Kit {
    Kit {
        steps: vec![],
        adds: vec![],
        trail: vec![],
        said: vec![],
        slept: vec![],
        holds: vec![],
        changelogs: vec![],
        changelog: log("**Added**\n\n- A thing.\n"),
        tag: "v1.2.3".into(),
        tag_out: false,
        cuts: vec![],
        heads: vec![],
        item: ("First item.".into(), "first-item".into()),
        matches: |_| true,
        shipped_files: vec!["dashboard/x.js".into()],
        kind: String::new(),
        macs: vec![],
        subject: "First item. What it does.".into(),
        ancestors: vec![],
        replays: vec![],
        waits: vec![],
        rooms: vec![],
        locked: false,
        pushes: vec![],
        flights: vec![],
        queued: vec![],
        not_last: vec![],
        done_whys: vec![],
        changed: vec![],
        files: vec![],
        parses: vec![],
        written: vec![],
        fix_trees: vec![],
        cargos: vec![],
        commits: vec![],
        names: |_| true,
        texts: vec![Some("The item's words.".into())],
        dones: vec![],
        parked_as: None,
        bugs: 0,
        ends: vec![],
        prompts: vec![],
        bugs_now: LISTED.iter().map(|f| (f.to_string(), vec![])).collect(),
        freeze: LISTED.iter().map(|f| (f.to_string(), vec![])).collect(),
        gate: None,
        seconds: 0,
        tag_at: 0,
        suites: vec![],
        parked: BTreeMap::new(),
        topics: vec![],
        swept_at: Some(i64::MAX), // a sweep after any tag: the old tests have none to run; a test of the docs step sets none
        docs_stop: None,
        docs: vec![],
        docs_wait_at: None,
        not_commits: vec![],
    }
}

/// A CHANGELOG.md with this Unreleased section on top of v1.2.3's
pub fn log(unreleased: &str) -> String {
    format!("# Changelog\n\n## Unreleased\n\n{unreleased}\n## v1.2.3\n\n**Added**\n\n- Old.\n")
}

const LISTED: [&str; 2] = ["bugs", "refactor"]; // the queues a release waits for

impl Kit {
    /// That queue's list at the last release and its ids queued now; none: no list yet, or the look failed
    pub fn lists(&mut self, folder: &str, freeze: Option<&[&str]>, now: Option<&[&str]>) {
        let put = |map: &mut BTreeMap<String, Vec<String>>, ids: Option<&[&str]>| match ids {
            Some(ids) => map.insert(folder.into(), ids.iter().map(|i| i.to_string()).collect()),
            None => map.remove(folder),
        };
        put(&mut self.freeze, freeze);
        put(&mut self.bugs_now, now);
    }
    fn step(&mut self, s: String) {
        self.trail.push(s.clone());
        self.steps.push(s);
    }
    /// The steps that start so
    pub fn steps_of(&self, start: &str) -> Vec<&str> {
        self.steps
            .iter()
            .filter(|s| s.starts_with(start))
            .map(String::as_str)
            .collect()
    }
}

impl World for Kit {
    fn hold(&mut self, what: &str, next: &str) {
        self.step("hold".into());
        self.holds.push((what.into(), next.into()));
        self.locked = true;
    }
    fn let_go(&mut self) {
        if std::mem::take(&mut self.locked) {
            self.step("let go".into());
        }
    }
    fn fetch(&mut self) {
        self.step("fetch".into());
    }
    fn main_head(&mut self) -> String {
        if self.heads.is_empty() {
            "main0".into()
        } else {
            self.heads.remove(0)
        }
    }
    fn say(&mut self, line: &str) {
        self.trail.push(format!("said: {line}"));
        self.said.push(line.into());
    }
    fn sleep(&mut self, seconds: u64) {
        self.slept.push(seconds);
    }
    fn subject(&mut self, _sha: &str) -> String {
        self.subject.clone()
    }
    fn queue_parked(
        &mut self,
        names: &[String],
        why: &str,
        build: &str,
    ) -> Option<(String, String)> {
        for name in names {
            self.step(format!("park {name} · {why} · {build}")); // each name tried is a step
            if (self.matches)(name) {
                return Some(self.item.clone());
            }
        }
        None
    }
    fn mark_parked(&mut self, slug: &str, sha: &str) {
        self.step(format!("refs/parked/{slug} {sha}"));
    }
    fn shipped(&mut self, sha: &str) {
        self.step(format!("shipped {sha}"));
    }
    fn newest_tag(&mut self) -> String {
        self.tag.clone()
    }
    fn changelog_at(&mut self, sha: &str) -> String {
        self.changelogs
            .iter()
            .find(|(at, _)| at == sha)
            .map_or(&self.changelog, |(_, text)| text)
            .clone()
    }
    fn shipped_since(&mut self, _sha: &str) -> Vec<String> {
        self.shipped_files.clone()
    }
    fn kind_left(&mut self) -> String {
        self.kind.clone()
    }
    fn keep_kind(&mut self, kind: &str) {
        self.kind = kind.into();
    }
    fn cut(&mut self, version: &str, sha: &str) -> bool {
        self.step(format!("cut {version} at {sha}"));
        if self.tag_out {
            self.tag = version.into();
        }
        if self.cuts.is_empty() {
            true
        } else {
            self.cuts.remove(0)
        }
    }
    fn keep_failed(&mut self, version: &str) -> String {
        self.step(format!("keep the log of {version}"));
        format!("/t/sessions/release-{version}-failed-1146.log")
    }
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, Error> {
        let at = if self.macs.len() > 1 {
            self.macs.remove(0)
        } else {
            self.macs.first().cloned().unwrap_or(Ok(vec![]))
        };
        at.map_err(Error::Failed)
    }
    fn is_ancestor(&mut self, _a: &str, _b: &str) -> bool {
        if self.ancestors.is_empty() {
            true
        } else {
            self.ancestors.remove(0)
        }
    }
    fn replay(&mut self, sha: &str) -> Replayed {
        self.step(format!("replay {sha}"));
        if !self.waits.is_empty() && self.waits.remove(0) {
            return Replayed::WaitsForSource;
        }
        match if self.replays.is_empty() {
            format!("{sha}'")
        } else {
            self.replays.remove(0)
        } {
            moved if moved.is_empty() => Replayed::Failed,
            moved => Replayed::On(moved),
        }
    }
    fn wait_for_source(&mut self) -> bool {
        let (what, next) = self.holds.last().cloned().unwrap_or_default();
        self.let_go();
        self.step("wait for source".into());
        let room = if self.rooms.is_empty() {
            true
        } else {
            self.rooms.remove(0)
        };
        if room {
            self.hold(&what, &next);
        }
        room
    }
    fn changed_in(&mut self, _range: &str) -> Vec<String> {
        self.changed.clone()
    }
    fn free_cargo(&mut self, sha: &str, checks: &Checks) -> (Vec<String>, String) {
        let crates: String = checks.crates.iter().map(|c| format!(" {c}")).collect();
        self.step(format!("cargo free{crates} {sha}"));
        (
            if self.cargos.is_empty() {
                vec![]
            } else {
                self.cargos.remove(0)
            },
            "/t/sessions/cargo.log".into(),
        )
    }
    fn push(&mut self, sha: &str) -> bool {
        self.step(format!("push {sha}"));
        if self.pushes.is_empty() {
            true
        } else {
            self.pushes.remove(0)
        }
    }
    fn flight(&mut self, folder: &str) -> Option<Flight> {
        self.flights
            .iter()
            .find(|(f, _)| f == folder)
            .map(|(_, record)| record.clone())
    }
    fn set_flight(&mut self, folder: &str, record: Option<&Flight>) {
        let pushed = if record.is_some_and(|r| r.pushed) {
            " pushed"
        } else {
            ""
        };
        self.step(format!(
            "flight {folder} {}{pushed}",
            record.map_or("none".to_string(), |r| r.titles.join(" · "))
        ));
        self.flights.retain(|(f, _)| f != folder);
        self.flights
            .extend(record.map(|r| (folder.to_string(), r.clone())));
    }
    fn queued_as(&mut self, folder: &str, title: &str) -> bool {
        self.queued.iter().any(|(f, t)| f == folder && t == title)
    }
    fn not_last_part(&mut self, _folder: &str, title: &str, _ahead: u32) -> bool {
        self.not_last.iter().any(|t| t == title)
    }
    fn queue_done(&mut self, folder: &str, title: &str, sha: &str) -> String {
        self.step(format!("done {folder} {title} {sha}"));
        if self.done_whys.is_empty() {
            String::new()
        } else {
            self.done_whys.remove(0)
        }
    }
    fn queued_now(&mut self, folder: &str) -> Option<Vec<String>> {
        self.bugs_now.get(folder).cloned()
    }
    fn freeze(&mut self, folder: &str) -> Option<Vec<String>> {
        self.freeze.get(folder).cloned()
    }
    fn keep_freeze(&mut self, folder: &str, ids: &[String]) {
        self.freeze.insert(folder.into(), ids.to_vec()); // no step: the old tests' step lists stay
    }
    fn suite(&mut self, sha: &str) -> Suite {
        self.step(format!("suite at {sha}"));
        if self.suites.is_empty() {
            Suite::Green
        } else {
            self.suites.remove(0)
        }
    }
    fn queue_failures(&mut self, sha: &str, _log: &str, failed: &[String]) {
        self.step(format!("queue {} failures of {sha} in tests", failed.len()));
        self.bugs_now
            .entry("tests".into())
            .or_default()
            .extend(self.adds.clone());
    }
    fn mark_vip(&mut self, folder: &str, ids: &[String], who: &str) {
        if !ids.is_empty() {
            self.step(format!("vip {folder} {} ({who})", ids.join(" ")));
        }
    }
    fn parked_text(&mut self, _folder: &str, id: &str) -> Option<(String, String)> {
        self.parked.get(id).cloned()
    }
    fn write_topic(&mut self, name: &str, text: &str) -> bool {
        let new = !self.topics.iter().any(|(n, _)| n == name);
        if new {
            self.topics.push((name.into(), text.into()));
        }
        new
    }
    fn gate_wait(&mut self) -> Option<i64> {
        self.gate
    }
    fn tag_at(&mut self) -> i64 {
        self.tag_at
    }
    fn seconds(&mut self) -> i64 {
        self.seconds
    }
    fn docs_swept_at(&mut self) -> Option<i64> {
        self.swept_at
    }
    fn docs_wait_began(&mut self) -> Option<i64> {
        self.docs_wait_at
    }
    fn docs_stopped(&mut self) -> Option<String> {
        self.docs_stop.clone()
    }
    fn docs_sweep(&mut self, head: &str) -> Result<Vec<String>, Error> {
        self.step(format!("docs sweep at {head}"));
        self.swept_at = Some(self.seconds); // it began now
        let end = if self.docs.is_empty() {
            Ok(vec![])
        } else {
            self.docs.remove(0).map_err(Error::Failed)
        };
        if end.as_ref().is_ok_and(|ids| !ids.is_empty()) {
            self.docs_wait_at = Some(self.seconds); // the item is queued now
        }
        end
    }
}

impl ShipWorld for Kit {
    fn is_commit(&mut self, sha: &str) -> bool {
        !self.not_commits.iter().any(|word| word == sha)
    }
    fn changed(&mut self, _sha: &str) -> Vec<String> {
        self.changed.clone()
    }
    fn file_at(&mut self, _sha: &str, path: &str) -> Option<String> {
        self.files
            .iter()
            .find(|(file, _)| file == path)
            .map(|(_, text)| text.clone())
    }
    fn parse(&mut self, path: &str, _text: &str) -> Parsed {
        self.step(format!("parse {path}"));
        if self.parses.is_empty() {
            Parsed {
                ok: true,
                ..Parsed::default()
            }
        } else {
            self.parses.remove(0)
        }
    }
    fn write(&mut self, path: &str, text: &str) {
        self.written.push((path.into(), text.into()));
    }
    fn log_of(&mut self, kind: &str, sha: &str) -> String {
        format!("/t/sessions/{kind}-{}.log", &sha[..sha.len().min(7)])
    }
    fn fix_tree(&mut self, sha: &str) -> bool {
        self.step(format!("fix tree {sha}"));
        if self.fix_trees.is_empty() {
            true
        } else {
            self.fix_trees.remove(0)
        }
    }
    fn cargo(&mut self, sha: &str, _log: &str, checks: &Checks) -> Vec<String> {
        let guard = if !checks.app && checks.guard {
            " guard"
        } else {
            ""
        };
        let crates: String = checks.crates.iter().map(|c| format!(" {c}")).collect();
        self.step(format!("cargo{guard}{crates} {sha}"));
        if self.cargos.is_empty() {
            vec![]
        } else {
            self.cargos.remove(0)
        }
    }
    fn base_commits(&mut self, _sha: &str) -> Vec<Commit> {
        self.commits.clone()
    }
    fn names_item(&mut self, subject: &str) -> bool {
        (self.names)(subject)
    }
    fn item_text(&mut self, _title: &str) -> Option<String> {
        look(&mut self.texts, None)
    }
    fn item_done(&mut self, _title: &str, _sha: &str) -> bool {
        look(&mut self.dones, false)
    }
    fn parked_slug(&mut self, _title: &str) -> Option<String> {
        self.parked_as.clone()
    }
    fn bugs_queued(&mut self) -> usize {
        self.bugs
    }
    fn fix_session(
        &mut self,
        prompt: &str,
        retry: bool,
        sha: &str,
        _title: &str,
        _seen: Option<&str>,
    ) -> SessionEnd {
        self.step(format!(
            "{} session on {sha}",
            if retry { "retry" } else { "fix" }
        ));
        self.prompts.push(prompt.into());
        if self.ends.is_empty() {
            ended("", "")
        } else {
            self.ends.remove(0)
        }
    }
}
