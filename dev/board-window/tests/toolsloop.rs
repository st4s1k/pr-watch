// The tools runner's loop (src/loops/) on a made-up world that records each step: its stop ends it at its top; an item built in
// a fresh worktree on its own branch, then handed to the landing (toolsland.rs); a session that asks or did not finish parks;
// one cut off is built afresh later, not a try; no worktree stops; an empty queue waits; a file it cannot read is said, never
// "empty"; the usage gate, the lock on origin, a VIP mark, "pause here"; an item that does not move, one built in parts; the
// plan session of an M item, a wrong plan, one more build on Opus; new code asks the restart.
// Ported from runner/ts/tests/toolsloop.test.mjs. The real git and the real queue: toolsloopreal.rs.
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::loops::gatewait::GateWait;
use prw_dev::loops::passworld::{
    LoopEnd, PassWorld, Tries, GATE_WAIT, IDLE_WAIT, LOCK_WAIT, NEW_CODE,
};
use prw_dev::loops::pick::Pick;
use prw_dev::loops::plan::{Ask, PlanBuild};
use prw_dev::loops::tools::{Built, ToolsLoop, ToolsWorld, Tree, AGAIN_WAIT};
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::End;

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
const STARTED: &str = "started: the queue folder, one item at a time";
const EMPTY: &str = "the tools' queue is empty: waiting for an item";

/// The made-up runner: what it answers comes from its fields, which a test changes before the call. Everything goes well unless
/// a test says otherwise
#[derive(Default)]
struct Kit {
    steps: Vec<String>,
    said: Vec<String>,
    turned: Vec<String>,
    grooms: Vec<Vec<String>>,
    flights: Vec<String>,
    tasks: Vec<String>,
    asks: Vec<(String, Ask)>, // each session's item size and what its caller said of it
    slept: u64,
    part: String,             // the new text a build left in its part file ("" none)
    items: Vec<Option<Pick>>, // the first item at each look (none: an empty queue); no look left: its stop comes
    req: Option<Pick>,        // the first VIP mark's item until its build ends
    unread: Vec<String>,      // the file it cannot read at each look; none left: none
    news: Vec<Vec<String>>,   // the titles of the files added at each look; none left: none
    sessions: Vec<End>,       // each session's end; none left: no result line, on Opus
    stop_after: usize,        // its stop comes during this session (0: never)
    gates: Vec<bool>,         // the usage gate at each look; none left: open
    locks: Vec<String>,       // the lock on origin at each look: why it waits; none left: held
    rooms: Vec<String>,       // the gate's room time at each pause; none left: ""
    gate_files: Vec<String>,  // state/gate.json at each look; none left: "" (unchanged)
    no_tree: bool,            // a new worktree cannot be made
    branches: Vec<String>,    // the branches there are (a parked item keeps its own)
    stopping: bool,
    idling: bool,
    agy: bool,
    codes: Vec<String>, // the code stamp at each look (the last stays)
    restarts: u32,
    pause_at: String, // the lane's "pause here" title
    wait: String,     // the lane's wait by a rule
    on_sleep: Option<fn(&mut Kit)>,
    on_ready: Option<fn(&mut Kit) -> bool>, // the wait before a session; none: it may start
    pictures: Vec<bool>, // whether the picked item's picture is there; none left: true
    pictured: Vec<String>,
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
        fable_limit: false,
        offline: false,
        login: false,
        credit: false,
        limit_wait: none,
        model: model.into(),
        stopped: false,
    }
}

fn ready_end() -> End {
    ended("READY abc First item.", "opus")
}

fn next<T>(looks: &mut Vec<T>) -> Option<T> {
    (!looks.is_empty()).then(|| looks.remove(0))
}

