use crate::common::traced;
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::loops::gatewait::GateWait;
use prw_dev::loops::passworld::{
    LoopEnd, PassWorld, Tries, BETWEEN, GATE_WAIT, IDLE_WAIT, LOCK_WAIT, NEW_CODE,
};
use prw_dev::loops::pick::Pick;
use prw_dev::loops::plan::{Ask, PlanBuild};
use prw_dev::loops::tools::{Built, ToolsLoop, ToolsWorld, Tree, AGAIN_WAIT};
use prw_dev::loops::toolstree::Unfinished;
use prw_dev::session::end::Cutoff;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::waits::LOOK;
use prw_dev::session::End;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

const T: &str = "/c/pr-watch/dev";
const WT: &str = "/c/pr-watch-work/tools";
const ITEM: &str = "First item.";
const BRANCH: &str = "tools/first-item";
const PART: &str = "/t/state/items/tools-x.item";
const PLAN: &str = "/t/state/plans/tools-first-item.md";
const TREE: Tree = Tree {
    wt: WT,
    branch: BRANCH,
    head: "wthead0000",
};
const STARTED: &str = "started: the queue folder";
const SECOND: &str = "Second item.";
const EMPTY: &str = "the tools' queue is empty: waiting for an item";

#[derive(Default)]
struct Env {
    no_tree: bool,
    agy: bool,
}

#[derive(Default)]
enum Parked {
    #[default]
    None,
    Rebases(String),
    Clashes(String),
}

#[derive(Default, PartialEq)]
enum Wrote {
    #[default]
    Nothing,
    Commits,
}

#[derive(Default)]
struct Kit {
    steps: Vec<String>,
    stops: Vec<prw_dev::standing::Stop>,
    said: Vec<String>,
    turned: Vec<String>,
    grooms: Vec<Vec<String>>,
    flights: Vec<String>,
    tasks: Vec<String>,
    asks: Vec<(String, Ask)>,
    slept: u64,
    part: String,
    items: Vec<Option<Pick>>,
    req: Option<Pick>,
    unread: Vec<String>,
    news: Vec<Vec<String>>,
    sessions: Vec<End>,
    stop_after: usize,
    gates: Vec<bool>,
    locks: Vec<String>,
    rooms: Vec<String>,
    gate_files: Vec<String>,
    env: Env,
    branches: Vec<String>,
    stopping: bool,
    restart_looks: u32,
    idling: bool,
    codes: Vec<String>,
    restarts: u32,
    pause_at: String,
    wait: String,
    on_sleep: Option<fn(&mut Kit)>,
    on_ready: Option<fn(&mut Kit) -> prw_dev::session::waits::Ready>,
    pictures: Vec<bool>,
    pictured: Vec<String>,
    held_asks: Vec<String>,
    refuse_claims: usize,
    shared: Option<(Claims, u32)>,
    over: Option<u32>,
    left: bool,
    parked: Parked,
    wrote: Wrote,
    ship_answer: Option<String>,
    built_before_answer: Option<()>,
    unready_why: Option<String>,
    park_unpushed_fails: Option<()>,
}

type Claims = Rc<RefCell<BTreeMap<u32, String>>>;

const NAP_READS: usize = (IDLE_WAIT / LOOK) as usize;

fn napping(items: Vec<Option<Pick>>) -> Vec<Option<Pick>> {
    items
        .into_iter()
        .flat_map(|item| {
            let naps = if item.is_none() { NAP_READS } else { 0 };
            std::iter::once(item).chain(std::iter::repeat_n(None, naps))
        })
        .collect()
}

fn kit() -> Kit {
    Kit {
        codes: vec!["a".into()],
        ..Kit::default()
    }
}

fn ended(result: &str, model: &str) -> End {
    let none = LimitWait {
        seconds: 1800,
        again: "again in 30 min".into(),
    };
    End {
        result: result.into(),
        answer: "/t/sessions/a.txt".into(),
        limited: false,
        offline: false,
        cutoff: Cutoff::default(),
        limit_wait: none,
        model: model.into(),
        stopped: false,
        ..End::default()
    }
}

fn ready_end() -> End {
    ended("READY abc First item.", "opus")
}

fn next<T>(looks: &mut Vec<T>) -> Option<T> {
    (!looks.is_empty()).then(|| looks.remove(0))
}

fn sized(title: &str, size: &str) -> Pick {
    Pick {
        name: "x.json".into(),
        title: title.into(),
        text: format!("**{title}** *({size} · bug)*"),
        size: size.into(),
        ..Pick::default()
    }
}

fn small() -> Pick {
    sized(ITEM, "S")
}

fn asked() -> Pick {
    Pick {
        name: "b.json".into(),
        ..sized("Asked.", "S")
    }
}

impl Kit {
    fn step(&mut self, step: String) {
        self.steps.push(step);
        assert!(
            self.steps.len() < 5000,
            "a step taken over and over: {:?}",
            &self.steps[self.steps.len() - 6..]
        );
    }

    fn at(&self, start: &str) -> usize {
        self.steps
            .iter()
            .position(|step| step.starts_with(start))
            .unwrap_or_else(|| panic!("no step {start}: {:?}", self.steps))
    }

    fn count(&self, step: &str) -> usize {
        self.steps.iter().filter(|s| *s == step).count()
    }

    fn sessions_ran(&self) -> Vec<&str> {
        self.steps
            .iter()
            .filter(|s| s.starts_with("session"))
            .map(String::as_str)
            .collect()
    }

    fn says(&self, line: &str) -> bool {
        self.said.iter().any(|said| said == line)
    }

    fn taken(&self, title: &str) -> bool {
        self.shared.as_ref().is_some_and(|(claims, me)| {
            claims
                .borrow()
                .iter()
                .any(|(who, held)| who != me && held == title)
        })
    }
}

impl PassWorld for Kit {
    fn say(&mut self, line: &str) {
        self.said.push(line.into());
    }
    fn sleep(&mut self, seconds: u64) {
        self.slept += seconds;
        if let Some(then) = self.on_sleep {
            then(self);
        }
    }
    fn came(&mut self) -> bool {
        self.stopping
    }
    fn restart_held(&mut self) -> bool {
        let held = self.restart_looks > 0;
        self.restart_looks = self.restart_looks.saturating_sub(1);
        held
    }
    fn unstop(&mut self) {
        self.step("unstop".into());
    }
    fn gate(&mut self) -> bool {
        next(&mut self.gates).unwrap_or(true)
    }
    fn week_full(&mut self) -> bool {
        false
    }
    fn room(&mut self) -> String {
        next(&mut self.rooms).unwrap_or_default()
    }
    fn now(&mut self) -> Zoned {
        now()
    }
    fn gate_file(&mut self) -> String {
        next(&mut self.gate_files).unwrap_or_default()
    }
    fn lock(&mut self) -> String {
        next(&mut self.locks).unwrap_or_default()
    }
    fn idle(&mut self) -> bool {
        self.idling
    }
    fn set_idle(&mut self, on: bool) {
        self.idling = on;
    }
    fn pause_mark(&mut self) -> String {
        self.pause_at.clone()
    }
    fn wait_now(&mut self) -> String {
        self.wait.clone()
    }
    fn waiting(&mut self, why: &str) {
        self.wait = why.into();
    }
    fn code(&mut self) -> String {
        if self.codes.len() > 1 {
            self.codes.remove(0)
        } else {
            self.codes[0].clone()
        }
    }
    fn restart_me(&mut self) {
        self.restarts += 1;
    }
    fn standing_stop(&mut self, stop: prw_dev::standing::Stop) {
        self.stops.push(stop);
    }
}

