use prw_dev::ship::cargo::{Cargo, CargoEnd, Checks, SlotWait};
use prw_dev::ship::cicheck::{CiOutcome, RunCancelled};
use prw_dev::ship::clock::Clock;
use prw_dev::ship::covered::Covered;
use prw_dev::ship::devchecks::{DevEnd, DevParts};
use prw_dev::ship::flight::Flight;
use prw_dev::ship::freeze::Freeze;
use prw_dev::ship::git::{CloudChecks, CutEnd, DraftRelease, Git, HandRefusal, ReleaseState};
use prw_dev::ship::handpush::{Checkout, HandPush};
use prw_dev::ship::held::{CutLock, LandingTurn, RunsSince};
use prw_dev::ship::lane::Lane;
use prw_dev::ship::macwait::MacWait;
use prw_dev::ship::ownchecks::OwnChecks;
use prw_dev::ship::park::Park;
use prw_dev::ship::parsed::Parsed;
use prw_dev::ship::push::{Landing, Push, Who};
use prw_dev::ship::queue::{QueuedFailures, ShipQueue};
use prw_dev::ship::release::{ReleaseCut, ScanStop, ShipRelease, SymbolsKeep};
use prw_dev::ship::sessionend::SessionEnd;
use prw_dev::ship::shipped::Shipped;
use prw_dev::ship::shipping::Shipping;
use prw_dev::ship::steps::Steps;
use prw_dev::ship::suite::Suite;
use prw_dev::ship::train::{
    Landed, StackedCar, TrainCar, TrainCheck, TrainLog, TrainResult, TrainWorld,
};
use prw_dev::ship::underway::{CiStart, CiUnderWay, NotStarted};
use prw_dev::ship::{Commit, ItemText, Replayed, ShipJoins, ShipWorld};
use prw_dev::testsjob::bugs::Found;
use prw_dev::Error;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Clone)]
pub struct SymbolsPaths {
    pub dev_home: std::path::PathBuf,
    pub source: std::path::PathBuf,
}

pub const REFUSED: &str = "! [rejected] item -> main (fetch first)";

pub struct Kit {
    pub steps: Vec<String>,
    pub adds: Vec<String>,
    pub matched: Vec<String>,
    pub skipped_fixes: Vec<String>,
    pub unread_once_queued: Vec<String>,
    pub trail: Vec<String>,
    pub said: Vec<String>,
    pub slept: Vec<u64>,
    pub holds: Vec<(String, String)>,
    pub changelogs: Vec<(String, String)>,
    pub changelog: String,
    pub tag: String,
    pub tag_out: bool,
    pub origin_tags: Vec<String>,
    pub cut_since: Option<String>,
    pub cut_held: usize,
    pub cut_takes: usize,
    pub landing_kind: Option<String>,
    pub kind_at_hold: Option<String>,
    pub kind_trail: Vec<String>,
    pub stopped: Option<String>,
    pub second_cuts: usize,
    pub cuts: Vec<CutEnd>,
    pub draft_tags: Vec<String>,
    pub release_state_errors: BTreeMap<String, String>,
    pub resumes: Vec<CutEnd>,
    pub release_pause: Option<(String, bool)>,
    pub scan_pause_error: Option<String>,
    pub heads: Vec<String>,
    pub item: (String, String),
    pub matches: fn(&str) -> bool,
    pub park_refused: Option<String>,
    pub shipped_files: Vec<String>,
    pub kind: String,
    pub macs: Vec<Result<Vec<MacWait>, String>>,
    pub subject: String,
    pub ancestors: Vec<bool>,
    pub replays: Vec<String>,
    pub waits: Vec<bool>,
    pub rooms: Vec<bool>,
    pub locked: bool,
    pub landing: Option<(String, String)>,
    pub doors: Vec<(String, String)>,
    pub pushes: Vec<bool>,
    pub flights: Vec<(String, Flight)>,
    pub queued: Vec<(String, String)>,
    pub not_last: Vec<String>,
    pub done_whys: Vec<String>,
    pub changed: Vec<String>,
    pub unread_diffs: Vec<String>,
    pub unread_ranges: Vec<String>,
    pub changed_ranges: Vec<(String, Vec<String>)>,
    pub files: Vec<(String, String)>,
    pub parses: Vec<Parsed>,
    pub written: Vec<(String, String)>,
    pub fix_trees: Vec<bool>,
    pub cargos: Vec<Vec<String>>,
    pub busy_slots: usize,
    pub commits: Vec<Commit>,
    pub names: fn(&str) -> bool,
    pub texts: Vec<Option<String>>,
    pub unread_texts: Vec<bool>,
    pub dones: Vec<bool>,
    pub parked_as: Option<String>,
    pub bugs: Option<usize>,
    pub ends: Vec<SessionEnd>,
    pub prompts: Vec<String>,
    pub bugs_now: BTreeMap<String, Vec<String>>,
    pub blocked: BTreeMap<String, Vec<String>>,
    pub by_hand: BTreeMap<String, Vec<String>>,
    pub freeze: BTreeMap<String, Vec<String>>,
    pub gate: Option<i64>,
    pub seconds: i64,
    pub tag_at: Option<i64>,
    pub suites: Vec<Suite>,
    pub parked: BTreeMap<String, (String, String)>,
    pub queued_items: BTreeMap<String, (String, String)>,
    pub passing_tests: Vec<String>,
    pub topics: Vec<(String, String)>,
    pub not_commits: Vec<String>,
    pub joined: Option<String>,
    pub dropped_joined: bool,
    pub here_heads: Vec<String>,
    pub clashes: Vec<Vec<String>>,
    pub hand_pushed: Vec<String>,
    pub cloud_checked: Vec<String>,
    pub ci_checks: Vec<CiOutcome>,
    pub ci_calls: Vec<String>,
    pub dev_ends: Vec<DevEnd>,
    pub dev_runs: Vec<String>,
    pub standing_log: Vec<(
        &'static str,
        prw_dev::standing::Stage,
        Option<prw_dev::standing::CheckKind>,
    )>,
    pub symbols_paths: Option<SymbolsPaths>,
}