/// An item of that size, its text as its queue file reads
fn sized(title: &str, size: &str) -> Pick {
    Pick {
        name: "x.json".into(),
        title: title.into(),
        text: format!("**{title}** *({size} · bug)*"),
        size: size.into(),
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
    fn unstop(&mut self) {
        self.step("unstop".into());
    }
    fn gate(&mut self) -> bool {
        next(&mut self.gates).unwrap_or(true)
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
        next(&mut self.sessions).unwrap_or_else(|| ended("", "opus")) // opus: no retry unless a test says another model
    }
    fn read(&mut self, path: &str) -> String {
        if path.ends_with(".item") {
            return self.part.clone();
        }
        if path.ends_with(".md") {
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
    fn part_path(&mut self, _item: &str) -> String {
        PART.into()
    }
    fn drop_part(&mut self, _item: &str) {
        self.part.clear();
    }
    fn drop_tree(&mut self, branch: &str) {
        self.step(if branch.is_empty() {
            "drop tree".into()
        } else {
            format!("drop tree {branch}")
        });
    }
    fn land(&mut self, item: &str, branch: &str) {
        self.step(format!("land {item} {branch}"));
    }
    fn park_item(&mut self, item: &str, branch: &str, why: &str) {
        self.step(format!("park {item} {branch} · {why}"));
    }
    fn settle_live(&mut self) {
        self.step("settle live".into());
    }
    fn off_subscription(&mut self) -> bool {
        self.agy
    }
    fn groom(&mut self, added: &[String]) {
        self.step("groom".into());
        self.grooms.push(added.to_vec());
    }
    fn turn(&mut self, item: &str) {
        self.turned.push(item.into());
    }
    fn first_item(&mut self) -> Option<Pick> {
        if self.items.is_empty() {
            self.stopping = true;
            return None;
        }
        self.items.remove(0)
    }
    fn vip_item(&mut self) -> Option<Pick> {
        self.req.clone()
    }
    fn vip_done(&mut self, name: &str) {
        self.step(format!("vip done {name}"));
        self.req = None;
    }
    fn picture_ready(&mut self, pick: &Pick) -> bool {
        self.pictured.push(pick.title.clone());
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
        !self.no_tree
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
    fn ready(&mut self) -> bool {
        self.on_ready.is_none_or(|ready| ready(self))
    }
    fn hold_while(&mut self) {
        self.step("hold while".into());
    }
}

/// Tue 2026-10-20 11:10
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
    assert_eq!(w.steps, ["settle live", "unstop"]); // the clone takes main first
    assert!(w.tasks.is_empty());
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
    assert_eq!(w.count(&format!("land {ITEM} {BRANCH}")), 1);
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
        assert_eq!(ToolsLoop::build_item(&mut w, &small()), Built::Built);
        assert_eq!(
            w.count(&format!("park {ITEM} {BRANCH} · {why}")),
            1,
            "{why}"
        );
        assert!(!w.steps.iter().any(|step| step.starts_with("land ")));
    }
}

#[test]
fn a_cut_off_build_keeps_nothing() {
    let mut w = kit();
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
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped); // three builds of one text: a cut-off one is no try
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
    assert_eq!(w.count("drop tree tools/first-item"), 2); // twice cut; the landing drops its own
    assert_eq!(
        w.flights.iter().filter(|flight| *flight == "clear").count(),
        2
    );
    assert_eq!(w.slept, 1500 + AGAIN_WAIT + 3 * 30);

    let mut login = kit(); // the login wait holds its start: no nap
    login.items = vec![Some(small()), Some(small())];
    login.sessions = vec![
        End {
            login: true,
            ..ended("", "opus")
        },
        ready_end(),
    ];
    assert_eq!(ToolsLoop::run(&mut login), LoopEnd::Stopped);
    assert!(login.says("  the login failed: the same item again once it works"));
    assert_eq!(login.count("drop tree tools/first-item"), 1);
    assert_eq!(login.slept, 2 * 30); // only the pauses between two items
}

#[test]
fn a_branch_a_parked_item_keeps_is_never_taken_again() {
    let mut w = kit();
    w.branches = vec![BRANCH.into(), "tools/first-item-2".into()];
    w.sessions = vec![ready_end()];
    assert_eq!(ToolsLoop::build_item(&mut w, &small()), Built::Built);
    assert_eq!(w.count("fresh tree tools/first-item-3"), 1);
    assert_eq!(
        w.flights[0],
        format!("build --item {ITEM} --branch tools/first-item-3 --by runner")
    );
    assert!(w.tasks[0].contains(", on branch tools/first-item-3, made from main"));
    assert_eq!(w.count(&format!("land {ITEM} tools/first-item-3")), 1);
}

#[test]
fn another_mac_holds_the_lock() {
    let run = |locks: &[&str]| {
        let mut w = kit();
        w.items = vec![Some(small())];
        w.locks = locks.iter().map(|why| why.to_string()).collect();
        w.sessions = vec![ready_end()];
        assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
        w
    };
    let other = "another Mac runs the builds: mac-b since 09:40";
    let (free, w) = (run(&[]), run(&[other, other]));
    assert_eq!(
        w.said[1..3],
        [other, "the lock on origin is this Mac's: builds go on"]
    ); // said once
    let work = |k: &Kit| {
        k.steps
            .iter()
            .filter(|step| *step != "settle live")
            .cloned()
            .collect::<Vec<_>>()
    }; // the clone takes main at each pass's top
    assert_eq!(work(&w), work(&free)); // the waits did nothing else: no groom, no worktree, no session
    assert_eq!(w.slept, free.slept + 2 * LOCK_WAIT);
}

#[test]
fn a_vip_waits_at_a_shut_gate_and_starts_when_it_opens() {
    let mut w = kit();
    w.gates = vec![false]; // shut for the first look, open after the wait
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
    let (paused, opened, start) = (
        line("paused by the usage gate"),
        line("gate open: going on"),
        line("start: Asked."),
    );
    assert!(
        paused < opened && opened < start,
        "the VIP item waits for the gate like any other: {:?}",
        w.said
    );
    assert!(w.slept >= GATE_WAIT);
    assert!(w.at("session build") < w.at("vip done b.json"));
    assert_eq!(w.req, None);
    assert!(
        !w.said
            .iter()
            .any(|said| said.contains("past the shut usage gate")),
        "nothing says a VIP goes past the gate"
    );

    let mut open = kit(); // an open gate: it starts with no wait
    open.req = Some(asked());
    open.sessions = vec![ended("READY abc Asked.", "opus")];
    assert_eq!(ToolsLoop::run(&mut open), LoopEnd::Stopped);
    assert!(!open
        .said
        .iter()
        .any(|said| said.starts_with("paused by the usage gate")));
    assert!(open.said.iter().any(|said| said == "start: Asked."));

    let mut agy = kit(); // Antigravity has no gate: a VIP starts at once
    (agy.agy, agy.gates, agy.req) = (true, vec![false], Some(asked()));
    agy.sessions = vec![ended("READY abc Asked.", "opus")];
    assert_eq!(ToolsLoop::run(&mut agy), LoopEnd::Stopped);
    assert!(
        agy.said.iter().any(|said| said == "start: Asked.")
            && !agy
                .said
                .iter()
                .any(|said| said.starts_with("paused by the usage gate"))
    );

    let mut cut = kit(); // a build cut off by the usage limit keeps its mark
    cut.req = Some(asked());
    cut.sessions = vec![End {
        limited: true,
        ..ended("", "opus")
    }];
    cut.stop_after = 1;
    ToolsLoop::run(&mut cut);
    assert!(!cut.steps.iter().any(|step| step.starts_with("vip done")));
    assert_eq!(cut.req, Some(asked()));

    let mut held = kit(); // its "pause here" holds it: a VIP skips only the automatic waits
    held.req = Some(asked());
    held.pause_at = "Asked.\n".into();
    held.on_sleep = Some(stop);
    assert_eq!(ToolsLoop::run(&mut held), LoopEnd::Stopped);
    assert!(held.says("waits: reached your Pause here before \"Asked.\""));
    assert_eq!(held.wait, "reached your Pause here before \"Asked.\"");
    assert!(!held.says("start: Asked."));
    assert_eq!(held.req, Some(asked()));
}

// The maintainer, 2026-11-01: a mark made during a Pause wait goes first when the pause clears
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
                true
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
    w.no_tree = true;
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopping);
    assert_eq!(
        w.said.last().unwrap(),
        &format!("stopping: no worktree at {WT} for {BRANCH} (see queue.log)")
    );
    assert!(w.tasks.is_empty());
}