impl ToolsWorld for Kit {
    fn t(&self) -> String {
        T.into()
    }
    fn wt(&self) -> String {
        WT.into()
    }
    fn flight(&mut self, args: &[&str]) {
        self.flights.push(args.join(" "));
    }
    fn review_prompt(&mut self) -> String {
        "REVIEWPROMPT\n".into()
    }
    fn review_on(&mut self, size: &str) -> String {
        (if size == "M" {
            "opus high off"
        } else {
            "fable high off"
        })
        .into()
    }
    fn session(&mut self, task: &str, label: &str, size: &str, _item: &str, ask: &Ask) -> End {
        self.step(format!("session {label}"));
        self.tasks.push(task.into());
        self.asks.push((size.into(), ask.clone()));
        if self.stop_after == self.tasks.len() {
            self.stopping = true;
        }
        next(&mut self.sessions).unwrap_or_else(|| ended("", "opus"))
    }
    fn read(&mut self, path: &str) -> String {
        if std::path::Path::new(path)
            .extension()
            .is_some_and(|e| e == "item")
        {
            return self.part.clone();
        }
        if std::path::Path::new(path)
            .extension()
            .is_some_and(|e| e == "md")
        {
            "THE PLAN".into()
        } else {
            String::new()
        }
    }
    fn head(&mut self, dir: &str) -> String {
        if dir == WT {
            "wthead0000"
        } else {
            "main000000"
        }
        .into()
    }
    fn part_path(&mut self, _item: &str, _n: u32) -> String {
        PART.into()
    }
    fn drop_part(&mut self, _item: &str, _n: u32) {
        self.part.clear();
    }
    fn leave_build(&mut self, branch: &str, how: Unfinished) {
        self.step(format!("leave {branch} {how:?}"));
        if self.wrote == Wrote::Commits {
            self.branches.push(branch.into());
        }
    }
    fn built_before(&mut self, item: &str, branch: &str) -> bool {
        if self.built_before_answer.is_some() {
            self.step(format!("built before {item} {branch}"));
            true
        } else {
            false
        }
    }
    fn unready(&mut self, _branch: &str) -> Option<String> {
        self.unready_why.clone()
    }
    fn name_part(&mut self, item: &str) {
        self.step(format!("name part {item}"));
    }
    fn ship_beside(&mut self, sha: &str, title: &str, lifted: bool) -> String {
        self.step(format!("ship {sha} {title} {lifted}"));
        if self.req.as_ref().is_some_and(|req| req.title == title) {
            self.req = None;
        }
        self.ship_answer.clone().unwrap_or_else(|| "shipped".into())
    }
    fn park_unpushed(&mut self, sha: &str, title: &str) -> bool {
        self.step(format!("park unpushed {sha} {title}"));
        self.park_unpushed_fails.is_none()
    }
    fn finish_land(&mut self, branch: &str, shipped: bool) {
        self.step(format!("finish {branch} {shipped}"));
    }
    fn park_item(&mut self, item: &str, branch: &str, why: &str) {
        self.step(format!("park {item} {branch} · {why}"));
    }
    fn stopped_parked(&mut self, item: &str, branch: &str) {
        self.step(format!("stopped parked {item} {branch}"));
    }
    fn settle_live(&mut self) {
        self.step("settle live".into());
    }
    fn off_subscription(&mut self) -> bool {
        self.env.agy
    }
    fn groom(&mut self, added: &[String]) {
        self.step("groom".into());
        self.grooms.push(added.to_vec());
    }
    fn turn(&mut self, item: &str) {
        self.turned.push(item.into());
    }
    fn first_item(&mut self) -> Option<Pick> {
        let free = (0..self.items.len()).find(|at| {
            !self.items[*at]
                .as_ref()
                .is_some_and(|pick| self.taken(&pick.title))
        });
        let Some(at) = free else {
            self.stopping = true;
            return None;
        };
        self.items.remove(at)
    }
    fn first_lifted(&mut self) -> Option<Pick> {
        self.req.clone()
    }
    fn picture_ready(&mut self, pick: &Pick) -> bool {
        self.pictured.push(pick.title.clone());
        self.held_asks.push(format!("picture {}", pick.title));
        next(&mut self.pictures).unwrap_or(true)
    }
    fn unread_line(&mut self) -> String {
        next(&mut self.unread).unwrap_or_default()
    }
    fn new_items(&mut self) -> Vec<String> {
        next(&mut self.news).unwrap_or_default()
    }
    fn branch_exists(&mut self, branch: &str) -> bool {
        self.branches.iter().any(|kept| kept == branch)
    }
    fn fresh_tree(&mut self, branch: &str) -> bool {
        self.step(format!("fresh tree {branch}"));
        !self.env.no_tree
    }
    fn prompt(&mut self) -> String {
        "PROMPT\n".into()
    }
    fn plan_prompt(&mut self) -> String {
        "PLANPROMPT\n".into()
    }
    fn plan_file(&mut self, slug: &str) -> String {
        format!("/t/state/plans/tools-{slug}.md")
    }
    fn plan_path(&mut self, slug: &str) -> String {
        self.plan_file(slug)
    }
    fn write(&mut self, _path: &str, _text: &str) {}
    fn touched(&mut self, _from: &str, _to: &str, _paths: &[String]) -> Option<Vec<String>> {
        Some(vec![])
    }
    fn ready(&mut self) -> prw_dev::session::waits::Ready {
        self.on_ready.map_or(
            prw_dev::session::waits::Ready::Go { waited: false },
            |ready| ready(self),
        )
    }
    fn hold_while(&mut self) {
        self.step("hold while".into());
    }
    fn claim(&mut self, item: &str) -> bool {
        self.held_asks.push(format!("claim {item}"));
        if !item.is_empty() && self.refuse_claims > 0 {
            self.refuse_claims -= 1;
            return false;
        }
        let Some((claims, me)) = &self.shared else {
            return true;
        };
        let taken = !item.is_empty()
            && claims
                .borrow()
                .iter()
                .any(|(who, held)| who != me && held == item);
        if !taken {
            claims.borrow_mut().insert(*me, item.to_string());
        }
        !taken
    }
    fn over(&mut self) -> Option<u32> {
        self.over
    }
    fn leave(&mut self) {
        self.left = true;
    }
    fn parked_build(&mut self, _item: &str) -> Option<String> {
        match &self.parked {
            Parked::None => None,
            Parked::Rebases(sha) | Parked::Clashes(sha) => Some(sha.clone()),
        }
    }
    fn rebase_parked(&mut self, branch: &str, sha: &str) -> bool {
        self.step(format!("rebase parked {branch} {sha}"));
        matches!(self.parked, Parked::Rebases(_))
    }
}