pub fn dev_red(part: &str) -> DevEnd {
    DevEnd::Red {
        bad: vec![part.into()],
        log: "/t/sessions/dev.log".into(),
    }
}

pub fn ended(result: &str, model: &str) -> SessionEnd {
    SessionEnd {
        result: result.into(),
        model: model.into(),
        ..SessionEnd::default()
    }
}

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
        matched: vec![],
        skipped_fixes: vec![],
        unread_once_queued: vec![],
        trail: vec![],
        said: vec![],
        slept: vec![],
        holds: vec![],
        changelogs: vec![],
        changelog: log("**Added**\n\n- A thing.\n"),
        tag: "v1.2.3".into(),
        tag_out: false,
        origin_tags: vec![],
        cut_since: None,
        cut_held: 0,
        cut_takes: 0,
        landing_kind: None,
        kind_at_hold: None,
        kind_trail: vec![],
        stopped: None,
        second_cuts: 0,
        cuts: vec![],
        draft_tags: vec![],
        release_state_errors: BTreeMap::new(),
        resumes: vec![],
        release_pause: None,
        scan_pause_error: None,
        heads: vec![],
        item: ("First item.".into(), "first-item".into()),
        matches: |_| true,
        park_refused: None,
        shipped_files: vec!["dashboard/x.js".into()],
        kind: String::new(),
        macs: vec![],
        subject: "First item. What it does.".into(),
        ancestors: vec![],
        replays: vec![],
        waits: vec![],
        rooms: vec![],
        locked: false,
        landing: None,
        doors: vec![],
        pushes: vec![],
        flights: vec![],
        queued: vec![],
        not_last: vec![],
        done_whys: vec![],
        changed: vec![],
        unread_diffs: vec![],
        unread_ranges: vec![],
        changed_ranges: vec![],
        files: vec![],
        parses: vec![],
        written: vec![],
        fix_trees: vec![],
        cargos: vec![],
        busy_slots: 0,
        commits: vec![],
        names: |_| true,
        texts: vec![Some("The item's words.".into())],
        unread_texts: vec![],
        dones: vec![],
        parked_as: None,
        bugs: Some(0),
        ends: vec![],
        prompts: vec![],
        bugs_now: LISTED.iter().map(|f| (f.to_string(), vec![])).collect(),
        blocked: BTreeMap::new(),
        by_hand: BTreeMap::new(),
        freeze: LISTED.iter().map(|f| (f.to_string(), vec![])).collect(),
        gate: None,
        seconds: 0,
        tag_at: None,
        suites: vec![],
        parked: BTreeMap::new(),
        queued_items: BTreeMap::new(),
        passing_tests: vec![],
        topics: vec![],
        not_commits: vec![],
        joined: None,
        dropped_joined: false,
        here_heads: vec![],
        clashes: vec![],
        hand_pushed: vec![],
        cloud_checked: vec![],
        ci_checks: vec![],
        ci_calls: vec![],
        dev_ends: vec![],
        dev_runs: vec![],
        standing_log: vec![],
        symbols_paths: None,
    }
}

pub fn log(unreleased: &str) -> String {
    format!("# Changelog\n\n## Unreleased\n\n{unreleased}\n## v1.2.3\n\n**Added**\n\n- Old.\n")
}

const LISTED: [&str; 1] = ["bugs"];

impl Kit {
    pub fn lists(&mut self, folder: &str, freeze: Option<&[&str]>, now: Option<&[&str]>) {
        let put = |map: &mut BTreeMap<String, Vec<String>>, ids: Option<&[&str]>| match ids {
            Some(ids) => map.insert(
                folder.into(),
                ids.iter().map(std::string::ToString::to_string).collect(),
            ),
            None => map.remove(folder),
        };
        put(&mut self.freeze, freeze);
        put(&mut self.bugs_now, now);
    }
    fn step(&mut self, s: String) {
        self.trail.push(s.clone());
        self.steps.push(s);
    }
    pub fn steps_of(&self, start: &str) -> Vec<&str> {
        self.steps
            .iter()
            .filter(|s| s.starts_with(start))
            .map(String::as_str)
            .collect()
    }
}