#[test]
fn antigravity_asks_no_gate() {
    let mut w = kit();
    w.agy = true;
    w.items = vec![None, None];
    w.gates = vec![false, false];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert!(!w
        .said
        .iter()
        .any(|said| said.starts_with("paused by the usage gate")));
    assert_eq!(w.gates.len(), 2); // never asked: its builds spend none of the Claude week
    assert_eq!(w.slept, 2 * IDLE_WAIT);
}

#[test]
fn a_shut_gate_waits() {
    let shut = |room: &str, files: &[&str]| {
        let mut w = kit();
        w.items = vec![None, None];
        w.gates = vec![false];
        w.rooms = vec![room.to_string()];
        w.gate_files = files.iter().map(|text| text.to_string()).collect();
        assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
        w
    };
    let w = shut("", &[]);
    assert_eq!(
        w.said[1..4],
        [
            "paused by the usage gate; looking again in 30 min, or as soon as the gate changes",
            "gate open: going on",
            EMPTY
        ]
    );
    assert_eq!(w.said.len(), 6);
    assert_eq!(w.slept, GATE_WAIT + 2 * IDLE_WAIT);
    assert_eq!(w.wait, ""); // the wait by a rule ended with it

    let room = shut("11:31", &[]); // a minute after the room time
    assert_eq!(
        room.said[1],
        "paused by the usage gate; looking again about 11:32, or as soon as the gate changes"
    );
    assert_eq!(room.slept, 22 * 60 + 2 * IDLE_WAIT);

    let changed = shut("", &["{\"on\":true}", "{\"on\":false}"]); // the board's Gate box: one look ends the wait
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

    let mut parts = kit(); // built in parts: its title the same, its text changed at each build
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
        w.stopping = true; // pressed while it waits for Resume
        false
    });
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert!(w.tasks.is_empty());
    assert!(!w.steps.iter().any(|step| step.starts_with("fresh tree")));
}

