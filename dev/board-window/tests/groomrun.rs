// The groom session in Rust (src/cmds/groomrun.rs): after an add, one session per add on a made-up world with its wants and lock in
// memory, none when the lock is held (the wants kept) or the code check finds nothing, one more for an add made during the session; the
// model sweep; what a session did said in queue.log and told once; the task of each scope. Then the real world on a temp state folder:
// the wants file taken in one step, the lock taken over from a dead holder, both locks for the sweep. They were
// runner/ts/tests/groom.test.mjs and groomworld.test.mjs. Dropped with their node: a session that throws (a lock holds its pid, so one
// whose process died is taken over). Last, a runner's call (`groom <scope> <list> <title>...`) through the command itself.
use prw_dev::cmds::groom;
use prw_dev::cmds::groomrun::{
    acted, groom_on, groom_prompt, real, started_by, sweep_on, sweep_then, GroomWorld,
};
use prw_dev::reader::procs::run_of;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::End;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const DID: &str = "1 dropped: Old (tools: shipped in abc1234)";

/// A made-up world: its scope, the wants kept, the lock, how its session ends; each step it took, in order. `during`: lines wanted
/// while the first session runs (an add made meanwhile)
struct Fake {
    scope: &'static str,
    steps: Vec<String>,
    wants: Vec<String>,
    locked: bool,
    tasks: Vec<String>,
    told: Vec<String>,
    asked: Vec<String>,
    during: Vec<String>,
    limited: bool,
    offline: bool,
    clean: bool,
    sweep: Option<String>,
    summary: &'static str,
    unreached: Option<&'static str>,
    waits: usize,
}

fn world(scope: &'static str) -> Fake {
    Fake {
        scope,
        steps: vec![],
        wants: vec![],
        locked: false,
        tasks: vec![],
        told: vec![],
        asked: vec![],
        during: vec![],
        limited: false,
        offline: false,
        clean: false,
        sweep: None,
        summary: DID,
        unreached: None,
        waits: 0,
    }
}

impl GroomWorld for Fake {
    fn tools(&self) -> String {
        "/t".into()
    }
    fn repo(&self) -> String {
        "/r".into()
    }
    fn scope(&self) -> String {
        self.scope.into()
    }
    fn want(&mut self, lines: &[String]) {
        self.wants.extend_from_slice(lines);
    }
    fn wanted(&mut self) -> Vec<String> {
        self.wants.clone()
    }
    fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wants)
    }
    fn lock(&mut self) -> bool {
        !std::mem::replace(&mut self.locked, true)
    }
    fn unlock(&mut self) {
        self.locked = false;
    }
    fn wait(&mut self) {
        self.steps.push("wait".into());
        assert!(self.steps.len() < 50, "a test never waits for ever");
        self.waits = self.waits.saturating_sub(1);
        if self.waits == 0 {
            self.locked = false;
        }
    }
    fn groomed(&mut self) {
        self.steps.push("groomed".into());
    }
    fn begin(&mut self) {
        self.steps.push("begin".into());
    }
    fn summary(&mut self) -> String {
        self.summary.into()
    }
    fn tell(&mut self, line: &str) -> Option<String> {
        self.told.push(line.into());
        self.unreached.map(String::from)
    }
    fn clean(&mut self, titles: &[String]) -> bool {
        self.asked = titles.to_vec();
        self.clean
    }
    fn sweep_task(&mut self) -> Option<String> {
        self.steps.push("sweepTask".into());
        self.sweep.clone()
    }
    fn session(&mut self, task: &str, label: &str) -> End {
        self.steps.push(format!("session {label}"));
        self.tasks.push(task.into());
        let meanwhile = std::mem::take(&mut self.during);
        self.wants.extend(meanwhile);
        End {
            result: "READY groom".into(),
            answer: "/t/sessions/x-groom.txt".into(),
            limited: self.limited,
            fable_limit: false,
            offline: self.offline,
            login: false,
            credit: false,
            limit_wait: LimitWait {
                seconds: 1800,
                again: "again in 30 min".into(),
            },
            model: "sonnet".into(),
            stopped: false,
        }
    }
    fn say(&mut self, line: &str) {
        self.steps.push(format!("say {line}"));
    }
}