pub struct Roles(pub RefCell<Kit>);

impl std::ops::Deref for Roles {
    type Target = RefCell<Kit>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

pub fn with_kit<R>(w: &mut Kit, f: impl FnOnce(&Roles) -> R) -> R {
    let cell = Roles(RefCell::new(std::mem::replace(w, kit())));
    let out = f(&cell);
    *w = cell.0.into_inner();
    out
}

pub struct FakeShipTrain {
    pub joined: RefCell<Vec<String>>,
    pub result: TrainResult,
}

impl FakeShipTrain {
    pub fn shipping(sha: &str) -> Self {
        Self {
            joined: RefCell::new(vec![]),
            result: TrainResult::Shipped {
                sha: sha.to_string(),
            },
        }
    }

    pub fn no_ci() -> Self {
        Self {
            joined: RefCell::new(vec![]),
            result: TrainResult::NoCi,
        }
    }
}

impl TrainLog for FakeShipTrain {}

impl OwnChecks for FakeShipTrain {
    fn proven_on(&self, _main: &str, _stacked: &[StackedCar]) -> Option<StackedCar> {
        None
    }
}

impl TrainWorld for FakeShipTrain {
    fn enqueue(&self, car: &TrainCar) {
        self.joined.borrow_mut().push(car.sha.clone());
    }
    fn dequeue_batch(&self, _max: usize) -> Vec<TrainCar> {
        vec![]
    }
    fn try_lead(&self) -> bool {
        true
    }
    fn release_lead(&self) {}
    fn write_result(&self, _id: &str, _result: &TrainResult) {}
    fn read_result(&self, _id: &str) -> Option<TrainResult> {
        Some(self.result.clone())
    }
    fn fetch_main(&self) -> String {
        String::new()
    }
    fn stack_car(&self, _base: &str, _car: &TrainCar) -> Option<String> {
        None
    }
    fn check_tip(&self, _stacked: &[StackedCar]) -> Result<TrainCheck, RunCancelled> {
        Ok(TrainCheck::Green)
    }
    fn push_tip(&self, _stacked: &[StackedCar]) -> Landed {
        Landed::Refused
    }
    fn mark_shipped(&self, _stacked: &[StackedCar], _sha: &str) {}
    fn sleep(&self, _seconds: u64) {}
    fn now(&self) -> i64 {
        0
    }
    fn stopped(&self) -> bool {
        false
    }
}

pub fn ship(w: &mut Kit, lane: &Lane, sha: &str, given: &str) -> Shipped {
    ship_with_train(w, &FakeShipTrain::no_ci(), lane, sha, given)
}

pub fn ship_with_train(
    w: &mut Kit,
    train: &dyn TrainWorld,
    lane: &Lane,
    sha: &str,
    given: &str,
) -> Shipped {
    with_kit(w, |c| {
        Shipping::new(c, c, c, c, c, c).ship_with_train(train, lane, sha, given)
    })
}

pub fn cargo_check(w: &mut Kit, sha: &str) -> Option<(Vec<String>, String)> {
    with_kit(w, |c| Cargo::check(c, c, c, sha))
}

pub fn covered_check(w: &mut Kit, lane: &str, sha: &str) -> Vec<String> {
    with_kit(w, |c| Covered::check(c, c, lane, sha))
}

pub fn park_run(w: &mut Kit, sha: &str, why: &str, title: &str) -> bool {
    with_kit(w, |c| Park::run(c, c, c, sha, why, title))
}

pub fn push_land(w: &mut Kit, lane: &str, sha: &str, noted: Option<&str>) -> Landing {
    with_kit(w, |c| {
        Push::land(
            c,
            c,
            c,
            c,
            &Who {
                lane,
                noted,
                unchecked: false,
            },
            sha,
        )
    })
}

pub fn push_and_note(w: &mut Kit, lane: &str, sha: &str, noted: Option<&str>) -> Option<String> {
    push_land(w, lane, sha, noted).ok()
}

pub fn push_and_mark(w: &mut Kit, lane: &str, own: &str, sha: &str) -> bool {
    with_kit(w, |c| Push::and_mark(c, c, c, c, lane, own, sha))
}

pub fn hand_push(w: &mut Kit) -> i32 {
    with_kit(w, |c| HandPush::run(c, c, c, c))
}

pub fn release_waits(w: &mut Kit, look: bool) -> Option<String> {
    with_kit(w, |c| ReleaseCut::waits(c, c, c, c, look))
}

pub fn release_cut(w: &mut Kit) {
    with_kit(w, |c| ReleaseCut::left(c, c, c, c));
}

pub fn release_decided(w: &mut Kit) {
    with_kit(w, |c| ReleaseCut::again(c, c, c, c));
}

pub fn release_again(w: &mut Kit) {
    with_kit(w, |c| ReleaseCut::again(c, c, c, c));
}

pub fn release_after_hand_done(w: &mut Kit, lane: &str) {
    with_kit(w, |c| ReleaseCut::after_hand_done(c, lane));
}

pub fn release_left(w: &mut Kit) {
    with_kit(w, |c| ReleaseCut::left(c, c, c, c));
}

pub fn freeze_hold(w: &mut Kit, look: bool) -> Option<String> {
    with_kit(w, |c| Freeze::hold(c, c, c, look))
}

pub fn freeze_reset(w: &mut Kit) {
    with_kit(w, |c| Freeze::reset(c));
}

pub fn flight_resumable(w: &mut Kit, folder: &str) -> Option<Flight> {
    with_kit(w, |c| Flight::resumable(c, c, c, folder))
}

pub fn flight_note_ship(
    w: &mut Kit,
    folder: &str,
    sha: &str,
    title: &str,
    seen: Option<String>,
) -> Option<String> {
    with_kit(w, |c| Flight::note_ship(c, c, folder, sha, title, seen))
}

pub fn flight_mark_shipped(w: &mut Kit, folder: &str, titles: &[String], sha: &str) {
    with_kit(w, |c| Flight::mark_shipped(c, c, c, folder, titles, sha));
}

pub fn flight_mark_pushed_in(w: &mut Kit, own: &str, folders: &[&str], sha: &str) {
    with_kit(w, |c| Flight::mark_pushed_in(c, c, c, own, folders, sha));
}

pub fn flight_follow(w: &mut Kit, folder: &str, sha: &str, title: &str) {
    with_kit(w, |c| {
        Flight::follow(c, c, c, folder, sha, title);
    });
}

pub fn flight_note_pushed_for(w: &mut Kit, folder: &str, record_sha: &str, pushed_sha: &str) {
    with_kit(w, |c| {
        Flight::note_pushed_for(c, c, folder, record_sha, pushed_sha);
    });
}

pub fn flight_is_checked(w: &mut Kit, folder: &str, sha: &str) -> bool {
    with_kit(w, |c| Flight::is_checked(c, folder, sha))
}

pub fn flight_held_behind(w: &mut Kit, folder: &str) -> bool {
    with_kit(w, |c| Flight::held_behind(c, folder))
}

pub fn flight_settle_left(w: &mut Kit, folder: &str) {
    with_kit(w, |c| Flight::settle_left(c, c, c, folder));
}

pub fn flight_record_of(w: &mut Kit, folder: &str, sha: &str) -> Option<Flight> {
    with_kit(w, |c| Flight::record_of(c, c, folder, sha))
}

impl Clock for Roles {
    fn sleep(&self, seconds: u64) {
        self.borrow_mut().slept.push(seconds);
    }
    fn seconds(&self) -> i64 {
        self.borrow().seconds
    }
    fn tag_at(&self) -> Option<i64> {
        self.borrow().tag_at
    }
    fn gate_wait(&self) -> Option<i64> {
        self.borrow().gate
    }
}

struct FakeRun<'a> {
    kit: &'a Roles,
    outcome: CiOutcome,
}