fn now() -> Zoned {
    date(2026, 10, 20)
        .at(11, 10, 0, 0)
        .to_zoned(TimeZone::system())
        .unwrap()
}

fn stop(w: &mut Kit) {
    w.stopping = true;
}

#[test]
fn stop_ends_the_loop_at_its_top() {
    let mut w = kit();
    w.stopping = true;
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.said, [STARTED, "stopped (STOP-tools file)"]);
    assert_eq!(w.steps, ["settle live", "unstop"]);
    assert_eq!(w.tasks, Vec::<String>::new());
}

#[test]
fn an_item_is_built_then_landed() {
    let mut w = kit();
    w.items = vec![Some(small())];
    w.sessions = vec![ready_end()];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.steps[..5],
        [
            "settle live",
            "groom",
            "fresh tree tools/first-item",
            "session build",
            "hold while"
        ]
    );
    assert_eq!(
        w.flights[0],
        format!("build --item {ITEM} --branch {BRANCH} --by runner")
    );
    assert!(w.says(&format!("start: {ITEM}")));
    assert_eq!(w.turned, [ITEM]);
    assert_eq!(
        w.tasks,
        [TREE.build_prompt("PROMPT\n", ITEM, &Tree::item_note(T, "x.json", PART))]
    );
    assert_eq!(w.asks, [("S".to_string(), Ask::default())]);
    assert_eq!(w.count(&format!("finish {BRANCH} true")), 1);
}

#[test]
fn a_session_that_asks_parks_its_item() {
    for (result, why) in [
        (
            "PARKED the look is not settled",
            "the build session says: the look is not settled",
        ),
        ("", "the build session did not finish (no result line)"),
    ] {
        let mut w = kit();
        w.sessions = vec![ended(result, "opus")];
        assert_eq!(ToolsLoop::build_item(&mut w, &small(), false), Built::Built);
        assert_eq!(
            w.count(&format!("park {ITEM} {BRANCH} · {why}")),
            1,
            "{why}"
        );
        assert!(!w.steps.iter().any(|step| step.starts_with("ship ")));
    }
}

#[test]
fn a_cut_off_build_leaves_its_work_and_the_item_starts_afresh() {
    let mut w = kit();
    w.wrote = Wrote::Commits;
    w.items = vec![Some(small()), Some(small()), Some(small())];
    let limit = LimitWait {
        seconds: 1500,
        again: "again at 20:51 (the limit resets 20:50)".into(),
    };
    w.sessions = vec![
        End {
            limited: true,
            limit_wait: limit,
            ..ended("", "opus")
        },
        End {
            offline: true,
            ..ended("", "opus")
        },
        ready_end(),
    ];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    let again: Vec<&String> = w
        .said
        .iter()
        .filter(|line| line.contains(": the same item again"))
        .collect();
    assert_eq!(
        again,
        [
            "  the account's usage limit: the same item again at 20:51 (the limit resets 20:50)",
            "  the network or the API is down: the same item again in 30 min"
        ]
    );
    let builds: Vec<&String> = w
        .steps
        .iter()
        .filter(|step| {
            ["fresh tree", "leave", "finish"]
                .iter()
                .any(|start| step.starts_with(start))
        })
        .collect();
    assert_eq!(
        builds,
        [
            "fresh tree tools/first-item",
            "leave tools/first-item CutOff",
            "fresh tree tools/first-item-2",
            "leave tools/first-item-2 CutOff",
            "fresh tree tools/first-item-3",
            "finish tools/first-item-3 true",
        ]
    );
    assert_eq!(
        w.flights.iter().filter(|flight| *flight == "clear").count(),
        2
    );
    assert_eq!(w.slept, 1500 + AGAIN_WAIT + 3 * 30);

    let mut login = kit();
    login.items = vec![Some(small()), Some(small())];
    login.sessions = vec![
        End {
            cutoff: Cutoff {
                login: true,
                ..Cutoff::default()
            },
            ..ended("", "opus")
        },
        ready_end(),
    ];
    assert_eq!(ToolsLoop::run(&mut login), LoopEnd::Stopped);
    assert!(login.says("  the login failed: the same item again once it works"));
    assert_eq!(login.count("leave tools/first-item CutOff"), 1);
    assert_eq!(login.slept, 2 * 30);
}

#[test]
fn a_branch_a_parked_item_keeps_is_never_taken_again() {
    let mut w = kit();
    w.branches = vec![BRANCH.into(), "tools/first-item-2".into()];
    w.sessions = vec![ready_end()];
    assert_eq!(ToolsLoop::build_item(&mut w, &small(), false), Built::Built);
    assert_eq!(w.count("fresh tree tools/first-item-3"), 1);
    assert_eq!(
        w.flights[0],
        format!("build --item {ITEM} --branch tools/first-item-3 --by runner")
    );
    assert!(w.tasks[0].contains(", on branch tools/first-item-3, made from main"));
    assert_eq!(w.count("finish tools/first-item-3 true"), 1);
}