#[test]
fn a_ticket_session_holds_the_landing() {
    let mut w = kit();
    w.items = vec![Some(small())];
    w.sessions = vec![ready_end()];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert!(w.at("session build") < w.at("hold while") && w.at("hold while") < w.at("land "));

    let mut parked = kit(); // nothing lands: nothing waits for the Mac
    parked.sessions = vec![ended("PARKED x", "opus")];
    ToolsLoop::build_item(&mut parked, &small());
    assert_eq!(parked.count("hold while"), 0);
}

// Node's own strings for the same input (toolsloop.ts and plan.ts, printed before they were deleted)
#[test]
fn the_prompts_are_nodes_word_for_word() {
    let pair = " Your item's text: /c/pr-watch/dev/queue/tools/x.json (read only; a pair: its words are in the file its content names, under /c/pr-watch/dev/queue/items/)";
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
        "\n\nPLAN NOTE (the maintainer, 2026-10-15: \"those lower models can be good with a good plan\"): a plan session wrote this plan for your item. Build exactly this plan, test first, and read only what it names. A step that cannot work as written (a file or function that is not there, a test that cannot fail first, a change that breaks another test): end PARKED plan wrong: <why, in one line>. The plan:\n\nTHE PLAN"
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
        ToolsLoop::build_item(&mut w, &sized(ITEM, "M")),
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
    }; // the plan's cost is the item's
    assert_eq!(
        w.asks[..2],
        [("M".to_string(), Ask::default()), ("M".to_string(), build)]
    );
    assert_eq!(w.part, ""); // cleared before the build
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
        ToolsLoop::build_item(&mut w, &sized(ITEM, "M")),
        Built::Built
    );
    assert!(w.says("  the build found the plan wrong (no such file): one more plan"));
    let kept: Vec<&str> = w
        .steps
        .iter()
        .filter(|s| {
            ["drop tree", "fresh tree", "session"]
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
            "drop tree tools/first-item",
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
            retry: false,
            plans: vec!["a.txt".into(), "a.txt".into()],
            before: vec!["a.txt".into()]
        }
    );
    assert_eq!(w.count(&format!("land {ITEM} {BRANCH}")), 1);
}

#[test]
fn a_failed_build_gets_one_more_on_opus() {
    let mut w = kit();
    w.sessions = vec![ended("PARKED the look is open", "sonnet"), ready_end()];
    assert_eq!(ToolsLoop::build_item(&mut w, &small()), Built::Built);
    assert_eq!(
        w.asks.iter().map(|(_, ask)| ask.retry).collect::<Vec<_>>(),
        [false, true]
    );
    let kept: Vec<&str> = w
        .steps
        .iter()
        .filter(|s| {
            ["drop tree", "fresh tree", "session"]
                .iter()
                .any(|start| s.starts_with(start))
        })
        .map(String::as_str)
        .collect();
    assert_eq!(
        kept,
        [
            "fresh tree tools/first-item",
            "session build",
            "drop tree tools/first-item",
            "fresh tree tools/first-item",
            "session build"
        ]
    );
    assert!(w.says("  the build did not finish: one more, on Opus, high"));

    let mut opus = kit(); // on Opus it parks at once
    opus.sessions = vec![ended("PARKED the look is open", "opus")];
    ToolsLoop::build_item(&mut opus, &small());
    assert_eq!(opus.asks.len(), 1);
    assert_eq!(
        opus.count(&format!(
            "park {ITEM} {BRANCH} · the build session says: the look is open"
        )),
        1
    );
}