impl CiUnderWay for FakeRun<'_> {
    fn finish(self: Box<Self>, _stop: &dyn Fn() -> bool) -> Result<CiOutcome, RunCancelled> {
        self.kit.borrow_mut().step("ci finish".into());
        Ok(self.outcome)
    }
    fn cancel(self: Box<Self>) {
        self.kit.borrow_mut().step("ci cancel".into());
    }
}

impl CloudChecks for Roles {
    fn cloud_checked(&self, sha: &str) -> bool {
        self.borrow().cloud_checked.iter().any(|on| on == sha)
    }
    fn ci_start(&self, sha: &str, _stop: &dyn Fn() -> bool) -> CiStart<'_> {
        let mut w = self.borrow_mut();
        w.ci_calls.push(sha.to_string());
        if w.ci_checks.is_empty() {
            return Err(NotStarted::Unavailable(String::new()));
        }
        w.step("ci start".into());
        let outcome = w.ci_checks.remove(0);
        Ok(Box::new(FakeRun { kit: self, outcome }))
    }
}

impl Git for Roles {
    fn fetch(&self) {
        self.borrow_mut().step("fetch".into());
    }
    fn main_head(&self) -> String {
        let mut w = self.borrow_mut();
        if w.heads.is_empty() {
            "main0".into()
        } else {
            w.heads.remove(0)
        }
    }
    fn subject(&self, _sha: &str) -> String {
        self.borrow().subject.clone()
    }
    fn newest_tag(&self) -> String {
        self.borrow().tag.clone()
    }
    fn changelog_at(&self, sha: &str) -> String {
        let w = self.borrow();
        w.changelogs
            .iter()
            .find(|(at, _)| at == sha)
            .map_or(&w.changelog, |(_, text)| text)
            .clone()
    }
    fn shipped_since(&self, _sha: &str) -> Vec<String> {
        self.borrow().shipped_files.clone()
    }
    fn is_ancestor(&self, _a: &str, _b: &str) -> bool {
        let mut w = self.borrow_mut();
        if w.ancestors.is_empty() {
            true
        } else {
            w.ancestors.remove(0)
        }
    }
    fn replay(&self, sha: &str) -> Replayed {
        let mut w = self.borrow_mut();
        w.step(format!("replay {sha}"));
        if !w.waits.is_empty() && w.waits.remove(0) {
            return Replayed::WaitsForSource;
        }
        match if w.replays.is_empty() {
            format!("{sha}'")
        } else {
            w.replays.remove(0)
        } {
            moved if moved.is_empty() => Replayed::Failed,
            moved => Replayed::On(moved),
        }
    }
    fn changed_in(&self, range: &str) -> Option<Vec<String>> {
        let w = self.borrow();
        (!w.unread_ranges.iter().any(|unread| unread == range)).then(|| {
            w.changed_ranges
                .iter()
                .find(|(r, _)| r == range)
                .map_or(&w.changed, |(_, files)| files)
                .clone()
        })
    }
    fn push(&self, sha: &str) -> bool {
        let cur = prw_dev::standing::current_path()
            .and_then(|p| prw_dev::standing::Standing::read(&p))
            .map(|s| (s.stage, s.check_kind));
        let mut w = self.borrow_mut();
        if let Some((stage, kind)) = cur {
            w.standing_log.push(("push", stage, kind));
        }
        w.step(format!("push {sha}"));
        if w.pushes.is_empty() {
            true
        } else {
            w.pushes.remove(0)
        }
    }
    fn tag_out(&self, version: &str) -> bool {
        self.borrow().origin_tags.iter().any(|tag| tag == version)
    }
    fn cut(&self, version: &str, sha: &str, behind: bool) -> CutEnd {
        let mut w = self.borrow_mut();
        let suffix = if behind { " (behind)" } else { "" };
        w.step(format!("cut {version} at {sha}{suffix}"));
        if w.tag_out {
            w.tag = version.into();
        }
        if let Some(kind) = w.landing_kind.take() {
            w.kind = kind;
        }
        for _ in 0..std::mem::take(&mut w.second_cuts) {
            drop(w);
            ReleaseCut::left(self, self, self, self);
            w = self.borrow_mut();
        }
        if w.cuts.is_empty() {
            CutEnd::Released
        } else {
            w.cuts.remove(0)
        }
    }
}