#[test]
fn another_mac_holds_the_lock() {
    let run = |locks: &[&str]| {
        let mut w = kit();
        w.items = vec![Some(small())];
        w.locks = locks.iter().map(std::string::ToString::to_string).collect();
        w.sessions = vec![ready_end()];
        assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
        w
    };
    let other = "another Mac runs the builds: mac-b since 09:40";
    let (free, w) = (run(&[]), run(&[other, other]));
    assert_eq!(
        w.said[1..3],
        [other, "the lock on origin is this Mac's: builds go on"]
    );
    let work = |k: &Kit| {
        k.steps
            .iter()
            .filter(|step| *step != "settle live")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(work(&w), work(&free));
    assert_eq!(w.slept, free.slept + 2 * LOCK_WAIT);
}

#[test]
fn a_high_item_waits_at_a_shut_gate_and_starts_when_it_opens() {
    let mut w = kit();
    w.gates = vec![false];
    w.req = Some(asked());
    w.items = vec![Some(small())];
    w.sessions = vec![ended("READY abc Asked.", "opus")];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    let line = |words: &str| {
        w.said
            .iter()
            .position(|said| said.starts_with(words))
            .unwrap_or_else(|| panic!("not said: {words}"))
    };
    let (paused, start) = (line("paused by the usage gate"), line("start: Asked."));
    assert!(
        paused < start && !w.said.iter().any(|s| s.contains("gate open")),
        "the high item waits for the gate like any other: {:?}",
        w.said
    );
    assert!(w.slept >= GATE_WAIT);
    assert!(w.at("session build") < w.at("ship wthead0000 Asked."));
    assert_eq!(w.req, None);
    assert!(
        !w.said
            .iter()
            .any(|said| said.contains("past the shut usage gate")),
        "nothing says a high item goes past the gate"
    );

    let mut open = kit();
    open.req = Some(asked());
    open.sessions = vec![ended("READY abc Asked.", "opus")];
    assert_eq!(ToolsLoop::run(&mut open), LoopEnd::Stopped);
    assert!(!open
        .said
        .iter()
        .any(|said| said.starts_with("paused by the usage gate")));
    assert!(open.said.iter().any(|said| said == "start: Asked."));

    let mut agy = kit();
    (agy.env.agy, agy.gates, agy.req) = (true, vec![false], Some(asked()));
    agy.sessions = vec![ended("READY abc Asked.", "opus")];
    assert_eq!(ToolsLoop::run(&mut agy), LoopEnd::Stopped);
    assert!(
        agy.said.iter().any(|said| said == "start: Asked.")
            && agy
                .said
                .iter()
                .any(|said| said.starts_with("paused by the usage gate"))
    );

    let mut cut = kit();
    cut.req = Some(asked());
    cut.sessions = vec![End {
        limited: true,
        ..ended("", "opus")
    }];
    cut.stop_after = 1;
    ToolsLoop::run(&mut cut);
    assert_eq!(cut.req, Some(asked()));

    let mut held = kit();
    held.req = Some(asked());
    held.pause_at = "b\n".into();
    held.on_sleep = Some(stop);
    assert_eq!(ToolsLoop::run(&mut held), LoopEnd::Stopped);
    assert!(held.says("waits: reached your Pause here before \"Asked.\""));
    assert_eq!(held.wait, "reached your Pause here before \"Asked.\"");
    assert!(!held.says("start: Asked."));
    assert_eq!(held.req, Some(asked()));
}

#[test]
fn a_mark_made_during_the_wait_goes_first() {
    for marked in [true, false] {
        let mut w = kit();
        w.items = vec![Some(small())];
        w.sessions = vec![ready_end()];
        w.stop_after = 1;
        if marked {
            w.on_ready = Some(|w| {
                w.req = Some(asked());
                prw_dev::session::waits::Ready::Go { waited: false }
            });
        }
        ToolsLoop::run(&mut w);
        let first = w
            .said
            .iter()
            .find(|said| said.starts_with("start: "))
            .unwrap();
        assert_eq!(
            first,
            if marked {
                "start: Asked."
            } else {
                "start: First item."
            }
        );
    }
}

#[test]
fn no_worktree_stops_the_loop() {
    let mut w = kit();
    w.items = vec![Some(small())];
    w.env.no_tree = true;
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopping);
    assert_eq!(
        w.said.last().unwrap(),
        &format!("stopping: no worktree at {WT} for {BRANCH} (see queue.log)")
    );
    assert_eq!(w.tasks, Vec::<String>::new());
}

#[test]
fn a_lane_off_the_subscription_still_asks_the_gate() {
    let mut w = kit();
    w.env.agy = true;
    w.items = vec![None, None];
    w.gates = vec![false];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert!(w
        .said
        .iter()
        .any(|said| said.starts_with("paused by the usage gate")));
    assert!(w.gates.is_empty(), "the gate was asked");
}

#[test]
fn a_shut_gate_waits() {
    let shut = |room: &str, files: &[&str]| {
        let mut w = kit();
        w.items = napping(vec![None, None]);
        w.gates = vec![false];
        w.rooms = vec![room.to_string()];
        w.gate_files = files.iter().map(std::string::ToString::to_string).collect();
        assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
        w
    };
    let w = shut("", &[]);
    assert_eq!(
        w.said[1..3],
        [
            "paused by the usage gate; looking again in 30 min, or as soon as the gate changes",
            EMPTY
        ]
    );
    assert_eq!(w.said.len(), 5);
    assert_eq!(w.slept, GATE_WAIT + 2 * IDLE_WAIT);
    assert_eq!(w.wait, "");

    let room = shut("11:31", &[]);
    assert_eq!(
        room.said[1],
        "paused by the usage gate; looking again about 11:32, or as soon as the gate changes"
    );
    assert_eq!(room.slept, 22 * 60 + 2 * IDLE_WAIT);

    let changed = shut("", &["{\"on\":true}", "{\"on\":false}"]);
    assert_eq!(changed.said[2], "gate changed: going on");
    assert_eq!(changed.slept, 30 + 2 * IDLE_WAIT);
}

#[test]
fn an_item_that_does_not_move_stops_the_loop() {
    let mut w = kit();
    w.items = vec![Some(small()), Some(small()), Some(small())];
    w.sessions = vec![ended("PARKED x", "opus"), ended("PARKED x", "opus")];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopping);
    assert_eq!(
        w.said.last().unwrap(),
        &format!("no progress on \"{ITEM}\" twice: stopping")
    );
    assert_eq!(w.sessions_ran().len(), 2);

    let mut parts = kit();
    parts.items = (0..4)
        .map(|n| {
            Some(Pick {
                text: format!("{ITEM} Part {n} built."),
                ..small()
            })
        })
        .collect();
    parts.sessions = (0..4).map(|_| ended("PARKED x", "opus")).collect();
    assert_eq!(ToolsLoop::run(&mut parts), LoopEnd::Stopped);
    assert_eq!(parts.sessions_ran().len(), 4);
    assert!(!parts
        .said
        .iter()
        .any(|said| said.starts_with("no progress")));
}

#[test]
fn a_stop_while_paused_starts_no_session() {
    let mut w = kit();
    w.items = vec![Some(small())];
    w.on_ready = Some(|w| {
        w.stopping = true;
        prw_dev::session::waits::Ready::Ended
    });
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.tasks, Vec::<String>::new());
    assert!(!w.steps.iter().any(|step| step.starts_with("fresh tree")));
}