#[test]
fn new_code_asks_the_restart() {
    let mut w = kit();
    w.items = vec![None, None, None];
    w.codes = vec!["a".into(), "b".into()];
    assert_eq!(ToolsLoop::run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.said[1..], [EMPTY, NEW_CODE]);
    assert_eq!(w.restarts, 1);

    let mut same = kit(); // the same code: it naps on
    same.items = vec![None, None];
    assert_eq!(ToolsLoop::run(&mut same), LoopEnd::Stopped);
    assert_eq!(same.restarts, 0);

    let mut stopped = kit(); // its stop came during the nap: it stays stopped
    stopped.items = vec![None];
    stopped.codes = vec!["a".into(), "b".into()];
    stopped.on_sleep = Some(stop);
    assert_eq!(ToolsLoop::run(&mut stopped), LoopEnd::Stopped);
    assert_eq!(stopped.restarts, 0);
}

#[test]
fn an_empty_queue_is_said_once() {
    let mut w = kit();
    w.items = vec![None, None];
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

    let mut bad = kit(); // a file it cannot read: said once while it stays, the idle words never "empty"; gone, "empty" again
    bad.items = vec![None, None, None];
    bad.unread = vec![
        "tools/no-size.json: no size".into(),
        "tools/no-size.json: no size".into(),
        String::new(),
    ];
    bad.idling = true; // "empty" said before the file came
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

    let mut beside = kit(); // beside an item it can read: said, the item built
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
    assert_eq!(GateWait::sleep("11:59", &now()), half); // over 30 min away
    assert_eq!(GateWait::sleep("Thu 11:31", &now()), half);
    assert_eq!(GateWait::sleep("Xyz 11:31", &now()), half); // no day
    assert_eq!(GateWait::sleep("11:05", &now()), (30, "11:10".to_string())); // past: never under one look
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
    ); // built twice, it comes a third time
    assert!(!built.stuck("b")); // another text counts from one
    built.again(); // a build cut off is not a try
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
        ToolsLoop::build_item(&mut w, &sized(ITEM, "M")),
        Built::Built
    );
    assert_eq!(
        w.sessions_ran(),
        ["session plan", "session build", "session review"]
    );
    let at = |step: &str| w.steps.iter().position(|s| s == step).unwrap_or(usize::MAX);
    assert!(
        at("session review") < at(&format!("land {ITEM} {BRANCH}")),
        "{:?}",
        w.steps
    );
    assert!(w.tasks[2].starts_with("REVIEWPROMPT\n\nRUNNER NOTE: review `git -C /c/pr-watch-work/tools show abc`; edit and commit nothing; write the finds to /t/state/plans/tools-first-item-review.md."), "{}", w.tasks[2]);
    assert!(
        w.says("review: M, opus high, 0 finds, 0 fixed")
            && w.flights.contains(&"build --note reviewing".to_string()),
        "{:?}",
        w.flights
    );
    let mut small = kit(); // an S item has no review
    small.sessions = vec![ready_end()];
    ToolsLoop::build_item(&mut small, &self::small());
    assert_eq!(small.sessions_ran(), ["session build"]);
}

#[test]
fn a_picture_is_checked_only_after_the_gate_and_ready() {
    let mut paused = kit();
    paused.items = vec![Some(small())];
    paused.on_ready = Some(|w| {
        w.stopping = true;
        false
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
fn a_stopped_review_keeps_the_built_commit_and_lands_it() {
    let mut w = kit();
    w.sessions = vec![
        ended(&format!("READY {PLAN}"), "opus"),
        ready_end(),
        End::stopped("/t/sessions/r.txt".into()),
    ];
    assert_eq!(
        ToolsLoop::build_item(&mut w, &sized(ITEM, "M")),
        Built::Built
    );
    assert_eq!(
        w.sessions_ran(),
        ["session plan", "session build", "session review"]
    );
    assert!(
        w.count("drop tree tools/first-item") == 0
            && w.count(&format!("land {ITEM} {BRANCH}")) == 1,
        "{:?}",
        w.steps
    );
}
