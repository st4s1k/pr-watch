// A made-up shipping world for the tests of src/ship/ (the twin of runner/ts/tests/shipkit.mjs): each step it took, in order, in
// `steps`; each queue.log line in `said`; what it answers comes from its fields, which a test changes before the call. Everything
// goes well unless a test says otherwise. Used by park.rs, release.rs, push.rs and shipmark.rs.
#![allow(dead_code)] // each test file uses some of these

use prw_dev::ship::macwait::MacWait;
use prw_dev::ship::mark::Flight;
use prw_dev::ship::World;

pub struct Kit {
    pub steps: Vec<String>,
    pub said: Vec<String>,
    pub slept: Vec<u64>,
    pub holds: Vec<(String, String)>,      // each step the ship lock was held for: what, next
    pub changelogs: Vec<(String, String)>, // CHANGELOG.md at a sha; any other sha has `changelog`
    pub changelog: String,
    pub tag: String,
    pub tag_out: bool,                           // a cut puts its tag out, whether it ends well or not
    pub cuts: Vec<bool>,                         // each cut's outcome, true when none left
    pub heads: Vec<String>,                      // origin/main at each look, main0 when none left
    pub item: (String, String),                  // what the queue folder finds by a name it matches: its title and slug
    pub matches: fn(&str) -> bool,               // the queue folder has an item by that name
    pub shipped_files: Vec<String>,              // the files the app ships that changed since the newest tag
    pub kind: String,                            // state/.release-kind: "", minor or patch
    pub macs: Vec<Result<Vec<MacWait>, String>>, // the ticket sessions that wait at each look; the last stays
    pub subject: String,                         // every commit's subject
    pub ancestors: Vec<bool>,                    // whether main is under the sha at each look, true when none left
    pub replays: Vec<String>,                    // each replay's new sha ("" it could not), the sha with a ' when none left
    pub pushes: Vec<bool>,                       // each push, true when none left
    pub flights: Vec<(String, Flight)>,          // the in-flight record of a queue folder
    pub queued: Vec<(String, String)>,           // a queue folder and the one title queued there
    pub done_whys: Vec<String>,                  // why each mark failed, "" (marked) when none left
}

pub fn kit() -> Kit {
    Kit {
        steps: vec![],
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
        pushes: vec![],
        flights: vec![],
        queued: vec![],
        done_whys: vec![],
    }
}

/// A CHANGELOG.md with this Unreleased section on top of v1.2.3's
pub fn log(unreleased: &str) -> String {
    format!("# Changelog\n\n## Unreleased\n\n{unreleased}\n## v1.2.3\n\n**Added**\n\n- Old.\n")
}

impl Kit {
    fn step(&mut self, s: String) {
        self.steps.push(s);
    }
    /// The steps that start so
    pub fn steps_of(&self, start: &str) -> Vec<&str> {
        self.steps.iter().filter(|s| s.starts_with(start)).map(String::as_str).collect()
    }
}

impl World for Kit {
    fn hold(&mut self, what: &str, next: &str) {
        self.step("hold".into());
        self.holds.push((what.into(), next.into()));
    }
    fn let_go(&mut self) {
        self.step("let go".into());
    }
    fn fetch(&mut self) {
        self.step("fetch".into());
    }
    fn main_head(&mut self) -> String {
        if self.heads.is_empty() { "main0".into() } else { self.heads.remove(0) }
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.into());
    }
    fn sleep(&mut self, seconds: u64) {
        self.slept.push(seconds);
    }
    fn subject(&mut self, _sha: &str) -> String {
        self.subject.clone()
    }
    fn queue_parked(&mut self, names: &[String], why: &str, build: &str) -> Option<(String, String)> {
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
        self.changelogs.iter().find(|(at, _)| at == sha).map_or(&self.changelog, |(_, text)| text).clone()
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
        if self.cuts.is_empty() { true } else { self.cuts.remove(0) }
    }
    fn keep_failed(&mut self, version: &str) -> String {
        self.step(format!("keep the log of {version}"));
        format!("/t/sessions/release-{version}-failed-1146.log")
    }
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, String> {
        if self.macs.len() > 1 { self.macs.remove(0) } else { self.macs.first().cloned().unwrap_or(Ok(vec![])) }
    }
    fn is_ancestor(&mut self, _a: &str, _b: &str) -> bool {
        if self.ancestors.is_empty() { true } else { self.ancestors.remove(0) }
    }
    fn replay(&mut self, sha: &str) -> String {
        self.step(format!("replay {sha}"));
        if self.replays.is_empty() { format!("{sha}'") } else { self.replays.remove(0) }
    }
    fn push(&mut self, sha: &str) -> bool {
        self.step(format!("push {sha}"));
        if self.pushes.is_empty() { true } else { self.pushes.remove(0) }
    }
    fn flight(&mut self, folder: &str) -> Option<Flight> {
        self.flights.iter().find(|(f, _)| f == folder).map(|(_, record)| record.clone())
    }
    fn set_flight(&mut self, folder: &str, record: Option<&Flight>) {
        self.step(format!("flight {folder} {}", record.map_or("none".to_string(), |r| r.titles.join(" · "))));
        self.flights.retain(|(f, _)| f != folder);
        self.flights.extend(record.map(|r| (folder.to_string(), r.clone())));
    }
    fn queued_as(&mut self, folder: &str, title: &str) -> bool {
        self.queued.iter().any(|(f, t)| f == folder && t == title)
    }
    fn queue_done(&mut self, folder: &str, title: &str, sha: &str) -> String {
        self.step(format!("done {folder} {title} {sha}"));
        if self.done_whys.is_empty() { String::new() } else { self.done_whys.remove(0) }
    }
}