#[test]
fn a_ticket_session_holds_the_landing() {
    let mut w = kit();
    w.items = vec![Some(small())];
    w.sessions = vec![ready_end()];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert!(w.at("session build") < w.at("hold while") && w.at("hold while") < w.at("ship "));

    let mut parked = kit();
    parked.sessions = vec![ended("PARKED x", "opus")];
    ToolsLoop::build_item(&mut parked, &small(), false);
    assert_eq!(parked.count("hold while"), 0);
}

#[test]
fn the_prompts_are_nodes_word_for_word() {
    let pair = " Your item's text: /c/pr-watch/dev/queue/tools/x.json (read only; a pair: its words are in /c/pr-watch/dev/queue/items/x.md)";
    assert_eq!(
        TREE.build_prompt("PROMPT\n", ITEM, &Tree::item_note(T, "x.json", PART)),
        format!("PROMPT\n\nRUNNER NOTE: your folder is /c/pr-watch-work/tools, on branch tools/first-item, made from main at wthead0. Your item: First item.{pair}; to change it (a part built, a new title) write its whole new text to /t/state/items/tools-x.item.")
    );
    let plan = "PLANPROMPT\n\nRUNNER NOTE: you plan for the tools runner: the tools are the pr-watch repo's dev/ folder; your folder is /c/pr-watch-work/tools, on branch tools/first-item, made from main at wthead0 (read in it; edit and commit nothing). In place of BUILDING.md and DECISIONS.md read docs/development/dev-tools.md and dev/specs/ for your item; the item's own text is in its file in the queue folder (named below; read it, never change it). Never touch the live folder, its state/ or sessions/ (the plan file below is the one thing you write there). Write the plan to /t/state/plans/tools-first-item.md.";
    assert_eq!(
        TREE.plan_prompt(
            "PLANPROMPT\n",
            PLAN,
            "",
            ITEM,
            &Tree::item_note(T, "x.json", "")
        ),
        format!("{plan} Your item: First item.{pair}.")
    );
    assert_eq!(
        TREE.plan_prompt("PLANPROMPT\n", PLAN, "no such file", ITEM, &Tree::item_note(T, "x.item", "")),
        format!("{plan} The build found your last plan wrong: no such file. Correct the plan. Your item: First item. Your item's text: /c/pr-watch/dev/queue/tools/x.item (read only).")
    );
    assert_eq!(Tree::item_note("/c/dev", "x.item", "/p"), " Your item's text: /c/dev/queue/tools/x.item (read only); to change it (a part built, a new title) write its whole new text to /p.");
    assert_eq!(Tree::item_note("/c/dev", "", ""), "");
    assert_eq!(
        PlanBuild::note("THE PLAN", "PARKED "),
        "\n\nPLAN NOTE (the maintainer, 2026-10-15: smaller models build well from a clear plan): a plan session wrote this plan for your item. Build exactly this plan, test first, and read only what it names. A step that cannot work as written (a file or function that is not there, a test that cannot fail first, a change that breaks another test): end PARKED plan wrong: <why, in one line>. The plan:\n\nTHE PLAN"
    );
}

#[test]
fn an_m_item_is_planned_first() {
    let mut w = kit();
    w.part = "a part left by a build cut short".into();
    w.sessions = vec![
        ended(&format!("READY {PLAN}"), "opus"),
        ready_end(),
        ended("READY 0 finds", "opus"),
    ];
    assert_eq!(
        ToolsLoop::build_item(&mut w, &sized(ITEM, "L"), false),
        Built::Built
    );
    assert_eq!(
        w.sessions_ran(),
        ["session plan", "session build", "session review"]
    );
    assert_eq!(
        w.tasks[0],
        TREE.plan_prompt(
            "PLANPROMPT\n",
            PLAN,
            "",
            ITEM,
            &Tree::item_note(T, "x.json", "")
        )
    );
    assert_eq!(
        w.tasks[1],
        TREE.build_prompt("PROMPT\n", ITEM, &Tree::item_note(T, "x.json", PART))
            + &PlanBuild::note("THE PLAN", "PARKED ")
    );
    assert_eq!(
        w.flights[..3],
        [
            format!("build --item {ITEM} --branch {BRANCH} --by runner"),
            "build --note planning".to_string(),
            "build --note building".to_string()
        ]
    );
    let build = Ask {
        plans: vec!["a.txt".into()],
        ..Ask::default()
    };
    assert_eq!(
        w.asks[..2],
        [("L".to_string(), Ask::default()), ("L".to_string(), build)]
    );
    assert_eq!(w.part, "");
}

#[test]
fn a_wrong_plan_gets_one_more_plan() {
    let mut w = kit();
    w.sessions = vec![
        ended(&format!("READY {PLAN}"), "opus"),
        ended("PARKED plan wrong: no such file", "sonnet"),
        ended(&format!("READY {PLAN}"), "opus"),
        ready_end(),
        ended("READY 0 finds", "opus"),
    ];
    assert_eq!(
        ToolsLoop::build_item(&mut w, &sized(ITEM, "L"), false),
        Built::Built
    );
    assert!(w.says("  the build found the plan wrong (no such file): one more plan"));
    let kept: Vec<&str> = w
        .steps
        .iter()
        .filter(|s| {
            ["leave", "fresh tree", "session"]
                .iter()
                .any(|start| s.starts_with(start))
        })
        .map(String::as_str)
        .collect();
    assert_eq!(
        kept,
        [
            "fresh tree tools/first-item",
            "session plan",
            "session build",
            "leave tools/first-item WrongPlan",
            "fresh tree tools/first-item",
            "session plan",
            "session build",
            "session review"
        ]
    );
    assert!(w.tasks[2]
        .contains(" The build found your last plan wrong: no such file. Correct the plan."));
    assert_eq!(
        w.asks[3].1,
        Ask {
            plans: vec!["a.txt".into(), "a.txt".into()],
            before: vec!["a.txt".into()],
            ..Ask::default()
        }
    );
    assert_eq!(w.count(&format!("finish {BRANCH} true")), 1);
}

#[test]
fn the_second_try_of_a_wrong_plan_builds_beside_the_branch_the_first_one_keeps() {
    let mut w = kit();
    w.wrote = Wrote::Commits;
    w.sessions = vec![
        ended(&format!("READY {PLAN}"), "opus"),
        ended("PARKED plan wrong: no such file", "sonnet"),
        ended(&format!("READY {PLAN}"), "opus"),
        ready_end(),
        ended("READY 0 finds", "opus"),
    ];
    assert_eq!(
        ToolsLoop::build_item(&mut w, &sized(ITEM, "L"), false),
        Built::Built
    );
    assert_eq!(w.count("fresh tree tools/first-item-2"), 1);
    assert!(w.tasks[3].contains(", on branch tools/first-item-2, made from main"));
    assert_eq!(
        w.flights
            .iter()
            .filter(|flight| flight.contains("--branch"))
            .collect::<Vec<_>>(),
        [
            "build --item First item. --branch tools/first-item --by runner",
            "build --branch tools/first-item-2",
        ]
    );
    assert_eq!(w.count("finish tools/first-item-2 true"), 1);
}