impl HandRefusal for Roles {}

impl DraftRelease for Roles {
    fn release_state(&self, version: &str) -> ReleaseState {
        let w = self.borrow();
        if let Some(err) = w.release_state_errors.get(version) {
            ReleaseState::Unknown(err.clone())
        } else if w.draft_tags.iter().any(|tag| tag == version) {
            ReleaseState::Unpublished
        } else {
            ReleaseState::Published
        }
    }
    fn resume_draft(&self, version: &str) -> CutEnd {
        let mut w = self.borrow_mut();
        w.step(format!("resume {version}"));
        let end = if w.resumes.is_empty() {
            CutEnd::Released
        } else {
            w.resumes.remove(0)
        };
        if end == CutEnd::Released {
            w.draft_tags.retain(|tag| tag != version);
        }
        end
    }
}

impl ShipQueue for Roles {
    fn queue_parked(
        &self,
        names: &[String],
        why: &str,
        build: &str,
    ) -> prw_dev::ship::queue::ParkOutcome {
        let mut w = self.borrow_mut();
        for name in names {
            w.step(format!("park {name} · {why} · {build}"));
            if (w.matches)(name) {
                if let Some(refused) = w.park_refused.clone() {
                    return prw_dev::ship::queue::ParkOutcome::Refused(refused);
                }
                let (title, slug) = w.item.clone();
                return prw_dev::ship::queue::ParkOutcome::Parked { title, slug };
            }
        }
        prw_dev::ship::queue::ParkOutcome::NotFound
    }
    fn mark_parked(&self, slug: &str, sha: &str) {
        self.borrow_mut().step(format!("refs/parked/{slug} {sha}"));
    }
    fn queued_as(&self, folder: &str, title: &str) -> bool {
        self.borrow()
            .queued
            .iter()
            .any(|(f, t)| f == folder && t == title)
    }
    fn not_last_part(&self, _folder: &str, title: &str, _ahead: u32) -> bool {
        self.borrow().not_last.iter().any(|t| t == title)
    }
    fn queue_done(&self, folder: &str, title: &str, sha: &str) -> String {
        let mut w = self.borrow_mut();
        w.step(format!("done {folder} {title} {sha}"));
        if w.done_whys.is_empty() {
            String::new()
        } else {
            w.done_whys.remove(0)
        }
    }
    fn queued_now(&self, folder: &str) -> Option<Vec<String>> {
        self.borrow().bugs_now.get(folder).cloned()
    }
    fn unmet_needs(&self, folder: &str) -> Vec<String> {
        self.borrow()
            .blocked
            .get(folder)
            .cloned()
            .unwrap_or_default()
    }
    fn held_by_hand(&self, folder: &str) -> Vec<String> {
        self.borrow()
            .by_hand
            .get(folder)
            .cloned()
            .unwrap_or_default()
    }
    fn freeze(&self, folder: &str) -> Option<Vec<String>> {
        self.borrow().freeze.get(folder).cloned()
    }
    fn keep_freeze(&self, folder: &str, ids: &[String]) {
        self.borrow_mut().freeze.insert(folder.into(), ids.to_vec());
    }
    fn mark_high(&self, folder: &str, ids: &[String]) {
        if !ids.is_empty() {
            self.borrow_mut()
                .step(format!("high {folder} {}", ids.join(" ")));
        }
    }
    fn queue_failures(
        &self,
        sha: &str,
        _log: &str,
        failed: &[String],
        found: Found,
    ) -> QueuedFailures {
        let mut w = self.borrow_mut();
        w.step(format!(
            "queue {} failures of {sha} in tests, {found:?}",
            failed.len()
        ));
        let adds = w.adds.clone();
        w.bugs_now
            .entry("tests".into())
            .or_default()
            .extend(adds.clone());
        for lane in w.unread_once_queued.clone() {
            w.bugs_now.remove(&lane);
        }
        let mut ids = adds;
        for id in &w.matched {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        let skipped = w.skipped_fixes.clone();
        QueuedFailures { ids, skipped }
    }
    fn parked_text(&self, _folder: &str, id: &str) -> Option<(String, String)> {
        self.borrow().parked.get(id).cloned()
    }
    fn queued_text(&self, _folder: &str, id: &str) -> Option<(String, String)> {
        self.borrow().queued_items.get(id).cloned()
    }
}

impl prw_dev::ship::queue::Topics for Roles {
    fn write_topic(&self, name: &str, text: &str) -> bool {
        let mut w = self.borrow_mut();
        let new = !w.topics.iter().any(|(n, _)| n == name);
        if new {
            w.topics.push((name.into(), text.into()));
        }
        new
    }
    fn append_topic(&self, name: &str, text: &str) -> bool {
        let mut w = self.borrow_mut();
        if let Some((_, body)) = w.topics.iter_mut().find(|(n, _)| n == name) {
            body.push_str(text);
            true
        } else {
            false
        }
    }
}

impl LandingTurn for Roles {
    fn enter(&self, what: &str, next: &str) {
        let mut w = self.borrow_mut();
        assert!(
            w.landing.is_none() && !w.locked,
            "the landing lock goes first, once"
        );
        w.step("enter".into());
        w.doors.push((what.into(), next.into()));
        w.landing = w.doors.last().cloned();
    }
    fn leave(&self) {
        let mut w = self.borrow_mut();
        if w.landing.take().is_some() {
            w.step("leave".into());
        }
    }
}

impl CutLock for Roles {
    fn take_cut(&self) -> Result<(), RunsSince> {
        let mut w = self.borrow_mut();
        if let Some(since) = w.cut_since.clone() {
            return Err(RunsSince(since));
        }
        if w.cut_held > 0 {
            return Err(RunsSince("19:34".into()));
        }
        w.cut_held += 1;
        w.cut_takes += 1;
        Ok(())
    }
    fn free_cut(&self) {
        self.borrow_mut().cut_held = 0;
    }
    fn hold_past_stop(&self, what: &str, next: &str) {
        let mut w = self.borrow_mut();
        w.step("hold".into());
        w.kind_trail.push("hold".into());
        w.holds.push((what.into(), next.into()));
        w.locked = true;
        if let Some(kind) = w.kind_at_hold.take() {
            w.kind = kind;
        }
    }
}

impl ScanStop for Roles {
    fn scan_pause(&self, why: &str) -> Result<(), Error> {
        if let Some(err) = self.borrow().scan_pause_error.clone() {
            return Err(Error::Unread(err));
        }
        self.borrow_mut().release_pause = Some((why.trim().to_string(), true));
        Ok(())
    }
    fn lift_scan_pause(&self) {
        let mut w = self.borrow_mut();
        if w.release_pause
            .as_ref()
            .is_some_and(|(_, by_scan)| *by_scan)
        {
            w.release_pause = None;
        }
    }
}

impl SymbolsKeep for Roles {
    fn keep_symbols(&self, version: &str) {
        let paths = self.borrow().symbols_paths.clone();
        if let Some(paths) = paths {
            if let Err(why) =
                prw_dev::ship::symbols::Symbols::keep(&paths.dev_home, &paths.source, version)
            {
                self.say(&format!("  symbols {version}: not kept ({why})"));
            }
        }
    }
}

impl ShipRelease for Roles {
    fn hold(&self, what: &str, next: &str) {
        let stopped = self.borrow().stopped.clone();
        assert_eq!(stopped, None, "the ship lock waits out the whole Stop now");
        self.hold_past_stop(what, next);
    }
    fn let_go(&self) {
        let mut w = self.borrow_mut();
        if std::mem::take(&mut w.locked) {
            w.step("let go".into());
            w.kind_trail.push("let go".into());
        }
    }
    fn say(&self, line: &str) {
        let mut w = self.borrow_mut();
        w.trail.push(format!("said: {line}"));
        w.said.push(line.into());
    }
    fn disk_free(&self) -> f64 {
        if self.borrow().slept.is_empty() {
            3.0
        } else {
            40.0
        }
    }
    fn shipped(&self, sha: &str) {
        self.borrow_mut().step(format!("shipped {sha}"));
    }
    fn kind_left(&self) -> String {
        let mut w = self.borrow_mut();
        w.kind_trail.push("read kind".into());
        w.kind.clone()
    }
    fn keep_kind(&self, kind: &str) {
        let mut w = self.borrow_mut();
        w.kind_trail.push("write kind".into());
        w.kind = kind.into();
    }
    fn keep_failed(&self, version: &str) -> String {
        self.borrow_mut().step(format!("keep the log of {version}"));
        format!("/t/sessions/release-{version}-failed-1146.log")
    }
    fn mac_waits(&self) -> Result<Vec<MacWait>, Error> {
        let mut w = self.borrow_mut();
        let at = if w.macs.len() > 1 {
            w.macs.remove(0)
        } else {
            w.macs.first().cloned().unwrap_or(Ok(vec![]))
        };
        at.map_err(Error::Failed)
    }
    fn wait_for_source(&self) -> bool {
        let (held, landing) = (self.borrow().locked, self.borrow().landing.clone());
        let (what, next) = self.borrow().holds.last().cloned().unwrap_or_default();
        if held {
            self.let_go();
        }
        self.leave();
        let room = {
            let mut w = self.borrow_mut();
            w.step("wait for source".into());
            if w.rooms.is_empty() {
                true
            } else {
                w.rooms.remove(0)
            }
        };
        if let Some((what, next)) = landing.filter(|_| room) {
            self.enter(&what, &next);
        }
        if room && held {
            self.hold(&what, &next);
        }
        room
    }
    fn cargo_steps(
        &self,
        sha: &str,
        checks: &Checks,
        steps: Steps,
        wait: SlotWait,
    ) -> Option<(CargoEnd, String)> {
        let which = match steps {
            Steps::All => "full",
            Steps::Quick => "quick",
            Steps::Rest => "rest",
        };
        let cur = prw_dev::standing::current_path()
            .and_then(|p| prw_dev::standing::Standing::read(&p))
            .map(|s| (s.stage, s.check_kind));
        let crates: String = checks.crates.iter().fold(String::new(), |mut out, c| {
            let _ = write!(out, " {c}");
            out
        });
        let mut w = self.borrow_mut();
        if let Some((stage, kind)) = cur {
            w.standing_log.push(("cargo", stage, kind));
        }
        w.step(format!("cargo {which}{crates} {sha}"));
        if wait == SlotWait::SkipIfBusy && w.busy_slots > 0 {
            return Some((CargoEnd::Skipped, "/t/sessions/cargo.log".into()));
        }
        let bad = if w.cargos.is_empty() {
            vec![]
        } else {
            w.cargos.remove(0)
        };
        Some((CargoEnd::Ran(bad), "/t/sessions/cargo.log".into()))
    }
    fn flight(&self, folder: &str) -> Option<Flight> {
        self.borrow()
            .flights
            .iter()
            .find(|(f, _)| f == folder)
            .map(|(_, record)| record.clone())
    }
    fn set_flight(&self, folder: &str, record: Option<&Flight>) {
        let mut w = self.borrow_mut();
        let pushed = if record.is_some_and(|r| r.pushed) {
            " pushed"
        } else {
            ""
        };
        w.step(format!(
            "flight {folder} {}{pushed}",
            record.map_or("none".to_string(), |r| r.titles.join(" · "))
        ));
        w.flights.retain(|(f, _)| f != folder);
        w.flights
            .extend(record.map(|r| (folder.to_string(), r.clone())));
    }
    fn suite(&self, sha: &str) -> Suite {
        let mut w = self.borrow_mut();
        w.step(format!("suite at {sha}"));
        if w.suites.is_empty() {
            Suite::Green
        } else {
            w.suites.remove(0)
        }
    }
    fn test_passes(&self, _sha: &str, tests: &[String]) -> bool {
        let w = self.borrow();
        !tests.is_empty() && tests.iter().all(|t| w.passing_tests.contains(t))
    }
}

impl DevParts for Roles {
    fn dev_parts(&self, sha: &str, parts: &[&str]) -> DevEnd {
        let mut w = self.borrow_mut();
        w.dev_runs.push(format!("{} {sha}", parts.join(" ")));
        if w.dev_ends.is_empty() {
            DevEnd::Passed
        } else {
            w.dev_ends.remove(0)
        }
    }
}

impl ShipJoins for Roles {
    fn joined(&self, _title: &str) -> Option<String> {
        self.borrow().joined.clone()
    }
    fn add_joined(&self, _title: &str, text: &str) {
        let mut w = self.borrow_mut();
        match &mut w.joined {
            Some(existing) => {
                existing.push('\n');
                existing.push_str(text.trim_end());
            }
            None => {
                w.joined = Some(text.trim_end().to_string());
            }
        }
    }
    fn close_joins(&self, _title: &str) -> Option<String> {
        let mut w = self.borrow_mut();
        if w.joined.is_none() {
            w.step("close joins".into());
        }
        w.joined.clone()
    }
    fn open_joins(&self, _title: &str) {
        self.borrow_mut().step("open joins".into());
    }
    fn drop_joined(&self, _title: &str) {
        let mut w = self.borrow_mut();
        w.joined = None;
        w.dropped_joined = true;
    }
}

impl ShipWorld for Roles {
    fn is_commit(&self, sha: &str) -> bool {
        !self.borrow().not_commits.iter().any(|word| word == sha)
    }
    fn changed(&self, sha: &str) -> Option<Vec<String>> {
        let w = self.borrow();
        (!w.unread_diffs.iter().any(|unread| unread == sha)).then(|| w.changed.clone())
    }
    fn file_at(&self, _sha: &str, path: &str) -> Option<String> {
        self.borrow()
            .files
            .iter()
            .find(|(file, _)| file == path)
            .map(|(_, text)| text.clone())
    }
    fn parse(&self, path: &str, _text: &str) -> Parsed {
        let mut w = self.borrow_mut();
        w.step(format!("parse {path}"));
        if w.parses.is_empty() {
            Parsed {
                ok: true,
                ..Parsed::default()
            }
        } else {
            w.parses.remove(0)
        }
    }
    fn write(&self, path: &str, text: &str) {
        self.borrow_mut().written.push((path.into(), text.into()));
    }
    fn log_of(&self, kind: &str, sha: &str) -> String {
        format!("/t/sessions/{kind}-{}.log", &sha[..sha.len().min(7)])
    }
    fn fix_tree(&self, sha: &str) -> bool {
        let mut w = self.borrow_mut();
        w.step(format!("fix tree {sha}"));
        if w.fix_trees.is_empty() {
            true
        } else {
            w.fix_trees.remove(0)
        }
    }
    fn cargo(&self, sha: &str, _log: &str, checks: &Checks, _steps: Steps) -> Vec<String> {
        let guard = if !checks.app && checks.guard {
            " guard"
        } else {
            ""
        };
        let crates: String = checks.crates.iter().fold(String::new(), |mut out, c| {
            let _ = write!(out, " {c}");
            out
        });
        let mut w = self.borrow_mut();
        w.step(format!("cargo{guard}{crates} {sha}"));
        if w.cargos.is_empty() {
            vec![]
        } else {
            w.cargos.remove(0)
        }
    }
    fn base_commits(&self, _sha: &str) -> Vec<Commit> {
        self.borrow().commits.clone()
    }
    fn names_item(&self, subject: &str) -> bool {
        (self.borrow().names)(subject)
    }
    fn item_text(&self, _title: &str) -> ItemText {
        let mut w = self.borrow_mut();
        let text = look(&mut w.texts, None);
        let unread = look(&mut w.unread_texts, false);
        match text {
            Some(text) => ItemText::Text(text),
            None if unread => ItemText::Unreadable,
            None => ItemText::Gone,
        }
    }
    fn item_done(&self, _title: &str, _sha: &str) -> bool {
        look(&mut self.borrow_mut().dones, false)
    }
    fn parked_slug(&self, _title: &str) -> Option<String> {
        self.borrow().parked_as.clone()
    }
    fn bugs_queued(&self) -> Option<usize> {
        self.borrow().bugs
    }
    fn fix_session(
        &self,
        prompt: &str,
        retry: bool,
        sha: &str,
        _title: &str,
        _seen: Option<&str>,
    ) -> SessionEnd {
        let mut w = self.borrow_mut();
        w.step(format!(
            "{} session on {sha}",
            if retry { "retry" } else { "fix" }
        ));
        w.prompts.push(prompt.into());
        if w.ends.is_empty() {
            ended("", "")
        } else {
            w.ends.remove(0)
        }
    }
}

impl Checkout for Roles {
    fn head(&self) -> String {
        let mut w = self.borrow_mut();
        w.step("head".into());
        look(&mut w.here_heads, "item".into())
    }
    fn rebase(&self) -> Result<(), Vec<String>> {
        let mut w = self.borrow_mut();
        w.step("rebase".into());
        if w.clashes.is_empty() {
            return Ok(());
        }
        let clash = w.clashes.remove(0);
        if clash.is_empty() {
            Ok(())
        } else {
            Err(clash)
        }
    }
    fn push(&self, sha: &str) -> Result<(), prw_dev::error::Error> {
        let mut w = self.borrow_mut();
        w.step("push HEAD".into());
        if !w.pushes.is_empty() && !w.pushes.remove(0) {
            return Err(prw_dev::error::Error::Refused(REFUSED.into()));
        }
        w.hand_pushed.push(sha.into());
        Ok(())
    }
}