fn titles(list: &[&str]) -> Vec<String> {
    list.iter().map(|t| t.to_string()).collect()
}

fn sessions(w: &Fake) -> usize {
    w.steps.iter().filter(|s| *s == "session groom").count()
}

fn has(text: &str, pattern: &str) -> bool {
    Regex::new(pattern).unwrap().is_match(text)
}

#[test]
fn one_add_runs_one_session_and_says_what_it_did() {
    let mut w = world("queues");
    assert_eq!(groom_on(&mut w, "Bugs", &titles(&["A bug."])), 1);
    assert_eq!(
        w.steps,
        [
            "groomed",
            "begin",
            "say groom: 1 added to Bugs",
            "session groom",
            &format!("say groom: {DID}")
        ]
    );
    assert_eq!(
        w.tasks[0],
        groom_prompt("/t", "/r", "queues", &titles(&["A bug."]))
    );
    assert!(w.wants.is_empty() && !w.locked);

    // two adds in one call: one session naming both
    let mut two = world("queues");
    assert_eq!(groom_on(&mut two, "Queue", &titles(&["One.", "Two."])), 1);
    assert!(two
        .steps
        .contains(&"say groom: 2 added to the Queue".to_string()));
    assert!(two.tasks[0].contains(r#"New: "One."; "Two."."#));

    // nothing added and nothing wanted: no session; something wanted before runs
    let mut none = world("queues");
    assert_eq!(groom_on(&mut none, "Bugs", &[]), 0);
    assert!(none.steps.is_empty() && !none.locked);
    none.wants.push("Queue\tLeft by the other runner.".into());
    assert_eq!(groom_on(&mut none, "Bugs", &[]), 1);
    assert!(none
        .steps
        .contains(&"say groom: 1 added to the Queue".to_string()));

    assert_eq!(
        started_by(&titles(&["Bugs\ta", "Bugs\tb"])),
        "2 added to Bugs"
    );
    assert_eq!(
        started_by(&titles(&["Queue\ta", "Bugs\tb", "Bugs\tc"])),
        "1 added to the Queue, 2 to Bugs"
    );
    assert_eq!(
        started_by(&titles(&["tools\ta"])),
        "1 added to the tools' queue"
    );
}

#[test]
fn a_held_lock_keeps_the_wants_and_runs_no_session() {
    let mut w = world("queues");
    w.locked = true;
    assert_eq!(groom_on(&mut w, "Bugs", &titles(&["A bug."])), 0);
    assert!(w.steps.is_empty());
    assert_eq!(w.wants, ["Bugs\tA bug."]);
    assert!(w.locked);
}

#[test]
fn an_add_during_the_session_runs_one_more_session() {
    let mut w = world("queues");
    w.during = titles(&["Bugs\tMeanwhile."]);
    assert_eq!(groom_on(&mut w, "Queue", &titles(&["First."])), 2);
    assert_eq!(sessions(&w), 2);
    assert!(w.steps.contains(&"say groom: 1 added to Bugs".to_string()));
    assert!(w.tasks[1].contains(r#"New: "Meanwhile."."#));
    assert!(w.wants.is_empty() && !w.locked);
}

#[test]
fn a_session_cut_by_the_limit_wants_its_lines_again_and_ends() {
    for (limited, offline) in [(true, false), (false, true)] {
        let mut w = world("queues");
        (w.limited, w.offline) = (limited, offline);
        assert_eq!(groom_on(&mut w, "Bugs", &titles(&["A bug."])), 0);
        assert_eq!(sessions(&w), 1);
        assert_eq!(
            w.steps.last().unwrap(),
            &format!("say groom: {DID}"),
            "what it did is still said"
        );
        assert_eq!(w.wants, ["Bugs\tA bug."]);
        assert!(!w.locked);
    }
}

#[test]
fn a_clean_add_runs_no_session() {
    let mut w = world("queues");
    w.clean = true;
    assert_eq!(
        groom_on(&mut w, "Refactor", &titles(&["A clean one.", "Another."])),
        0
    );
    assert_eq!(w.asked, ["A clean one.", "Another."]);
    assert_eq!(
        w.steps,
        ["say groom: 2 added to the Refactor lane: the code check found nothing, no session"]
    );
    assert!(w.wants.is_empty() && !w.locked);

    let mut flagged = world("queues");
    assert_eq!(
        groom_on(&mut flagged, "Refactor", &titles(&["A flagged one."])),
        1
    );
    assert_eq!(sessions(&flagged), 1);
}

#[test]
fn a_sweep_runs_the_task_and_none_due_runs_none() {
    let mut w = world("all");
    w.sweep = Some("Sweep these.".into());
    assert!(sweep_on(&mut w));
    assert_eq!(
        w.steps,
        [
            "sweepTask",
            "groomed",
            "begin",
            "session groom",
            &format!("say groom: {DID}")
        ]
    );
    assert_eq!(w.tasks, ["Sweep these."]);
    assert!(!w.locked);

    let mut none = world("all");
    assert!(!sweep_on(&mut none));
    assert_eq!(none.steps, ["sweepTask"]);
    assert!(!none.locked);
}

#[test]
fn a_sweep_that_meets_a_held_lock_waits_then_runs() {
    let mut w = world("all");
    (w.locked, w.waits, w.sweep) = (true, 2, Some("Sweep these.".into()));
    assert!(sweep_on(&mut w));
    assert_eq!(
        w.steps,
        [
            "say groom: the sweep waits for the groom that runs",
            "wait",
            "wait",
            "sweepTask",
            "groomed",
            "begin",
            "session groom",
            &format!("say groom: {DID}")
        ]
    );
}

#[test]
fn wants_added_during_a_sweep_run_after_it() {
    let mut sweep = world("all");
    sweep.sweep = Some("Sweep these.".into());
    let mut queues = world("queues");
    queues.wants = titles(&["Queue\tAdded meanwhile."]);
    let mut tools = world("tools");
    assert_eq!(sweep_then(&mut sweep, &mut [&mut queues, &mut tools]), 2);
    assert!(queues.tasks[0].contains("New: \"Added meanwhile.\""));
    assert_eq!(sessions(&tools), 0);
}

#[test]
fn a_summary_with_a_count_is_told_once_and_a_chat_not_reached_is_one_line() {
    let mut w = world("queues");
    w.summary = "1 to later: A (tools: x) · 1 to queued: B (tools: y) · 0 deleted";
    groom_on(&mut w, "Bugs", &titles(&["A bug."]));
    assert_eq!(
        w.told,
        ["groom: 1 to later: A (tools: x) · 1 to queued: B (tools: y) · 0 deleted"]
    );

    let mut folded = world("all");
    (folded.sweep, folded.summary) = (
        Some("Refill.".into()),
        "0 to later · 0 deleted · 1 folded: C (refactor: z)",
    );
    sweep_on(&mut folded);
    assert_eq!(
        folded.told.len(),
        1,
        "a sweep that folded did something too"
    );

    let mut idle = world("queues");
    idle.summary = "0 to later · 0 deleted";
    groom_on(&mut idle, "Bugs", &titles(&["A bug."]));
    assert!(idle.told.is_empty());
    assert!(idle
        .steps
        .contains(&"say groom: 0 to later · 0 deleted".to_string()));

    let mut far = world("queues");
    far.unreached = Some("no live session named pr-watch-dev");
    groom_on(&mut far, "Bugs", &titles(&["A bug."]));
    let lines: Vec<&String> = far
        .steps
        .iter()
        .filter(|s| s.starts_with("say groom: pr-watch-dev not reached"))
        .collect();
    assert_eq!(
        lines,
        ["say groom: pr-watch-dev not reached (no live session named pr-watch-dev)"]
    );

    assert!(
        acted("0 to later · 12 deleted")
            && !acted("0 to later · 0 deleted")
            && !acted("01 deleted")
    );
}

#[test]
fn the_prompts_name_their_lists_and_never_ask() {
    use prw_dev::cmds::groomcheck::{sweep, world as gw};
    let no_list = Regex::new(r"BUILDING\.md").unwrap(); // BUILDING.md is named only for the Kinds line of its rules, never as a list
    let old = Regex::new(r###"one place down|tests-work\.md|\(in order\)|WORK\.md's (Queue|Bugs|Done|"##)|under "?Waiting for the maintainer|In progress, Waiting for the maintainer|work\.md \(its intro\)"###).unwrap();
    let sw = sweep::prompt(
        Path::new("/t"),
        &gw::World {
            repo: PathBuf::from("/r"),
            ..Default::default()
        },
        0,
        sweep::Sweep::Weekly,
        &[],
        &[],
        &[],
    );
    for (scope, list, task) in [
        (
            "queues",
            "<queue|bugs|refactor>",
            groom_prompt("/t", "/r", "queues", &titles(&["New."])),
        ),
        (
            "tools",
            "tools",
            groom_prompt("/t", "/r", "tools", &titles(&["New."])),
        ),
        ("sweep", "<list>", sw.clone()),
    ] {
        let mv = format!("/t/board-window/target/release/prw-dev run groom move {list} \"<title start>\" <to> \"<why>\"");
        let cut = format!(
            "/t/board-window/target/release/prw-dev run groom cut {list} \"<title start>\" <file>"
        );
        for words in [
            mv.as_str(),
            cut.as_str(),
            "queued",
            "later",
            "parked",
            "done",
            "To put a queued item first in its lane, mark it VIP: /t/board-window/target/release/prw-dev run vip <queue|bugs|testfix|tools|refactor> \"<title start>\"",
            "queue",
            "bugs",
            "refactor",
            "tools",
            "Why:",
            "Replaced by:",
            "Proof:",
            "Lost if deleted:",
            "kept, not cut",
            "Order only with a need, VIP or \"Placed: last\"",
            "Fold by feature, in every lane: all the items for one feature, such as the gallery items or the New ticket chat items, become one item shipped in parts. Items linked by Needs become its parts, in the order of their Needs.",
            "A file both only name is no reason to fold: README, DECISIONS, CHANGELOG, or a mod.rs, lib.rs or main.rs list",
            "Built in <N> parts: 1 <what part 1 does>; 2 <what part 2 does>",
        ] {
            assert!(task.contains(words), "{scope}: {words}");
        }
        assert!(
            !task.contains("Items linked by Needs stay apart")
                && !task.contains("for the same goal"),
            "{scope}: the same-code rule is widened (DECISIONS, 2026-11-14)"
        );
        assert!(
            !task.contains("never change an item's words")
                && !task.contains("Leave everything else as it is"),
            "{scope}"
        );
        assert!(
            !has(&task, "(?i)groom ask|asks? about|ask the maintainer"),
            "{scope}: the groom never asks (the maintainer, 2026-11-08)"
        );
        assert!(
            !task.contains("remove-<name>") && !task.contains("Once a day"),
            "{scope}"
        );
        assert!(
            !has(&task, "(?i)\\bpin(s|ned)?\\b"),
            "{scope}: one mark puts an item first, VIP"
        );
        assert!(
            task.ends_with("End with exactly one last line: READY groom, or FAILED groom · <why>."),
            "{scope}"
        );
    }
    for scope in ["queues", "tools"] {
        let task = groom_prompt("/t", "/r", scope, &titles(&["New."]));
        for words in [
            "(a) two or more S · docs items fold into one docs item",
            "(b) two or more small refactor items (title starting \"Move-out:\", S or M) fold into an open wave of at most 6 parts, or a new wave; L and XL stay alone",
            "(c) an item's kind follows the Kinds line in /r/BUILDING.md's Rules for building",
            "code a queued spec's later step rewrites anyway is left as it is",
            "the newer decision wins",
            "a Needs loop is broken by the DECISIONS order",
            "To fold: ",
            "every part's facts and every maintainer line",
            "/t/board-window/target/release/prw-dev run overlap \"<title start>\"",
            "about 10 lines",
            "XL is split",
            "tests/architecture.json",
            "bin/<feature>/",
            "New: \"New.\".",
        ] {
            assert!(task.contains(words), "{scope}: {words}");
        }
        assert_eq!(
            no_list.find_iter(&task).count(),
            task.matches("BUILDING.md's Rules for building").count(),
            "{scope}"
        );
        assert!(!old.is_match(&task), "{scope}");
    }
    let q = groom_prompt("/t", "/r", "queues", &titles(&["New bug."]));
    assert!(has(
        &q,
        r"\(/t/queue/app/\), the Bugs \(/t/queue/bugs/\), the Refactor lane \(/t/queue/refactor/\), the parked ones .* one file per item\. Read the new items first"
    ));
    for words in [
        "against DECISIONS.md (git -C /r show origin/main:DECISIONS.md",
        "git -C /r log -5 -p origin/main -- DECISIONS.md decisions/",
        "later/refactor/",
        "/t/board-window/target/release/prw-dev run groom move <queue|bugs|refactor> \"<title start>\" done \"<sha>",
        "folded into",
        "/t/board-window/target/release/prw-dev run queue-add <name> <file> [--lane bugs for a Bugs item, --lane refactor for a Refactor item] --force",
    ] {
        assert!(q.contains(words), "{words}");
    }
    let tools = groom_prompt("/t", "/r", "tools", &titles(&["A tool."]));
    for words in [
        "the item files in /t/queue/tools/",
        "/t/board-window/target/release/prw-dev run groom move tools \"<title start>\" done \"<sha>",
        "/t/board-window/target/release/prw-dev run queue-add <name> <file> --lane tools --force, then for each part still queued /t/board-window/target/release/prw-dev run groom drop tools ",
    ] {
        assert!(tools.contains(words), "{words}");
    }
    assert!(!tools.contains("inbox") && !tools.contains("work.md"));

    let mut w = world("tools");
    groom_on(&mut w, "tools", &titles(&["A tool."]));
    assert!(w
        .steps
        .contains(&"say groom: 1 added to the tools' queue".to_string()));
    assert_eq!(w.tasks[0], tools);
}

#[test]
fn an_add_and_a_sweep_start_the_groom_row() {
    let mut add = world("queues");
    assert_eq!(groom_on(&mut add, "Queue", &titles(&["One."])), 1);
    assert!(add.steps.contains(&"session groom".to_string()));

    let mut sw = world("all");
    sw.sweep = Some("Sweep it.".into());
    assert!(sweep_on(&mut sw));
    assert!(sw.steps.contains(&"session groom".to_string()));
}

/// A fresh tools folder with its state folder, gone when the test ends
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("groomrun-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).unwrap();
        Temp(dir)
    }

    fn state(&self, name: &str) -> PathBuf {
        self.0.join("state").join(name)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The file last changed that many seconds ago
fn ago(path: &Path, seconds: u64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(seconds))
        .unwrap();
}

fn me() -> String {
    std::process::id().to_string()
}

#[test]
fn wants_are_taken_in_one_step() {
    let t = Temp::new("wants");
    let mut w = real(&t.0, "queues");
    w.want(&titles(&["Bugs\tOne.", "Queue\tTwo."]));
    w.want(&titles(&["Bugs\tThree."]));
    assert_eq!(w.wanted(), ["Bugs\tOne.", "Queue\tTwo.", "Bugs\tThree."]);
    assert_eq!(w.take(), ["Bugs\tOne.", "Queue\tTwo.", "Bugs\tThree."]);
    assert!(w.wanted().is_empty() && w.take().is_empty());
    w.want(&titles(&["Bugs\tFour."])); // an add after a take starts a new file
    assert_eq!(w.take(), ["Bugs\tFour."]);
    assert!(!t.state(&format!(".groom-wanted.{}", me())).exists());

    let mut tools = real(&t.0, "tools"); // the tools' scope has its own wants file and lock
    tools.want(&titles(&["tools\tA tool."]));
    assert!(t.state(".groom-wanted-tools").exists());
    assert!(tools.lock());
    assert_eq!(
        fs::read_to_string(t.state(".groom-tools.lock")).unwrap(),
        me()
    );
}

#[test]
fn a_dead_holders_lock_is_taken_over_and_a_live_ones_is_not() {
    let t = Temp::new("lock");
    let lock = t.state(".groom.lock");
    let mut w = real(&t.0, "queues");
    assert!(w.lock() && !w.lock(), "taken once");
    w.unlock();
    assert!(!lock.exists());

    fs::write(&lock, me()).unwrap();
    assert!(!w.lock(), "a live holder's");
    fs::write(&lock, "999999").unwrap();
    assert!(w.lock(), "a dead holder's");
    assert_eq!(fs::read_to_string(&lock).unwrap(), me());
    assert!(!t.state(".groom.lock.takeover").exists());

    ago(&lock, 3 * 3600);
    assert!(
        w.lock(),
        "a live pid younger than its lock: a pid a reboot gave away"
    );
    w.unlock();
    fs::write(&lock, "1").unwrap(); // launchd, up since boot
    let (up, _) = run_of("1").unwrap();
    ago(&lock, up.saturating_sub(60));
    assert!(
        !w.lock(),
        "an older live holder keeps its lock however long it waited"
    );
    w.unlock();
    fs::write(&lock, "").unwrap();
    assert!(!w.lock(), "no pid yet: its holder is still writing");
    ago(&lock, 60);
    assert!(w.lock());
    w.unlock();

    // a takeover guard another runner holds: no lock taken; one left long ago is cleared
    fs::write(&lock, "999999").unwrap();
    fs::write(t.state(".groom.lock.takeover"), "1").unwrap();
    assert!(!w.lock());
    ago(&t.state(".groom.lock.takeover"), 120);
    assert!(w.lock());
}

#[test]
fn the_sweep_takes_both_locks_or_none() {
    let t = Temp::new("both");
    let (mut all, mut tools) = (real(&t.0, "all"), real(&t.0, "tools"));
    fs::write(t.state(".groom-tools.lock"), me()).unwrap(); // a tools groom holds its lock
    assert!(!all.lock());
    assert!(
        !t.state(".groom.lock").exists(),
        "the first lock is let go when the second is not taken"
    );
    fs::remove_file(t.state(".groom-tools.lock")).unwrap();
    assert!(all.lock());
    assert!(t.state(".groom.lock").exists() && t.state(".groom-tools.lock").exists());
    assert!(!tools.lock(), "an add's groom cannot run beside it");
    all.unlock();
    assert!(!t.state(".groom.lock").exists() && !t.state(".groom-tools.lock").exists());
}

#[test]
fn a_runners_call_wants_its_titles_and_a_wrong_call_exits_2() {
    let t = Temp::new("call");
    let call = |words: &[&str]| groom::main(&t.0, &titles(words));
    fs::write(t.state(".groom.lock"), me()).unwrap(); // a live holder: the titles are wanted, no session runs
    assert_eq!(call(&["queues", "Queue", "A.", "-B."]), 0);
    assert_eq!(
        fs::read_to_string(t.state(".groom-wanted")).unwrap(),
        "Queue\tA.\nQueue\t-B.\n"
    );
    assert_eq!(
        call(&["queues"]),
        0,
        "nothing added: only what is wanted already"
    );
    fs::write(t.state(".groom-tools.lock"), me()).unwrap();
    assert_eq!(call(&["tools", "tools", "A tool."]), 0);
    assert_eq!(
        fs::read_to_string(t.state(".groom-wanted-tools")).unwrap(),
        "tools\tA tool.\n"
    );

    for wrong in [
        &["queues", "Queue"][..],
        &["queues", "Bogus", "A."],
        &["tools", "--help"],
        &["all"],
        &["sweep", "now"],
    ] {
        assert_eq!(call(wrong), 2, "{wrong:?}");
    }
    assert_eq!(
        fs::read_to_string(t.state(".groom-wanted")).unwrap(),
        "Queue\tA.\nQueue\t-B.\n",
        "a wrong call wants nothing"
    );
    assert!(
        !t.state(".groomed").exists() && !t.state("groom.json").exists(),
        "no session began"
    );
}