#[test]
fn a_failed_build_does_not_switch_to_opus() {
    let mut w = kit();
    w.sessions = vec![ended("PARKED the look is open", "sonnet")];
    assert_eq!(ToolsLoop::build_item(&mut w, &small(), false), Built::Built);
    assert_eq!(w.count(&format!("ship wthead0000 {ITEM}")), 0);
    assert_eq!(w.asks.len(), 1);
    assert!(!w.says("one more, on Opus"));
    assert_eq!(
        w.count(&format!(
            "park {ITEM} {BRANCH} · the build session says: the look is open"
        )),
        1
    );

    let mut failed = kit();
    failed.sessions = vec![ended("FAILED First. · tests stayed red", "sonnet")];
    ToolsLoop::build_item(&mut failed, &small(), false);
    assert_eq!(failed.asks.len(), 1);
    assert!(!failed.says("one more, on Opus"));
}

#[test]
fn new_code_asks_the_restart() {
    let mut w = kit();
    w.items = napping(vec![None, None, None]);
    w.codes = vec!["a".into(), "b".into()];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.said[1..], [EMPTY, NEW_CODE]);
    assert_eq!(w.restarts, 1);

    let mut same = kit();
    same.items = napping(vec![None, None]);
    assert_eq!(ToolsLoop::run(&mut same), LoopEnd::Stopped);
    assert_eq!(same.restarts, 0);

    let mut stopped = kit();
    stopped.items = vec![None];
    stopped.codes = vec!["a".into(), "b".into()];
    stopped.on_sleep = Some(stop);
    assert_eq!(ToolsLoop::run(&mut stopped), LoopEnd::Stopped);
    assert_eq!(stopped.restarts, 0);
}

#[test]
fn an_empty_queue_is_said_once() {
    let mut w = kit();
    w.items = napping(vec![None, None]);
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.said,
        [
            STARTED,
            EMPTY,
            "STOP file: the wait ends",
            "stopped (STOP-tools file)"
        ]
    );
    assert_eq!(w.slept, 2 * IDLE_WAIT);

    let mut bad = kit();
    bad.items = napping(vec![None, None, None]);
    bad.unread = vec![
        "tools/no-size.json: no size".into(),
        "tools/no-size.json: no size".into(),
        String::new(),
    ];
    bad.idling = true;
    assert_eq!(ToolsLoop::run(&mut bad), LoopEnd::Stopped);
    let cannot = "the tools' queue has a file it cannot read as an item (its first line begins \"**<title>**\"): tools/no-size.json: no size";
    assert_eq!(
        bad.said[1..4],
        [
            cannot,
            "the tools' queue holds no item it can read: waiting for one",
            EMPTY
        ]
    );
    assert_eq!(bad.said.len(), 6);

    let mut beside = kit();
    beside.unread = vec!["tools/no-size.json: no size".into()];
    beside.items = vec![Some(small())];
    beside.sessions = vec![ready_end()];
    ToolsLoop::run(&mut beside);
    assert_eq!(
        beside.said[1..3],
        [cannot.to_string(), format!("start: {ITEM}")]
    );
}

#[test]
fn an_idle_tools_lane_starts_an_item_queued_during_its_nap_at_the_next_look() {
    let mut w = kit();
    w.items = vec![None, None, Some(small()), Some(small())];
    w.sessions = vec![ready_end()];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.said[1], EMPTY);
    assert!(w.says(&format!("start: {ITEM}")));
    assert_eq!(w.count(&format!("finish {BRANCH} true")), 1);
    assert_eq!(w.slept, LOOK + BETWEEN);
}

#[test]
fn an_idle_tools_lane_wakes_for_a_lifted_item() {
    let mut w = kit();
    w.items = vec![None, None];
    w.sessions = vec![ended("READY abc Asked.", "opus")];
    w.on_sleep = Some(|w| {
        if w.slept == LOOK {
            w.req = Some(asked());
        }
    });
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.said[1], EMPTY);
    assert!(w.says("start: Asked."));
    assert!(w.at("session build") < w.at("ship wthead0000 Asked."));
    assert_eq!(w.req, None);
    assert_eq!(w.slept, LOOK + BETWEEN);
}

#[test]
fn gate_sleep_and_tries() {
    let half = (GATE_WAIT, String::new());
    assert_eq!(GateWait::sleep("", &now()), half);
    assert_eq!(
        GateWait::sleep("11:31", &now()),
        (22 * 60, "11:32".to_string())
    );
    assert_eq!(
        GateWait::sleep("Tue 11:31", &now()),
        (22 * 60, "11:32".to_string())
    );
    assert_eq!(GateWait::sleep("11:59", &now()), half);
    assert_eq!(GateWait::sleep("Thu 11:31", &now()), half);
    assert_eq!(GateWait::sleep("Xyz 11:31", &now()), half);
    assert_eq!(GateWait::sleep("11:05", &now()), (30, "11:10".to_string()));
    assert_eq!(
        GateWait::sleep(
            "10:59",
            &date(2026, 10, 20)
                .at(10, 58, 0, 0)
                .to_zoned(TimeZone::system())
                .unwrap()
        ),
        (120, "11:00".to_string())
    );

    let mut built = Tries::default();
    assert_eq!(
        [built.stuck("a"), built.stuck("a"), built.stuck("a")],
        [false, false, true]
    );
    assert!(!built.stuck("b"));
    built.again();
    assert_eq!(
        [built.stuck("b"), built.stuck("b"), built.stuck("b")],
        [false, false, true]
    );
}

#[test]
fn an_m_tools_item_is_reviewed_before_it_lands() {
    let mut w = kit();
    w.sessions = vec![
        ended(&format!("READY {PLAN}"), "opus"),
        ready_end(),
        ended("READY 0 finds", "opus"),
    ];
    assert_eq!(
        ToolsLoop::build_item(&mut w, &sized(ITEM, "L"), false),
        Built::Built
    );
    assert_eq!(
        w.sessions_ran(),
        ["session plan", "session build", "session review"]
    );
    let at = |step: &str| w.steps.iter().position(|s| s == step).unwrap_or(usize::MAX);
    assert!(
        at("session review") < at(&format!("ship wthead0000 {ITEM}")),
        "{:?}",
        w.steps
    );
    assert!(w.tasks[2].starts_with("REVIEWPROMPT\n\nRUNNER NOTE: review `git -C /c/pr-watch-work/tools log -p --reverse wthead0000..abc` (one commit, or one per part); edit and commit nothing; write the finds to /t/state/plans/tools-first-item-review.md."), "{}", w.tasks[2]);
    assert!(
        w.says("review: L, fable high, 0 finds, 0 fixed")
            && w.flights.contains(&"build --note reviewing".to_string()),
        "{:?}",
        w.flights
    );
    for skipped in [self::small(), sized(ITEM, "M")] {
        let mut one = kit();
        one.sessions = vec![ready_end()];
        ToolsLoop::build_item(&mut one, &skipped, false);
        assert_eq!(one.sessions_ran(), ["session build"]);
    }
}

#[test]
fn a_picture_is_checked_only_after_the_gate_and_ready() {
    let mut paused = kit();
    paused.items = vec![Some(small())];
    paused.on_ready = Some(|w| {
        w.stopping = true;
        prw_dev::session::waits::Ready::Ended
    });
    assert_eq!(ToolsLoop::run(&mut paused), LoopEnd::Stopped);
    assert!(paused.pictured.is_empty(), "{:?}", paused.pictured);

    let mut held = kit();
    held.items = vec![Some(small()), Some(asked())];
    held.pictures = vec![false, true];
    held.sessions = vec![ended("READY abc Asked.", "opus")];
    assert_eq!(ToolsLoop::run(&mut held), LoopEnd::Stopped);
    assert_eq!(held.pictured, [ITEM, "Asked."]);
    assert!(held.says("start: Asked.") && !held.says(&format!("start: {ITEM}")));
}

#[test]
fn an_item_parked_while_its_build_session_runs_is_saved_before_its_folder_goes() {
    let mut w = kit();
    w.sessions = vec![End::stopped("/t/sessions/b.txt".into())];
    assert_eq!(ToolsLoop::build_item(&mut w, &small(), false), Built::Again);
    assert_eq!(
        w.count(&format!("stopped parked {ITEM} {BRANCH}")),
        1,
        "{:?}",
        w.steps
    );
}

#[test]
fn a_stopped_review_keeps_the_built_commit_and_lands_it() {
    let mut w = kit();
    w.sessions = vec![
        ended(&format!("READY {PLAN}"), "opus"),
        ready_end(),
        End::stopped("/t/sessions/r.txt".into()),
    ];
    assert_eq!(
        ToolsLoop::build_item(&mut w, &sized(ITEM, "L"), false),
        Built::Built
    );
    assert_eq!(
        w.sessions_ran(),
        ["session plan", "session build", "session review"]
    );
    assert!(
        !w.steps.iter().any(|step| step.starts_with("leave"))
            && w.count(&format!("finish {BRANCH} true")) == 1,
        "{:?}",
        w.steps
    );
}

#[test]
fn two_tools_workers_build_two_different_items() {
    let claims = Claims::default();
    let mut first = kit();
    first.shared = Some((Rc::clone(&claims), 1));
    assert!(ToolsWorld::claim(&mut first, ITEM));
    let mut second = kit();
    second.shared = Some((Rc::clone(&claims), 2));
    second.items = vec![Some(small()), Some(sized(SECOND, "S"))];
    second.sessions = vec![ended("READY abc Second item.", "opus")];
    assert_eq!(ToolsLoop::run(&mut second), LoopEnd::Stopped);
    assert_eq!(second.count("finish tools/second-item true"), 1);
    assert_eq!(second.count(&format!("finish {BRANCH} true")), 0);
    assert_eq!(second.turned, [SECOND]);
    assert_eq!(claims.borrow().get(&1).map(String::as_str), Some(ITEM));
    assert_eq!(claims.borrow().get(&2).map(String::as_str), Some(""));
    assert!(!ToolsWorld::claim(&mut second, ITEM));
}

#[test]
fn a_worker_asks_for_no_picture_of_an_item_another_worker_holds() {
    let claims = Claims::default();
    let mut second = kit();
    second.shared = Some((Rc::clone(&claims), 2));
    second.items = vec![Some(small()), Some(sized(SECOND, "S"))];
    second.sessions = vec![ended("READY abc Second item.", "opus")];
    second.on_ready = Some(|w| {
        if let Some((claims, _)) = &w.shared {
            claims.borrow_mut().insert(1, ITEM.to_string());
        }
        prw_dev::session::waits::Ready::Go { waited: false }
    });
    assert_eq!(ToolsLoop::run(&mut second), LoopEnd::Stopped);
    assert_eq!(second.pictured, [SECOND]);
    assert_eq!(second.turned, [SECOND]);
    assert_eq!(claims.borrow().get(&1).map(String::as_str), Some(ITEM));
}

#[test]
fn a_worker_gives_back_an_item_whose_picture_is_not_there() {
    let claims = Claims::default();
    let mut w = kit();
    w.shared = Some((Rc::clone(&claims), 1));
    w.items = vec![Some(small())];
    w.pictures = vec![false];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.pictured, [ITEM]);
    assert_eq!(
        w.held_asks,
        [
            format!("claim {ITEM}"),
            format!("picture {ITEM}"),
            "claim ".into()
        ]
    );
    assert!(
        w.sessions_ran().is_empty() && w.turned.is_empty(),
        "{:?}",
        w.steps
    );
    assert_eq!(claims.borrow().get(&1).map(String::as_str), Some(""));
}

#[test]
fn a_worker_over_the_count_leaves_and_ends() {
    let mut w = kit();
    w.over = Some(1);
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert!(w.left);
    assert!(w.says("stopped: the lane's workers went down to 1; this one ends"));
    assert_eq!(w.tasks, Vec::<String>::new());
    assert_eq!(w.stops, vec![prw_dev::standing::Stop::Done]);
}

#[test]
fn a_worker_started_on_the_restart_hold_waits_once_then_builds() {
    let mut w = kit();
    w.restart_looks = 2;
    w.items = vec![Some(small())];
    w.sessions = vec![ready_end()];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.said[..2], [STARTED, "waits: a restart on new code"]);
    assert_eq!(
        w.said
            .iter()
            .filter(|l| *l == "waits: a restart on new code")
            .count(),
        1
    );
    assert!(w.slept >= 60);
    assert_eq!(w.count(&format!("finish {BRANCH} true")), 1);
}

#[test]
fn a_restart_hold_turned_into_a_hand_stop_ends_the_waiting_worker() {
    let mut w = kit();
    w.restart_looks = 1;
    w.stopping = true;
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.said,
        [
            STARTED,
            "waits: a restart on new code",
            "stopped (STOP-tools file)"
        ]
    );
}

#[test]
fn unparked_item_with_parked_build_ships_without_session() {
    let mut w = kit();
    w.parked = Parked::Rebases("abcdef123456".into());
    assert_eq!(ToolsLoop::build_item(&mut w, &small(), false), Built::Built);
    assert!(w.asks.is_empty(), "no plan or build session");
    assert_eq!(w.count(&format!("rebase parked {BRANCH} abcdef123456")), 1);
    assert_eq!(w.count(&format!("finish {BRANCH} true")), 1);
    assert!(w.says(&format!("start: {ITEM} (from its parked build abcdef1)")));
}

#[test]
fn parked_build_that_does_not_rebase_falls_back_to_plan() {
    let mut w = kit();
    w.parked = Parked::Clashes("abcdef123456".into());
    w.sessions = vec![ended("READY 1234567 ok", "sonnet")];
    assert_eq!(ToolsLoop::build_item(&mut w, &small(), false), Built::Built);
    assert_eq!(w.count(&format!("rebase parked {BRANCH} abcdef123456")), 1);
    assert!(w.says(&format!(
        "  parked build abcdef1 for \"{ITEM}\" does not rebase onto main, building again from its plan"
    )));
    assert_eq!(w.asks.len(), 1);
    assert_eq!(w.count(&format!("fresh tree {BRANCH}")), 1);
    assert_eq!(w.count(&format!("finish {BRANCH} true")), 1);
}

#[test]
fn a_gate_wait_writes_its_room_and_end() {
    let mut w = kit();
    w.items = vec![None, None];
    w.gates = vec![false];
    w.rooms = vec!["11:31".to_string()];
    let (_, lines) = traced("gate-wait", || ToolsLoop::run(&mut w));
    let [wait] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(wait.name, "wait");
    assert_eq!(wait.fields["for"], "gate");
    assert_eq!(wait.fields["room"], "11:31");
    assert_eq!(wait.fields["result"], "gate open");
}

#[test]
fn waking_from_a_pause_repicks_from_queue_and_main() {
    let mut w = kit();
    w.items = vec![Some(small()), Some(sized(SECOND, "S"))];
    w.sessions = vec![ended("READY abc Second item.", "opus")];
    w.on_ready = Some(|w| {
        if w.items.len() == 1 {
            prw_dev::session::waits::Ready::Go { waited: true }
        } else {
            prw_dev::session::waits::Ready::Go { waited: false }
        }
    });
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("finish tools/second-item true"), 1);
    assert_eq!(w.count(&format!("finish {BRANCH} true")), 0);
}

#[test]
fn a_refused_claim_does_not_count_as_no_progress() {
    let mut w = kit();
    w.refuse_claims = 5;
    w.items = vec![
        Some(small()),
        Some(small()),
        Some(small()),
        Some(small()),
        Some(small()),
        Some(small()),
    ];
    w.sessions = vec![ended("READY abc First item.", "opus")];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count(&format!("finish {BRANCH} true")), 1);
    assert!(!w.says("no progress"), "{:?}", w.said);
}

#[test]
fn ready_build_calls_ship_beside_and_handles_all_five_answers() {
    for (answer, lifted, expected_built, expected_finish, expected_park) in [
        ("shipped", true, Built::Built, Some(true), false),
        ("parked", false, Built::Built, Some(false), false),
        ("held", false, Built::Again, Some(false), false),
        ("unpushed", false, Built::Built, Some(false), true),
        ("stopping", false, Built::Stopping, None, false),
        ("", false, Built::Stopping, None, false),
    ] {
        let mut w = kit();
        w.sessions = vec![ready_end()];
        w.ship_answer = Some(answer.into());
        assert_eq!(
            ToolsLoop::build_item(&mut w, &small(), lifted),
            expected_built,
            "answer {answer:?}"
        );
        assert_eq!(
            w.count(&format!("name part {ITEM}")),
            1,
            "answer {answer:?}"
        );
        assert_eq!(
            w.count(&format!("ship wthead0000 {ITEM} {lifted}")),
            1,
            "answer {answer:?}"
        );
        match expected_finish {
            Some(shipped) => assert_eq!(
                w.count(&format!("finish {BRANCH} {shipped}")),
                1,
                "answer {answer:?}"
            ),
            None => assert!(
                !w.steps.iter().any(|s| s.starts_with("finish ")),
                "answer {answer:?}"
            ),
        }
        assert_eq!(
            w.count(&format!("park unpushed wthead0000 {ITEM}")),
            usize::from(expected_park),
            "answer {answer:?}"
        );
        if expected_built == Built::Stopping {
            assert_eq!(
                w.stops,
                [prw_dev::standing::Stop::Error],
                "answer {answer:?}"
            );
        }
    }

    let mut stopped = kit();
    stopped.sessions = vec![ready_end()];
    stopped.ship_answer = Some("stopping".into());
    stopped.stopping = true;
    assert_eq!(
        ToolsLoop::build_item(&mut stopped, &small(), false),
        Built::Stopping
    );
    assert!(
        stopped.stops.is_empty(),
        "stop requested writes no error stop"
    );
}

#[test]
fn branch_with_no_commit_and_all_parts_built_leaves_queue_without_ship() {
    let mut w = kit();
    w.sessions = vec![ready_end()];
    w.built_before_answer = Some(());
    assert_eq!(ToolsLoop::build_item(&mut w, &small(), false), Built::Built);
    assert_eq!(w.count(&format!("built before {ITEM} {BRANCH}")), 1);
    assert!(!w.steps.iter().any(|s| s.starts_with("ship ")));
    assert!(!w.steps.iter().any(|s| s.starts_with("finish ")));
}

#[test]
fn ready_build_with_unready_worktree_parks_without_name_part_or_ship() {
    let mut w = kit();
    w.sessions = vec![ready_end()];
    w.unready_why = Some("nothing was committed on tools/first-item".into());
    assert_eq!(ToolsLoop::build_item(&mut w, &small(), false), Built::Built);
    assert_eq!(
        w.count(&format!(
            "park {ITEM} {BRANCH} · nothing was committed on tools/first-item"
        )),
        1
    );
    assert!(!w.steps.iter().any(|s| s.starts_with("name part ")));
    assert!(!w.steps.iter().any(|s| s.starts_with("ship ")));
    assert!(!w.steps.iter().any(|s| s.starts_with("finish ")));
}

#[test]
fn unpushed_park_failure_stops_and_keeps_branch() {
    let mut w = kit();
    w.sessions = vec![ready_end()];
    w.ship_answer = Some("unpushed".into());
    w.park_unpushed_fails = Some(());
    assert_eq!(
        ToolsLoop::build_item(&mut w, &small(), false),
        Built::Stopping
    );
    assert_eq!(w.count(&format!("park unpushed wthead0000 {ITEM}")), 1);
    assert!(
        !w.steps.iter().any(|s| s.starts_with("finish ")),
        "branch is kept when parking fails"
    );
    assert_eq!(w.stops, [prw_dev::standing::Stop::Error]);
}
