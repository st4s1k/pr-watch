use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::loops::build::cloud::BuildCloud;
use prw_dev::loops::build::git::Git;
use prw_dev::loops::build::queue::{BuildQueue, QueueListed};
use prw_dev::loops::build::sessions::Sessions;
use prw_dev::loops::build::ship::{BuildShip, ParkedBuilds};
use prw_dev::loops::build::BuildLoop;
use prw_dev::loops::passworld::{LoopEnd, PassWorld, GATE_WAIT, IDLE_WAIT};
use prw_dev::loops::pick::Pick;
use prw_dev::loops::plan::Ask;
use prw_dev::reader::items::Priority;
use prw_dev::reader::parts::Parts;
use prw_dev::reader::settings::RunsWhere;
use prw_dev::session::end::Cutoff;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::waits::LOOK;
use prw_dev::session::End;
use prw_dev::ship::taken::Taken;
use prw_dev::ship::Replayed;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;

const NET_WAIT: u64 = 300;
const HALF_HOUR: u64 = 1800;
const BETWEEN: u64 = 30;
const UNREAD_A: &str = "  the queue could not be read for \"A.\": taken as still queued";
const UNREAD_PARTS: &str = "  the queue could not be read for \"Parts.\": taken as still queued";

#[derive(Default)]
struct Cloud {
    on: bool,
    off_origin: bool,
    push_fails: bool,
}

#[derive(Default)]
struct Worktree {
    behind: bool,
    no_follow: bool,
    lost_commit: bool,
}

#[derive(Default)]
struct LoopFlags {
    new_code: bool,
    idling: bool,
    off: bool,
}

#[derive(Default)]
struct QueueFlags {
    asked: bool,
    names_parts: bool,
    unread: bool,
}

#[derive(Default)]
struct Kit {
    lane: String,
    steps: Vec<String>,
    standings: Vec<String>,
    stops: Vec<prw_dev::standing::Stop>,
    said: Vec<String>,
    tasks: Vec<String>,
    asks: Vec<(String, Ask)>,
    titles: Vec<String>,
    pasts: Vec<bool>,
    marks: Vec<usize>,
    pictures: Vec<bool>,
    pictured: Vec<String>,
    slept: u64,
    drops: usize,
    items: Vec<(String, String)>,
    raw_work: Option<Vec<Pick>>,
    sessions: Vec<End>,
    stop_after: usize,
    ships: Vec<String>,
    flying: Option<String>,
    worktree: Worktree,
    record: Option<(String, String)>,
    first_title: String,
    shipped: String,
    mark_after: Option<fn(&str) -> String>,
    replays: Vec<Replayed>,
    takes: Vec<Taken>,
    no_park: bool,
    still_queued: Vec<String>,
    gates: Vec<bool>,
    weeks: Vec<bool>,
    bug_counts: Vec<Option<usize>>,
    lifted: Vec<Pick>,
    hide_shipping: bool,
    on_main: Vec<String>,
    head: String,
    rechecks: Vec<Vec<String>>,
    commit_subjects: Vec<String>,
    refused: String,
    stopping: bool,
    restart_looks: u32,
    stop_at_slept: Option<u64>,
    flags: LoopFlags,
    over: Option<u32>,
    wait: String,
    queue: QueueFlags,
    on_session: Option<fn(&mut Kit)>,
    on_park: Option<fn(&mut Kit)>,
    on_ready: Option<fn(&mut Kit) -> prw_dev::session::waits::Ready>,
    on_shipped: Option<fn(&mut Kit)>,
    shipped_count: usize,
    part_files: Vec<(String, u32, String)>,
    dropped: Vec<(String, u32)>,
    not_commits: Vec<String>,
    files: HashMap<String, String>,
    writes: Vec<(String, String)>,
    plan: String,
    touches: Vec<String>,
    item_size: String,
    cloud: Cloud,
    tries: usize,
    compare: String,
    here: Vec<String>,
    branches: Vec<String>,
    pushed: Vec<String>,
    parked_builds: HashMap<String, String>,
    parked_from: HashMap<String, String>,
}

fn ended(result: &str, model: &str) -> End {
    let none = LimitWait {
        seconds: HALF_HOUR,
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

fn ready(sha: &str, title: &str) -> End {
    ended(&format!("READY {sha} {title}"), "opus")
}

fn next<T>(looks: &mut Vec<T>) -> Option<T> {
    (!looks.is_empty()).then(|| looks.remove(0))
}

const NAP_READS: usize = (IDLE_WAIT / LOOK) as usize;

fn napping<'a>(items: &[&'a str]) -> Vec<&'a str> {
    items
        .iter()
        .flat_map(|&item| {
            let naps = if item.is_empty() { NAP_READS } else { 0 };
            std::iter::once(item).chain(std::iter::repeat_n("", naps))
        })
        .collect()
}

fn pick(title: &str, body: &str) -> Pick {
    Pick {
        name: title.into(),
        title: title.into(),
        text: format!("**{title}** *(S · bug)* {body}"),
        size: "S".into(),
        level: Priority::Medium,
    }
}

fn tested(n: u32, extra: &str) -> Pick {
    pick(&format!("Item {n}."), &format!("{extra}Alone: `cargo nextest run -E 'package(=t) & (test(=a::test_{n}) | test(=test_{n}))'`."))
}

fn kit(lane: &str, items: &[&str], sessions: Vec<End>) -> Kit {
    Kit {
        lane: lane.into(),
        items: items
            .iter()
            .map(|title| (title.to_string(), "x".to_string()))
            .collect(),
        sessions,
        ..Kit::default()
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

    fn has(&self, step: &str) -> bool {
        self.steps.iter().any(|s| s == step)
    }

    fn count(&self, start: &str) -> usize {
        self.steps.iter().filter(|s| s.starts_with(start)).count()
    }

    fn starting(&self, start: &str) -> Vec<&str> {
        self.steps
            .iter()
            .filter(|s| s.starts_with(start))
            .map(String::as_str)
            .collect()
    }

    fn part_2_drops(&self) -> usize {
        let part_2 = ("Parts.".to_string(), 2);
        self.dropped.iter().filter(|d| **d == part_2).count()
    }

    fn says(&self, line: &str) -> bool {
        self.said.iter().any(|said| said == line)
    }

    fn said_like(&self, starts: &[&str]) -> Vec<&str> {
        self.said
            .iter()
            .filter(|line| starts.iter().any(|start| line.starts_with(start)))
            .map(String::as_str)
            .collect()
    }

    fn parts_left(&self, pick: &Pick) -> bool {
        let n = Parts::hand(&pick.text);
        let part = self
            .part_files
            .iter()
            .find(|(t, part, _)| *t == pick.title && *part == n)
            .map_or("", |(.., text)| text.as_str());
        Parts::left_by(part, &pick.text)
    }

    fn built(&self) -> Vec<&str> {
        self.tasks
            .iter()
            .map(|task| {
                task.split("Your item: ")
                    .nth(1)
                    .unwrap_or("")
                    .lines()
                    .next()
                    .unwrap_or("")
            })
            .collect()
    }
}

struct PassKit<'a>(&'a RefCell<Kit>);

impl PassWorld for PassKit<'_> {
    fn say(&mut self, line: &str) {
        self.0.borrow_mut().said.push(line.into());
    }
    fn sleep(&mut self, seconds: u64) {
        let mut w = self.0.borrow_mut();
        w.slept += seconds;
        if w.stop_at_slept.is_some_and(|at| w.slept >= at) {
            w.stopping = true;
        }
    }
    fn came(&mut self) -> bool {
        self.0.borrow().stopping
    }
    fn restart_held(&mut self) -> bool {
        let mut w = self.0.borrow_mut();
        let held = w.restart_looks > 0;
        w.restart_looks = w.restart_looks.saturating_sub(1);
        held
    }
    fn unstop(&mut self) {
        self.0.borrow_mut().step("unstop".into());
    }
    fn gate(&mut self) -> bool {
        next(&mut self.0.borrow_mut().gates).unwrap_or(true)
    }
    fn week_full(&mut self) -> bool {
        next(&mut self.0.borrow_mut().weeks).unwrap_or(false)
    }
    fn room(&mut self) -> String {
        String::new()
    }
    fn now(&mut self) -> Zoned {
        date(2026, 10, 20)
            .at(11, 10, 0, 0)
            .to_zoned(TimeZone::system())
            .unwrap()
    }
    fn gate_file(&mut self) -> String {
        String::new()
    }
    fn lock(&mut self) -> String {
        String::new()
    }
    fn idle(&mut self) -> bool {
        self.0.borrow().flags.idling
    }
    fn set_idle(&mut self, on: bool) {
        self.0.borrow_mut().flags.idling = on;
    }
    fn pause_mark(&mut self) -> String {
        String::new()
    }
    fn wait_now(&mut self) -> String {
        self.0.borrow().wait.clone()
    }
    fn waiting(&mut self, why: &str) {
        self.0.borrow_mut().wait = why.into();
    }
    fn code(&mut self) -> String {
        if self.0.borrow().flags.new_code {
            "b"
        } else {
            "a"
        }
        .into()
    }
    fn restart_me(&mut self) {}
    fn standing_stage(&mut self, stage: prw_dev::standing::Stage, item: &str) {
        self.0
            .borrow_mut()
            .standings
            .push(format!("standing {stage:?} {item}").trim_end().to_string());
    }
    fn standing_stop(&mut self, stop: prw_dev::standing::Stop) {
        self.0.borrow_mut().stops.push(stop);
    }
}

impl Git for Roles {
    fn is_commit(&self, sha: &str) -> bool {
        !self.borrow().not_commits.iter().any(|word| word == sha)
    }
    fn dev(&self) -> String {
        "/w/pr-watch-work/dev".into()
    }
    fn on_main(&self, sha: &str) -> bool {
        self.borrow().on_main.iter().any(|on| on == sha)
    }
    fn dev_tree(&self) {
        self.borrow_mut().step("dev tree".into());
    }
    fn fetch(&self) {}
    fn main_head(&self) -> String {
        let w = self.borrow();
        if w.head.is_empty() {
            "main0".into()
        } else {
            w.head.clone()
        }
    }
    fn subjects(&self, _from: &str, _to: &str) -> Vec<String> {
        self.borrow().commit_subjects.clone()
    }
    fn take_main(&self) -> Taken {
        next(&mut self.borrow_mut().takes).unwrap_or_default()
    }
    fn replay(&self, sha: &str, onto: &str, from: &str) -> Replayed {
        let mut w = self.borrow_mut();
        w.step(format!("replay {sha} onto {onto} from {from}"));
        next(&mut w.replays).unwrap_or_else(|| Replayed::On(format!("{sha}'")))
    }
    fn set_aside(&self, base: &str) {
        self.borrow_mut().step(format!("set aside {base}"));
    }
    fn keep(&self) {
        self.borrow_mut().step("keep".into());
    }
    fn touched(&self, _from: &str, _to: &str, _paths: &[String]) -> Option<Vec<String>> {
        let w = self.borrow();
        (!w.worktree.lost_commit).then(|| w.touches.clone())
    }
    fn read(&self, path: &str) -> String {
        let w = self.borrow();
        let named = path
            .strip_prefix("/t/state/items/")
            .and_then(|s| s.strip_suffix(".item"))
            .and_then(|s| s.rsplit_once(".part-"));
        if let Some((title, n)) = named {
            return w
                .part_files
                .iter()
                .find(|(t, part, _)| t == title && n.parse() == Ok(*part))
                .map_or(String::new(), |(.., text)| text.clone());
        }
        if let Some(text) = w.files.get(path).filter(|text| !text.is_empty()) {
            return text.clone();
        }
        match (
            std::path::Path::new(path)
                .extension()
                .is_some_and(|e| e == "md"),
            w.plan.is_empty(),
        ) {
            (false, _) => String::new(),
            (true, true) => "THE PLAN".into(),
            (true, false) => w.plan.clone(),
        }
    }
    fn write(&self, path: &str, text: &str) {
        let mut w = self.borrow_mut();
        w.writes.push((path.into(), text.into()));
        w.files.insert(path.into(), text.into());
    }
}

impl BuildCloud for Roles {
    fn runs_on(&self) -> RunsWhere {
        if self.borrow().cloud.on {
            RunsWhere::Cloud
        } else {
            RunsWhere::Mac
        }
    }
    fn cloud_tries(&self, _: &str) -> usize {
        self.borrow().tries
    }
    fn commit_here(&self, sha: &str) -> bool {
        self.borrow().here.iter().any(|h| h == sha)
    }
    fn on_origin(&self, _: &str) -> bool {
        !self.borrow().cloud.off_origin
    }
    fn local_branches(&self, _: &str) -> Vec<String> {
        self.borrow().branches.clone()
    }
    fn push_branch(&self, branch: &str) -> bool {
        let mut w = self.borrow_mut();
        w.pushed.push(branch.into());
        !w.cloud.push_fails
    }
    fn cloud_prompt(&self) -> String {
        "CLOUD PROMPT".into()
    }
    fn cloud_compare(&self) -> Option<String> {
        let w = self.borrow();
        (!w.compare.is_empty()).then(|| w.compare.clone())
    }
}

impl BuildQueue for Roles {
    fn lane(&self) -> String {
        self.borrow().lane.clone()
    }
    fn new_items(&self) -> Vec<String> {
        vec![]
    }
    fn groom(&self, _added: &[String]) {
        self.borrow_mut().step("groom".into());
    }
    fn turn(&self, _item: &str) {}
    fn work_at(&self, sha: &str) -> Vec<Pick> {
        let mut w = self.borrow_mut();
        w.step(format!("base {sha}"));
        if let Some(raw) = w.raw_work.clone() {
            let shipping = w
                .flying
                .is_some()
                .then(|| w.titles.last().cloned())
                .flatten()
                .filter(|_| w.hide_shipping);
            return raw
                .into_iter()
                .filter(|p| Some(&p.title) != shipping.as_ref() || w.parts_left(p))
                .collect();
        }
        let (title, body) = next(&mut w.items).unwrap_or_else(|| {
            w.stopping = true;
            Default::default()
        });
        if title.is_empty() {
            vec![]
        } else {
            [vec![pick(&title, &body)], w.lifted.clone()].concat()
        }
    }
    fn item_text(&self, title: &str) -> String {
        let w = self.borrow();
        if w.queue.unread {
            return String::new();
        }
        w.raw_work
            .as_ref()
            .and_then(|work| {
                work.iter()
                    .find(|p| p.title == title)
                    .map(|p| p.text.clone())
            })
            .or_else(|| {
                w.items
                    .iter()
                    .find(|(t, _)| t == title)
                    .map(|(t, b)| pick(t, b).text)
            })
            .or_else(|| {
                w.lifted
                    .iter()
                    .find(|p| p.title == title)
                    .map(|p| p.text.clone())
            })
            .or_else(|| w.still_queued.iter().find(|t| *t == title).cloned())
            .unwrap_or_default()
    }
    fn first_item(&self, _sha: &str) -> String {
        self.borrow().first_title.clone()
    }
    fn part_path(&self, item: &str, n: u32) -> String {
        let w = self.borrow();
        if w.queue.names_parts || w.part_files.iter().any(|(title, ..)| title == item) {
            format!("/t/state/items/{item}.part-{n}.item")
        } else {
            String::new()
        }
    }
    fn drop_part(&self, item: &str, n: u32) {
        let mut w = self.borrow_mut();
        w.drops += 1;
        w.dropped.push((item.to_string(), n));
        w.part_files
            .retain(|(title, part, _)| !(title == item && *part == n));
    }
    fn parts(&self, _item: &str) -> usize {
        0
    }
    fn claim(&self, item: &str) -> bool {
        item != self.borrow().refused
    }
    fn first_lifted(&self) -> Option<Pick> {
        let w = self.borrow();
        let shipping = w
            .flying
            .is_some()
            .then(|| w.titles.last().cloned())
            .flatten()
            .filter(|_| w.hide_shipping);
        w.lifted
            .iter()
            .find(|p| Some(&p.title) != shipping.as_ref() || w.parts_left(p))
            .cloned()
    }
    fn picture_ready(&self, pick: &Pick) -> bool {
        let mut w = self.borrow_mut();
        w.pictured.push(pick.title.clone());
        next(&mut w.pictures).unwrap_or(true)
    }
    fn drop_item(&self, title: &str, why: &str) {
        self.borrow_mut().step(format!("drop {title}: {why}"));
    }
    fn later_item(&self, title: &str, why: &str) {
        let mut w = self.borrow_mut();
        w.step(format!("later {title}: {why}"));
        (w.raw_work, w.stopping) = (Some(vec![]), true);
    }
}

impl BuildShip for Roles {
    fn test_rules(&self, base: &str) -> String {
        format!("RULES@{base}")
    }
    fn ship(&self, sha: &str, title: &str, past: bool) {
        let mut w = self.borrow_mut();
        w.step(format!("ship {sha}"));
        w.pasts.push(past);
        w.titles.push(title.into());
        let answer = next(&mut w.ships).unwrap_or_else(|| "shipped".into());
        if answer == "shipped"
            && w.lifted
                .iter()
                .any(|p| p.title == title && !Parts::not_last(&p.text))
        {
            w.step("left the queue".into());
            w.lifted.retain(|p| p.title != title);
        }
        match (answer.as_str(), w.mark_after) {
            (_, Some(mark)) => w.shipped = mark(sha),
            ("shipped", _) => w.shipped = sha.into(),
            ("parked", _) => w.shipped = "main-after-park".into(),
            _ => {}
        }
        w.record = (answer == "held").then(|| (sha.to_string(), title.to_string()));
        w.flying = Some(answer);
    }
    fn resumable(&self) -> Option<(String, String)> {
        let mut w = self.borrow_mut();
        let record = w.record.take();
        if record.is_some() {
            w.step("resumable".into());
        }
        record
    }
    fn held_behind(&self) -> bool {
        let w = self.borrow();
        w.worktree.behind && w.flying.is_some()
    }
    fn follow(&self, sha: &str, _from: &str, title: &str) -> String {
        let mut w = self.borrow_mut();
        w.step(format!("follow {sha} {title}"));
        if w.worktree.no_follow {
            return String::new();
        }
        w.record = w.record.take().map(|(_, first)| (sha.to_string(), first));
        sha.to_string()
    }
    fn shipped(&self) -> String {
        let (answer, then) = {
            let mut w = self.borrow_mut();
            let answer = w.flying.take().expect("a ship was started");
            w.shipped_count += 1;
            (answer, w.on_shipped)
        };
        if let Some(then) = then {
            then(&mut self.borrow_mut());
        }
        answer
    }
    fn last_shipped(&self) -> String {
        self.borrow().shipped.clone()
    }
    fn park(&self, sha: &str, why: &str, title: &str) -> bool {
        let then = {
            let mut w = self.borrow_mut();
            w.step(format!("park {sha}: {why}"));
            w.titles.push(title.into());
            w.on_park
        };
        if let Some(then) = then {
            then(&mut self.borrow_mut());
        }
        !self.borrow().no_park
    }
    fn retry_alone(&self, title: &str, why: &str) -> bool {
        let mut w = self.borrow_mut();
        w.step(format!("retry {title}: {why}"));
        w.titles.push(title.into());
        true
    }
    fn sweep(&self, verb: &str) {
        self.borrow_mut().step(format!("sweep {verb}"));
    }
    fn recheck(&self, sha: &str, tests: &[String]) -> Option<Vec<String>> {
        let mut w = self.borrow_mut();
        w.step(format!("recheck {sha} {}", tests.join(" ")));
        Some(next(&mut w.rechecks).unwrap_or_else(|| tests.to_vec()))
    }
    fn bugs_queued(&self) -> Option<usize> {
        let mut w = self.borrow_mut();
        if w.bug_counts.len() > 1 {
            w.bug_counts.remove(0)
        } else {
            w.bug_counts.first().copied().unwrap_or(Some(0))
        }
    }
    fn mark_bugs(&self, n: usize) {
        self.borrow_mut().marks.push(n);
    }
}

impl QueueListed for Roles {
    fn listed(&self, title: &str) -> Option<bool> {
        let unread = self.borrow().queue.unread;
        (!unread).then(|| !self.item_text(title).is_empty())
    }
}

impl ParkedBuilds for Roles {
    fn parked_build(&self, title: &str) -> Option<String> {
        self.borrow().parked_builds.get(title).cloned()
    }
    fn drop_parked(&self, title: &str) {
        let mut w = self.borrow_mut();
        w.step(format!("drop parked {title}"));
        w.parked_builds.remove(title);
    }
    fn keep_build(&self, title: &str, sha: &str, from: &str) {
        let mut w = self.borrow_mut();
        w.step(format!("keep build {title} {sha}"));
        w.parked_builds.insert(title.into(), sha.into());
        w.parked_from.insert(sha.into(), from.into());
    }
    fn parked_from(&self, sha: &str) -> String {
        self.borrow()
            .parked_from
            .get(sha)
            .cloned()
            .unwrap_or_default()
    }
}

impl Sessions for Roles {
    fn off_subscription(&self) -> bool {
        self.borrow().flags.off
    }
    fn prompt(&self) -> String {
        "PROMPT\n".into()
    }
    fn plan_prompt(&self) -> String {
        "PLANPROMPT\n".into()
    }
    fn review_prompt(&self) -> String {
        "REVIEW".into()
    }
    fn review_on(&self, size: &str) -> String {
        (if size == "M" {
            "opus high off"
        } else {
            "fable high off"
        })
        .into()
    }
    fn plan_file(&self, slug: &str) -> String {
        format!("/t/state/plans/x-{slug}.md")
    }
    fn plan_path(&self, slug: &str) -> String {
        self.plan_file(slug)
    }
    fn session(&self, task: &str, label: &str, size: &str, _item: &str, ask: &Ask) -> End {
        let then = {
            let mut w = self.borrow_mut();
            w.step(format!("session {label}"));
            w.tasks.push(task.into());
            w.asks.push((size.into(), ask.clone()));
            w.on_session
        };
        if let Some(then) = then {
            then(&mut self.borrow_mut());
        }
        let mut w = self.borrow_mut();
        if w.stop_after == w.tasks.len() {
            w.stopping = true;
        }
        next(&mut w.sessions).unwrap_or_else(|| ended("", "opus"))
    }
    fn ready(&self) -> prw_dev::session::waits::Ready {
        let on_ready = self.borrow().on_ready;
        on_ready.map_or(
            prw_dev::session::waits::Ready::Go { waited: false },
            |ready| ready(&mut self.borrow_mut()),
        )
    }
    fn over(&self) -> Option<u32> {
        self.borrow().over
    }
    fn leave(&self) {
        self.borrow_mut().step("leave".into());
    }
}

struct Roles(RefCell<Kit>);

impl std::ops::Deref for Roles {
    type Target = RefCell<Kit>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

fn run_first(w: &mut Kit, first: &str) -> LoopEnd {
    let cell = Roles(RefCell::new(std::mem::replace(w, kit("", &[], vec![]))));
    let mut pass = PassKit(&cell.0);
    let out = BuildLoop::new(&mut pass, &cell, &cell, &cell, &cell, &cell).run(first);
    *w = cell.0.into_inner();
    out
}

fn run(w: &mut Kit) -> LoopEnd {
    run_first(w, "")
}

#[test]
fn an_item_is_built_on_main_and_shipped_beside_the_next_pass() {
    let mut w = kit("", &napping(&["First.", ""]), vec![ready("sha1", "First.")]);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    let built = [
        "dev tree",
        "groom",
        "base main0",
        "keep",
        "sweep stamp",
        "session build",
        "sweep used",
        "ship sha1",
        "groom",
        "base sha1",
    ];
    let nap = ["base sha1"; NAP_READS];
    let end = ["groom", "base main0", "unstop"];
    assert_eq!(w.steps, [&built[..], &nap, &end].concat());
    assert_eq!(
        w.said,
        [
            "start: First.",
            "no features queued: waiting for one",
            "STOP file: the wait ends",
            "stopped (STOP file)"
        ]
    );
    assert!(w.tasks[0].starts_with("PROMPT\n\nRUNNER NOTE, overrides step 1's base: build on commit main0, not origin/main: `git -C ../pr-watch-work/dev checkout -B <branch> main0`."), "{}", w.tasks[0]);
    assert!(
        w.tasks[0].ends_with("one item behind).\n\nYour item: First.\n\n**First.** *(S · bug)* x"),
        "{}",
        w.tasks[0]
    );
}

#[test]
fn the_next_item_builds_on_the_one_being_shipped() {
    let mut w = kit(
        "",
        &["First.", "Second.", ""],
        vec![ready("sha1", "x"), ready("sha2", "x")],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.says("start: Second. (while the item before is tested)"));
    assert!(w.tasks[1].contains("build on commit sha1, not origin/main: `git -C ../pr-watch-work/dev checkout -B <branch> sha1`"));
    assert!(w.has("ship sha2"));
}

#[test]
fn a_worker_skips_the_item_the_other_one_builds() {
    let mut w = kit(
        "",
        &["First.", "Second.", ""],
        vec![ready("sha1", "Second.")],
    );
    w.refused = "First.".into();
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["Second."]);
    assert!(!w.says("start: First."));
}

#[test]
fn a_worker_over_the_count_ends_after_its_item() {
    let mut w = kit("", &["First.", "Second."], vec![ready("sha1", "First.")]);
    w.on_session = Some(|k| k.over = Some(1));
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        w.has("ship sha1") && w.has("leave") && !w.has("unstop"),
        "{:?}",
        w.steps
    );
    assert_eq!(
        w.said.last().unwrap(),
        "stopped: the lane's workers went down to 1; this one ends"
    );
    assert!(!w.says("start: Second."));
    assert_eq!(w.stops, vec![prw_dev::standing::Stop::Done]);
}

#[test]
fn a_busy_queue_ends_after_its_item_when_the_program_is_new() {
    let mut w = kit("", &["First.", "Second."], vec![ready("sha1", "First.")]);
    w.on_session = Some(|k| k.flags.new_code = true);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("ship sha1"), "{:?}", w.steps);
    assert_eq!(
        w.said.last().unwrap(),
        "its code changed: it starts again on the new files"
    );
    assert!(!w.says("start: Second."));
}

#[test]
fn its_stop_waits_for_the_item_being_shipped() {
    let mut w = kit("", &["First."], vec![ready("sha1", "x")]);
    w.stop_after = 1;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.steps[w.steps.len() - 2..], ["ship sha1", "unstop"]);
    assert_eq!(w.said.last().unwrap(), "stopped (STOP file)");
}

#[test]
fn a_stop_taken_back_while_the_item_ships_does_not_end_the_lane() {
    let mut w = kit(
        "",
        &["First.", "Second.", ""],
        vec![ready("sha1", "x"), ready("sha2", "x")],
    );
    w.stop_after = 1;
    w.on_shipped = Some(|k| {
        if k.shipped_count == 1 {
            k.stopping = false;
        }
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["First.", "Second."]);
    let second = w.steps.iter().rposition(|s| s == "session build").unwrap();
    assert!(
        !w.steps[..second].iter().any(|s| s == "unstop"),
        "{:?}",
        w.steps
    );
    let start = w.said.iter().position(|s| s == "start: Second.").unwrap();
    assert!(
        !w.said[..start].iter().any(|s| s == "stopped (STOP file)"),
        "{:?}",
        w.said
    );
}

#[test]
fn two_items_parked_in_a_row_stop_it_and_a_ship_between_counts_from_none() {
    let built = || vec![ready("a", "x"), ready("b", "x"), ready("c", "x")];
    let mut w = kit("", &["A.", "B.", "C."], built());
    w.ships = vec!["parked".into(), "parked".into()];
    assert_eq!(run(&mut w), LoopEnd::Stopping);
    assert_eq!(
        w.said.last().unwrap(),
        "stopping: two items parked in a row"
    );
    assert!(w.has("replay b onto main-after-park from a"));
    let mut again = kit("", &["A.", "B.", "C.", ""], built());
    again.ships = vec!["parked".into(), "shipped".into(), "parked".into()];
    assert_eq!(run(&mut again), LoopEnd::Stopped);
}

#[test]
fn a_ship_that_failed_stops_the_runner_once_the_next_build_ended() {
    for (answer, why) in [
        ("stopping", "the item being tested failed"),
        ("unpushed", "the push could not land"),
    ] {
        let mut w = kit("", &["A.", "B."], vec![ready("a", "x"), ready("b", "x")]);
        w.ships = vec![answer.into()];
        assert_eq!(run(&mut w), LoopEnd::Stopping);
        assert_eq!(w.said.last().unwrap(), &format!("stopping: {why}"));
        assert!(!w.has("ship b"));
    }
}

#[test]
fn an_item_that_does_not_move_is_built_twice_then_it_stops() {
    let mut w = kit(
        "",
        &["A.", "A.", "A."],
        vec![ready("a1", "x"), ready("a2", "x")],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopping);
    assert_eq!(
        w.said.last().unwrap(),
        "no progress on \"A.\" twice: stopping"
    );
    assert_eq!(w.count("session build"), 2);
}

#[test]
fn an_item_built_in_parts_moves_by_its_text() {
    let bodies = [
        "Five parts.",
        "Five parts. Part 1 built.",
        "Five parts. Part 1 built. Part 2 built.",
        "Five parts. Part 1 built. Part 2 built. Part 3 built.",
        "Five parts. Part 1 built. Part 2 built. Part 3 built. Part 4 built.",
    ];
    let mut w = kit(
        "",
        &[],
        (0..5).map(|n| ready(&format!("a{n}"), "x")).collect(),
    );
    w.items = bodies
        .iter()
        .map(|body| ("A.".to_string(), body.to_string()))
        .chain([Default::default()])
        .collect();
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("session build"), 5);
    assert_eq!(w.said_like(&["no progress"]), Vec::<&str>::new());
}

#[test]
fn an_item_is_replayed_onto_a_fixed_item_before_and_parked_when_it_does_not_replay() {
    let mut w = kit(
        "",
        &["A.", "B.", "C.", ""],
        vec![ready("a", "x"), ready("b", "x"), ready("c", "x")],
    );
    w.mark_after = Some(|sha| if sha == "a" { "a2".into() } else { sha.into() });
    w.replays = vec![Replayed::Failed, Replayed::On("c2".into())];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("replay b onto a2 from a"));
    assert!(
        w.has("park b: it does not rebase onto main after the item before it was fixed or parked")
    );
    assert!(w.has("base main0") && w.has("ship c"));
}

#[test]
fn an_item_whose_rebase_session_cannot_start_is_kept_not_parked() {
    let mut w = kit(
        "",
        &["A.", "B.", "C.", ""],
        vec![ready("a", "x"), ready("b", "x"), ready("c", "x")],
    );
    w.mark_after = Some(|sha| if sha == "a" { "a2".into() } else { sha.into() });
    w.replays = vec![Replayed::WaitsForSource, Replayed::On("c2".into())];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("replay b onto a2 from a"), "{:?}", w.steps);
    assert_eq!(w.count("park b"), 0, "{:?}", w.steps);
    assert!(w.has("keep build B. b"), "{:?}", w.steps);
    assert!(
        w.says("  the rebase session of b for \"B.\" cannot start now: kept for the next pass"),
        "{:?}",
        w.said
    );
    assert!(w.has("base main0") && w.has("ship c"), "{:?}", w.steps);
    assert_eq!(
        w.said_like(&["stopping: two items parked"]),
        Vec::<&str>::new()
    );
}

#[test]
fn a_rebase_that_cannot_start_after_a_park_is_no_second_park_in_a_row() {
    let mut w = kit(
        "",
        &["A.", "B.", "C.", ""],
        vec![ready("a", "x"), ready("b", "x"), ready("c", "x")],
    );
    w.ships = vec!["parked".into()];
    w.mark_after = Some(|sha| if sha == "a" { "a2".into() } else { sha.into() });
    w.replays = vec![Replayed::WaitsForSource];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("keep build B. b"), "{:?}", w.steps);
    assert_eq!(w.count("park b"), 0, "{:?}", w.steps);
    assert!(
        !w.says("stopping: two items parked in a row"),
        "{:?}",
        w.said
    );
    assert!(w.has("ship c"), "{:?}", w.steps);
}

#[test]
fn a_kept_build_after_a_park_is_replayed_from_the_commit_it_was_built_on() {
    let mut w = kit(
        "",
        &["A.", "B.", "C.", "B.", ""],
        vec![ready("a", "x"), ready("b", "x"), ready("c", "x")],
    );
    w.ships = vec!["parked".into()];
    w.mark_after = Some(|sha| if sha == "a" { "a2".into() } else { sha.into() });
    w.replays = vec![Replayed::WaitsForSource, Replayed::On("b2".into())];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("keep build B. b"), "{:?}", w.steps);
    let resumed = w.starting("replay b onto ");
    assert_eq!(resumed.len(), 2, "{:?}", w.steps);
    assert!(resumed[1].ends_with(" from a"), "{:?}", w.steps);
    assert!(w.has("ship b2"), "{:?}", w.steps);
}

#[test]
fn a_kept_build_is_replayed_when_its_item_is_picked_again() {
    let mut w = kit(
        "",
        &["A.", "B.", "C.", "B.", ""],
        vec![ready("a", "x"), ready("b", "x"), ready("c", "x")],
    );
    w.mark_after = Some(|sha| if sha == "a" { "a2".into() } else { sha.into() });
    w.replays = vec![Replayed::WaitsForSource, Replayed::On("b2".into())];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("ship b2"), "{:?}", w.steps);
    assert_eq!(
        w.built().iter().filter(|title| **title == "B.").count(),
        1,
        "{:?}",
        w.built()
    );
}

#[test]
fn the_ship_and_the_park_get_the_title_the_build_started_with() {
    let mut w = kit(
        "",
        &["A.", "B.", ""],
        vec![ready("a", "A, renamed."), ready("b", "B, renamed.")],
    );
    w.mark_after = Some(|_| "fixed".into());
    w.replays = vec![Replayed::Failed];
    assert_eq!(run_first(&mut w, "first0"), LoopEnd::Stopped);
    assert_eq!(w.titles, ["", "A.", "B."]);
}

#[test]
fn an_item_that_does_not_replay_and_cannot_be_parked_stops_it() {
    let mut w = kit(
        "",
        &["A.", "B."],
        vec![ready("a1234567", "x"), ready("b1234567", "x")],
    );
    w.mark_after = Some(|_| "fixed".into());
    w.replays = vec![Replayed::Failed];
    w.no_park = true;
    assert_eq!(run(&mut w), LoopEnd::Stopping);
    assert_eq!(
        w.said.last().unwrap(),
        "stopping: b123456 does not rebase onto the fixed item before"
    );
}

#[test]
fn waiting_parks_the_item_with_its_question_and_counts_no_park() {
    let mut w = kit(
        "",
        &["A.", "B.", "C.", ""],
        vec![
            ended("WAITING A. · q1", "opus"),
            ended("WAITING B. · q2", "opus"),
            ready("c", "x"),
        ],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        w.has("park -: waits for the maintainer: q1")
            && w.has("park -: waits for the maintainer: q2")
    );
    assert_eq!(w.titles[..2], ["A.", "B."]);
}

#[test]
fn waiting_with_a_park_that_fails_stops_it() {
    let mut w = kit("", &["A.", ""], vec![ended("WAITING A.", "opus")]);
    w.still_queued = vec!["A.".into()];
    w.no_park = true;
    assert_eq!(run(&mut w), LoopEnd::Stopping);
    assert!(w.has("park -: waits for the maintainer: no question given"));
    assert_eq!(w.said.last().unwrap(), "stopping: could not park A.");
    assert_eq!(w.stops, [prw_dev::standing::Stop::Error]);
}

#[test]
fn a_build_cut_off_is_the_same_item_again_later_set_aside_each_time() {
    let cut = |how: fn(&mut End)| {
        let mut end = ended("", "opus");
        how(&mut end);
        end
    };
    let resets = cut(|end| {
        (end.limited, end.limit_wait) = (
            true,
            LimitWait {
                seconds: 1500,
                again: "again at 20:51 (the limit resets 20:50)".into(),
            },
        );
    });
    let sessions = vec![
        resets,
        cut(|end| end.limited = true),
        cut(|end| end.offline = true),
        cut(|end| end.offline = true),
        ready("a", "x"),
    ];
    let mut w = kit("", &napping(&["A.", "A.", "A.", "A.", "A.", ""]), sessions);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    let said = [
        "  the account's usage limit: the same item again at 20:51 (the limit resets 20:50)",
        "  the account's usage limit: the same item again in 30 min",
        "  the network or the API is down: the same item again in 5 min",
        "  the network or the API is down: the same item again in 10 min",
    ];
    assert_eq!(w.said_like(&["  the"]), said);
    assert_eq!(w.count("set aside main0"), 4);
    assert_eq!(
        w.slept,
        1500 + HALF_HOUR + NET_WAIT + 2 * NET_WAIT + BETWEEN + IDLE_WAIT
    );
}

#[test]
fn cut_off_by_the_login_it_builds_again_with_no_wait() {
    let mut login = ended("", "opus");
    login.cutoff.login = true;
    let mut w = kit(
        "",
        &napping(&["A.", "A.", ""]),
        vec![login, ready("a", "x")],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.said_like(&["  the"]),
        ["  the login failed: the same item again once it works"]
    );
    assert_eq!(w.count("set aside main0"), 1);
    assert_eq!(w.said_like(&["stopping"]), Vec::<&str>::new());
    assert_eq!(w.slept, BETWEEN + IDLE_WAIT);
}

#[test]
fn an_idle_lane_starts_an_item_queued_during_its_nap_at_the_next_look() {
    let mut w = kit("", &["", "", "B.", "B."], vec![ready("sha1", "B.")]);
    w.stop_after = 1;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["B."]);
    assert_eq!(w.slept, LOOK);
    assert_eq!(
        w.said_like(&["no features"]),
        ["no features queued: waiting for one"]
    );
}

#[test]
fn an_idle_lane_with_an_empty_queue_reads_it_once_a_look() {
    let empty = vec![""; 1 + (IDLE_WAIT / LOOK) as usize];
    let mut w = kit("", &empty, vec![]);
    w.stop_at_slept = Some(IDLE_WAIT);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.slept, IDLE_WAIT);
    assert_eq!(w.count("base main0"), empty.len());
    assert_eq!(
        w.said_like(&["no features"]),
        ["no features queued: waiting for one"]
    );
    assert_eq!(w.built(), Vec::<&str>::new());
}

#[test]
fn a_stop_during_the_idle_nap_ends_it_at_once() {
    let mut w = kit("", &[""; 20], vec![]);
    w.stop_at_slept = Some(3 * LOOK);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.slept, 3 * LOOK);
    assert_eq!(
        w.said,
        [
            "no features queued: waiting for one",
            "STOP file: the wait ends",
            "stopped (STOP file)"
        ]
    );
}

#[test]
fn why_the_clone_waits_is_said_again_only_when_it_changes_or_comes_back() {
    let waits = |why: &str| Taken::Waits {
        why: why.into(),
        behind: 1,
    };
    let mut w = kit("", &[], vec![]);
    w.gates = vec![false; 7];
    w.takes = vec![
        waits("one"),
        waits("one"),
        Taken::Busy,
        waits("one"),
        waits("two"),
        Taken::Live,
        waits("two"),
    ];
    w.stop_at_slept = Some(7 * GATE_WAIT);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.said_like(&["  the clone"]),
        [
            "  the clone takes it later: one",
            "  the clone takes it later: two",
            "  the clone takes it later: two"
        ]
    );
    assert!(w.takes.is_empty(), "each pass asked, the gate shut");
}

#[test]
fn a_stopped_lane_leaves_the_clone_alone() {
    let mut w = kit("", &[], vec![]);
    w.stopping = true;
    w.takes = vec![Taken::Live];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.takes, [Taken::Live]);
}

#[test]
fn the_usage_gate_holds_the_next_build() {
    let mut w = kit("", &napping(&[""]), vec![]);
    w.gates = vec![false];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.said[0],
        "paused by the usage gate; looking again in 30 min, or as soon as the gate changes"
    );
    assert_eq!(w.slept, GATE_WAIT + IDLE_WAIT);
}

#[test]
fn a_lane_off_the_subscription_still_asks_the_gate() {
    let mut w = kit("", &[""], vec![]);
    w.flags.off = true;
    w.gates = vec![false];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.said[0],
        "paused by the usage gate; looking again in 30 min, or as soon as the gate changes"
    );
    assert!(w.gates.is_empty(), "the gate was asked");
}

#[test]
fn a_commit_to_ship_first_is_said_and_the_first_item_builds_on_it() {
    let mut w = kit("", &["A.", ""], vec![ready("a", "x")]);
    assert_eq!(run_first(&mut w, "first00aaa"), LoopEnd::Stopped);
    assert_eq!(
        w.steps[..4],
        ["dev tree", "ship first00aaa", "groom", "base first00aaa"]
    );
    assert_eq!(
        w.said[..2],
        [
            "shipping first00 first (the next item builds on it meanwhile)",
            "start: A. (while the item before is tested)"
        ]
    );
}

#[test]
fn cut_off_by_the_usage_limit_the_next_try_builds_on_the_same_base() {
    let mut limited = ended("", "opus");
    limited.limited = true;
    let mut w = kit(
        "",
        &napping(&["A.", "A.", ""]),
        vec![limited, ready("a", "x")],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    let nap = ["base a"; NAP_READS];
    assert_eq!(
        w.starting("base"),
        [
            &["base main0", "base main0", "base a"][..],
            &nap,
            &["base main0"]
        ]
        .concat()
    );
    assert!(w.tasks[1].contains("build on commit main0, not origin/main"));
}

#[test]
fn what_the_build_folder_has_uncommitted_is_kept_before_each_build() {
    let mut w = kit(
        "",
        &["First.", "Second.", ""],
        vec![ready("sha1", "x"), ready("sha2", "x")],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.starting("keep").len(), 2);
    assert_eq!(
        w.steps[3..7],
        ["keep", "sweep stamp", "session build", "sweep used"]
    );

    let mut replan = kit(
        "",
        &[],
        vec![
            plan_ready(),
            ended("FAILED First. · plan wrong: no file", "opus"),
            plan_ready(),
            ready("sha1", "First."),
            reviewed(),
        ],
    );
    replan.raw_work = Some(vec![Pick {
        size: "L".into(),
        ..pick("First.", "Do it.")
    }]);
    replan.plan = "Do it.".into();
    replan.stop_after = 5;
    replan.on_shipped = Some(|k| k.raw_work = Some(vec![]));
    assert_eq!(run(&mut replan), LoopEnd::Stopped);
    assert_eq!(replan.starting("keep").len(), 2);
}

#[test]
fn a_base_already_on_main_gives_way_to_mains_head_and_one_still_shipping_stays() {
    let world = || {
        kit(
            "",
            &["First.", "Second.", ""],
            vec![ready("sha1", "x"), ready("sha2", "x")],
        )
    };
    let mut landed = world();
    (landed.on_main, landed.head) = (vec!["sha1".into()], "main3".into());
    assert_eq!(run(&mut landed), LoopEnd::Stopped);
    assert!(
        landed.tasks[1].contains("build on commit main3, not origin/main")
            && landed.has("base main3")
    );
    let mut shipping = world();
    shipping.head = "main3".into();
    assert_eq!(run(&mut shipping), LoopEnd::Stopped);
    assert!(shipping.tasks[1].contains("build on commit sha1, not origin/main"));
}

#[test]
fn a_build_that_cannot_check_here_parks_and_one_already_in_the_base_goes_on() {
    let mut w = kit(
        "",
        &["First.", "Second.", ""],
        vec![
            ended("FAILED First. · cannot check here: needs WebKit", "sonnet"),
            ready("sha2", "Second."),
        ],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.asks.len(), 2);
    assert!(w.has("park -: needs WebKit") && w.has("ship sha2"));
    assert_eq!(w.titles[0], "First.");
    let built = || {
        ended(
            "FAILED First. · already fixed at base abc1234, nothing left",
            "sonnet",
        )
    };
    let mut there = kit("", &["First.", ""], vec![built()]);
    assert_eq!(run_first(&mut there, "first0"), LoopEnd::Stopped);
    assert!(
        there.says("  \"First.\" is already in the base: not a failure")
            && there.count("park") == 0
    );
    let mut alone = kit(
        "",
        &["First.", "Second.", ""],
        vec![built(), ready("sha2", "Second.")],
    );
    alone.still_queued = vec!["First.".into()];
    assert_eq!(run(&mut alone), LoopEnd::Stopped);
    assert!(
        alone.has("park -: FAILED First. · already fixed at base abc1234, nothing left")
            && alone.has("ship sha2")
    );
    assert_eq!(alone.titles[0], "First.");
    assert_eq!(
        alone
            .titles
            .iter()
            .filter(|title| *title == "First.")
            .count(),
        1
    );
}

#[test]
fn an_already_built_item_that_left_the_queue_ends_its_round_only() {
    let mut w = kit(
        "",
        &["A.", "B.", ""],
        vec![
            ended("FAILED A. · already built at base abc1234", "sonnet"),
            ready("sha2", "B."),
        ],
    );
    w.no_park = true;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.says("  \"A.\" is already done and left the queue: not a failure"));
    assert!(w.count("park") == 0 && w.has("ship sha2"));
}

#[test]
fn an_already_built_item_is_parked_when_the_queue_cannot_be_read() {
    let end = ended("FAILED A. · already built at base abc1234", "sonnet");
    let mut w = kit("", &["A.", ""], vec![end]);
    w.still_queued = vec!["A.".into()];
    w.on_session = Some(|k| k.queue.unread = true);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("park"), 1, "{:?} {:?}", w.steps, w.said);
    assert!(
        !w.says("  \"A.\" is already done and left the queue: not a failure"),
        "{:?}",
        w.said
    );
    assert!(w.says(UNREAD_A), "{:?}", w.said);
}

#[test]
fn an_already_built_item_still_queued_whose_park_fails_stops_it() {
    let end = ended("FAILED A. · already built at base abc1234", "sonnet");
    let mut w = kit("", &["A.", ""], vec![end]);
    w.still_queued = vec!["A.".into()];
    w.no_park = true;
    assert_eq!(run(&mut w), LoopEnd::Stopping);
    assert_eq!(w.said.last().unwrap(), "stopping: could not park A.");
    assert_eq!(w.stops, [prw_dev::standing::Stop::Error]);
}

#[test]
fn a_cannot_check_item_gone_from_the_queue_goes_on() {
    let mut w = kit(
        "",
        &["A.", "B.", ""],
        vec![
            ended("FAILED A. · cannot check here: needs WebKit", "sonnet"),
            ready("sha2", "B."),
        ],
    );
    w.no_park = true;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.says("  \"A.\" is already done and left the queue: not a failure"));
    assert!(w.has("ship sha2"));
    assert!(!w.stops.contains(&prw_dev::standing::Stop::Error));
}

#[test]
fn a_cannot_check_item_with_unreadable_queue_goes_on() {
    let mut w = kit(
        "",
        &["A.", "B.", ""],
        vec![
            ended("FAILED A. · cannot check here: needs WebKit", "sonnet"),
            ready("sha2", "B."),
        ],
    );
    w.no_park = true;
    w.on_session = Some(|k| k.queue.unread = true);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        w.says("  \"A.\" cannot be found in the queue, a file there cannot be read: not parked")
    );
    assert!(w.has("ship sha2"));
    assert!(!w.stops.contains(&prw_dev::standing::Stop::Error));
}

#[test]
fn a_cannot_check_item_still_queued_whose_park_fails_stops_it() {
    let mut w = kit(
        "",
        &["A.", ""],
        vec![ended(
            "FAILED A. · cannot check here: needs WebKit",
            "sonnet",
        )],
    );
    w.still_queued = vec!["A.".into()];
    w.no_park = true;
    assert_eq!(run(&mut w), LoopEnd::Stopping);
    assert_eq!(w.said.last().unwrap(), "stopping: could not park A.");
    assert_eq!(w.stops, [prw_dev::standing::Stop::Error]);
}

#[test]
fn waiting_with_a_park_that_fails_goes_on_when_item_left_the_queue() {
    let mut w = kit(
        "",
        &["A.", "B.", ""],
        vec![ended("WAITING A.", "opus"), ready("sha2", "B.")],
    );
    w.no_park = true;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.says("  \"A.\" is already done and left the queue: not a failure"));
    assert!(w.has("ship sha2"));
    assert!(!w.stops.contains(&prw_dev::standing::Stop::Error));
}

#[test]
fn an_already_built_item_with_unreadable_queue_and_no_park_goes_on() {
    let mut w = kit(
        "",
        &["A.", "B.", ""],
        vec![
            ended("FAILED A. · already built at base abc1234", "sonnet"),
            ready("sha2", "B."),
        ],
    );
    w.no_park = true;
    w.on_session = Some(|k| k.queue.unread = true);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        w.says("  \"A.\" cannot be found in the queue, a file there cannot be read: not parked")
    );
    assert!(w.has("ship sha2"));
    assert!(!w.stops.contains(&prw_dev::standing::Stop::Error));
}

#[test]
fn a_refactor_build_that_ends_on_a_crate_cycle_parks_with_no_second_session() {
    let end = "FAILED Move it. · crate cycle prw-pr -> prw · who must answer: the maintainer";
    let mut w = kit("refactor", &["Move it.", ""], vec![ended(end, "sonnet")]);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.asks.len(), 1);
    assert!(w.has("park -: who must answer: the maintainer; crate cycle prw-pr -> prw"));
}

#[test]
fn a_build_that_ends_on_plan_wrong_parks_with_its_reason() {
    let end = "FAILED Draw it. · plan wrong: the moves are not planar";
    let mut w = kit("refactor", &["Draw it.", ""], vec![ended(end, "sonnet")]);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("park -: plan wrong: the moves are not planar"));
}

#[test]
fn a_tests_build_that_finds_no_flake_moves_its_run_to_later_and_is_no_park() {
    let flaky = |title: &str, run: &str| {
        pick(
            title,
            &format!(
                "Flaky: it failed in the run of {run} on 2026-11-14 03:00 and passed in the rerun."
            ),
        )
    };
    let end = || {
        ended(
            "FAILED a. · no flake: the run was killed by a pkill",
            "sonnet",
        )
    };
    let mut w = kit("testfix", &[], vec![end(), end()]);
    w.raw_work = Some(vec![
        flaky("a.", "1310211"),
        flaky("b.", "1310211"),
        flaky("c.", "9999999"),
    ]);
    assert_ne!(run(&mut w), LoopEnd::Stopping);
    assert!(
        w.has("later a.: no flake: the run was killed by a pkill")
            && w.has("later b.: no flake: the run was killed by a pkill")
    );
    assert!(!w.has("later c.") && !w.has("park") && !w.says("stopping: two items parked in a row"));
}

#[test]
fn a_tests_item_that_passes_on_main_is_dropped_with_no_session() {
    let mut w = kit("testfix", &[], vec![]);
    w.items = vec![
        (
            "A test.".into(),
            "Alone: `cargo nextest run -E 'package(=t) & (test(=a::test_b) | test(=test_b))'`."
                .into(),
        ),
        Default::default(),
    ];
    w.rechecks = vec![vec![]];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.tasks, Vec::<String>::new());
    assert!(
        w.has("recheck main0 t::a::test_b")
            && w.has("drop A test.: passes on main main0: done, no session")
    );
    assert!(
        w.says("  passes on main main0: done, no session (A test.)")
            && w.says("no tests queued: waiting for one")
    );
}

#[test]
fn three_small_tests_items_go_to_one_plan_and_one_build() {
    let mut w = kit(
        "testfix",
        &[],
        vec![ended("READY /t/plan.md", "opus"), ready("sha1", "x")],
    );
    w.raw_work = Some(vec![tested(1, ""), tested(2, ""), tested(3, "")]);
    w.commit_subjects = vec![
        "WORK.md: queued x".into(),
        "Item 1.".into(),
        "Item 3.".into(),
    ];
    w.stop_after = 2;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.tasks[0].contains("Plan these 3 items as one; name each item's cause with file:line"));
    assert!(w.tasks[1].contains("Your items, in this order: 1. Item 1. (still failing on main main0: t::a::test_1) 2. Item 2."), "{}", w.tasks[1]);
    assert_eq!(w.asks[0].0, "M");
    let moves: Vec<&String> = w
        .steps
        .iter()
        .filter(|s| {
            ["park", "retry", "ship"]
                .iter()
                .any(|start| s.starts_with(start))
        })
        .collect();
    assert_eq!(
        moves,
        [
            "retry Item 2.: its batch build made no commit for it",
            "ship sha1"
        ]
    );
    assert_eq!(w.titles, ["Item 2.", "Item 1."]);
}

#[test]
fn a_retry_alone_item_and_a_refactor_item_park_when_the_build_does_not_finish() {
    let left: fn(&mut Kit) = |w| (w.raw_work, w.stopping) = (Some(vec![]), true);
    let mut alone = kit("testfix", &[], vec![ended("FAILED x", "opus")]);
    alone.raw_work = Some(vec![tested(1, "Retry alone: no commit. ")]);
    alone.on_park = Some(left);
    assert_ne!(run(&mut alone), LoopEnd::Stopping);
    assert!(
        alone.has(
            "park -: built alone too, its build did not finish: FAILED x; log /t/sessions/a.txt"
        ),
        "{:?}",
        alone.steps
    );
    let mut refactor = kit("refactor", &["Item."], vec![ended("FAILED x", "opus")]);
    refactor.on_park = Some(left);
    assert_ne!(run(&mut refactor), LoopEnd::Stopping);
    assert!(
        refactor.has("park -: the build did not finish: FAILED x"),
        "{:?}",
        refactor.steps
    );
    assert!(
        !alone.says("stopping: the build session did not finish")
            && !refactor.says("stopping: the build session did not finish")
    );
}

#[test]
fn a_refactor_l_item_gets_a_plan_session_and_s_and_single_commit_m_do_not() {
    for (size, plans) in [("M", 0), ("L", 1), ("S", 0)] {
        let mut w = kit(
            "refactor",
            &[],
            vec![ended("READY /t/plan.md", "opus"), ended("FAILED x", "opus")],
        );
        w.raw_work = Some(vec![Pick {
            size: size.into(),
            ..pick("Item.", "x")
        }]);
        w.on_park = Some(|w| (w.raw_work, w.stopping) = (Some(vec![]), true));
        run(&mut w);
        assert_eq!(w.count("session plan"), plans, "{size}: {:?}", w.steps);
    }
}

#[test]
fn passes_that_drop_tests_items_are_no_build_tries() {
    let mut w = kit("testfix", &[], vec![ready("t1", "x")]);
    w.items = vec![
        (
            "A.".to_string(),
            "Alone: `cargo nextest run -E 'package(=t) & (test(=a::test_b) | test(=test_b))'`."
                .to_string()
        );
        4
    ];
    (w.rechecks, w.stop_after) = (vec![vec![]; 3], 1);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("drop "), 3);
    assert!(w.has("session build") && w.said_like(&["no progress"]).is_empty());
}

#[test]
fn the_feature_runner_starts_nothing_while_bugs_are_queued() {
    let mut w = kit("", &napping(&["First.", ""]), vec![ready("sha1", "x")]);
    w.bug_counts = vec![Some(3), Some(3), Some(0)];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.said_like(&["waits: ", "goes on: ", "start"]),
        [
            "waits: 3 bugs queued",
            "goes on: no bugs queued",
            "start: First."
        ]
    );
    assert_eq!(w.marks, [3, 3, 0, 0, 0]);
    assert!(w.slept >= 2 * IDLE_WAIT);
    let mut fewer = kit("", &["First.", ""], vec![ready("sha1", "x")]);
    fewer.bug_counts = vec![Some(2), Some(1), Some(0)];
    run(&mut fewer);
    assert_eq!(
        fewer.said_like(&["waits: ", "goes on: "]),
        ["waits: 2 bugs queued", "goes on: no bugs queued"]
    );
}

#[test]
fn the_feature_runner_starts_nothing_while_the_bugs_lane_cannot_be_read() {
    let mut w = kit("", &napping(&["First.", ""]), vec![ready("sha1", "x")]);
    w.bug_counts = vec![None, None, Some(2), Some(0)];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.said_like(&["waits: ", "goes on: ", "start"]),
        [
            "waits: a good read of the bugs lane",
            "waits: 2 bugs queued",
            "goes on: no bugs queued",
            "start: First."
        ]
    );
    assert_eq!(w.marks[..2], [2, 0], "an unread lane writes no count");
}

#[test]
fn the_bug_runner_does_not_look_at_the_bugs_queue() {
    let mut w = kit("bugs", &["Bug.", ""], vec![ready("b1", "x")]);
    w.bug_counts = vec![Some(5)];
    run(&mut w);
    assert!(w.has("session build") && w.marks.is_empty());
    assert!(
        w.said_like(&["waits: ", "goes on: "]).is_empty()
            && w.says("no bugs queued: waiting for one")
    );
    assert!(
        w.tasks[0].contains(" You are the BUG runner: your build folder is ../pr-watch-work/bugs ")
    );
}

#[test]
fn a_ship_held_for_bugs_is_shipped_again_not_built_again() {
    for (items, bugs) in [
        (vec!["First.", ""], vec![Some(0), Some(2), Some(0)]),
        (vec!["First.", "", ""], vec![]),
    ] {
        let mut w = kit("", &napping(&items), vec![ready("sha1", "x")]);
        (w.ships, w.bug_counts) = (vec!["held".into(), "shipped".into()], bugs);
        assert_eq!(run(&mut w), LoopEnd::Stopped);
        assert_eq!(w.starting("ship"), ["ship sha1", "ship sha1"]);
        assert_eq!(w.count("session build"), 1, "{:?}", w.steps);
        assert!(
            !w.said.iter().any(|line| line.contains("stopping")),
            "{:?}",
            w.said
        );
    }
}

#[test]
fn a_restart_with_a_checked_unpushed_commit_ships_it_and_starts_no_session() {
    let mut w = kit("", &[""], vec![]);
    (w.record, w.bug_counts) = (
        Some(("sha9".into(), "First.".into())),
        vec![Some(1), Some(0)],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.starting("ship"), ["ship sha9"]);
    assert_eq!(w.titles[0], "First.");
    assert_eq!(w.count("session"), 0, "{:?}", w.steps);
    assert_eq!(w.drops, 0);
    assert_eq!(
        w.said_like(&["waits: ", "goes on: ", "shipping "]),
        [
            "waits: 1 bugs queued",
            "goes on: no bugs queued",
            "shipping sha9 again, checked and waiting for its push"
        ]
    );
}

#[test]
fn an_item_built_on_a_held_one_is_kept_too() {
    let mut w = kit(
        "",
        &["First.", "Second.", ""],
        vec![ready("sha1", "x"), ready("sha2", "x")],
    );
    w.ships = vec!["held".into()];
    run(&mut w);
    assert_eq!(w.starting("ship"), ["ship sha1", "ship sha2"]);
    assert!(w.says("  sha2 kept, not shipped: the item before it waits for the App bugs queue"));
    assert!(w.has("follow sha2 Second."), "{:?}", w.steps);
}

#[test]
fn an_item_that_does_not_replay_onto_a_held_one_is_said_and_built_again() {
    let mut w = kit(
        "",
        &["First.", "Second.", "Second.", ""],
        vec![ready("sha1", "x"), ready("sha2", "x"), ready("sha3", "x")],
    );
    (w.ships, w.worktree.no_follow) = (vec!["held".into()], true);
    run(&mut w);
    assert!(
        w.says("  sha2 dropped: it does not rebase onto the held item, built again"),
        "{:?}",
        w.steps
    );
    assert!(!w.says("  sha2 kept, not shipped: the item before it waits for the App bugs queue"));
}

fn lift(pick: Pick) -> Pick {
    Pick {
        level: Priority::High,
        ..pick
    }
}

fn high(title: &str) -> Pick {
    lift(pick(title, "x"))
}

#[test]
fn high_items_build_in_their_order_past_the_bugs() {
    let mut w = kit(
        "",
        &["First.", "First.", "First.", ""],
        vec![
            ready("sha1", "C."),
            ready("sha2", "A."),
            ready("sha3", "B."),
        ],
    );
    w.lifted = vec![high("C."), high("A."), high("B.")];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["C.", "A.", "B."]);
    assert_eq!(w.pasts, [true, true, true]);
    assert_eq!(w.count("left the queue"), 3);
    assert_eq!(w.lifted, []);
}

#[test]
fn a_high_pass_clears_the_bugs_count() {
    let mut w = kit("", &["First.", ""], vec![ready("sha1", "C.")]);
    (w.lifted, w.bug_counts, w.stop_after) = (vec![high("C.")], vec![Some(2)], 1);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["C."]);
    assert!(w.marks.contains(&0) && !w.marks.contains(&2));
}

#[test]
fn your_pause_holds_a_high_item() {
    let mut w = kit("", &["First.", "Third."], vec![ready("sha1", "Second.")]);
    w.lifted = vec![high("Second.")];
    w.on_ready = Some(|w| {
        w.stopping = true;
        prw_dev::session::waits::Ready::Ended
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.tasks, Vec::<String>::new());
    assert_eq!(w.lifted, [high("Second.")]);
}

fn lifted_once(w: &mut Kit) {
    if !w.queue.asked {
        (w.queue.asked, w.lifted) = (true, vec![high("Second.")]);
    }
}

#[test]
fn a_high_item_built_on_a_held_item_stays_high_and_builds_again() {
    let mut w = kit(
        "",
        &["First.", "First.", "First.", ""],
        vec![
            ready("sha1", "x"),
            ready("sha2", "Second."),
            ready("sha3", "Second."),
        ],
    );
    w.ships = vec!["held".into()];
    w.on_session = Some(lifted_once);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built()[1..], ["Second.", "Second."]);
    assert_eq!(w.pasts, [false, true]);
    assert_eq!(w.count("left the queue"), 1);
    assert_eq!(w.count("follow"), 0, "{:?}", w.steps);
}

#[test]
fn a_high_build_cut_off_stays_high() {
    let mut limited = ended("", "opus");
    (limited.limited, limited.limit_wait) = (
        true,
        LimitWait {
            seconds: 60,
            again: "at 12:00".into(),
        },
    );
    let mut w = kit(
        "",
        &["First.", "First.", ""],
        vec![limited, ready("sha1", "Second.")],
    );
    w.lifted = vec![high("Second.")];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    let steps: Vec<&String> = w
        .steps
        .iter()
        .filter(|s| *s == "left the queue" || s.starts_with("session"))
        .collect();
    assert_eq!(steps, ["session build", "session build", "left the queue"]);
}

#[test]
fn an_item_made_high_during_the_wait_before_a_session_goes_first() {
    let mut w = kit(
        "",
        &["First.", "First.", ""],
        vec![ready("sha1", "Second."), ready("sha2", "First.")],
    );
    w.on_ready = Some(|w| {
        lifted_once(w);
        prw_dev::session::waits::Ready::Go { waited: false }
    });
    run(&mut w);
    assert_eq!(w.built()[0], "Second.");
}

fn medium() -> Pick {
    Pick {
        size: "M".into(),
        ..pick("Item.", "x")
    }
}

fn large() -> Pick {
    Pick {
        size: "L".into(),
        ..pick("Item.", "x")
    }
}

fn medium_parts() -> Pick {
    Pick {
        text: "**Item.** *(M · bug)* Built in 2 parts: 1 a; 2 b.".into(),
        size: "M".into(),
        ..pick("Item.", "")
    }
}

#[test]
fn an_l_build_is_reviewed_once_and_single_commit_m_and_s_are_not() {
    let mut w = kit(
        "",
        &[],
        vec![
            ended("READY /t/plan.md", "opus"),
            ready("sha1", "Item."),
            ended("READY 0 finds", "opus"),
        ],
    );
    (w.raw_work, w.stop_after) = (Some(vec![large()]), 3);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.starting("session"),
        ["session plan", "session build", "session review"]
    );
    assert!(
        w.says("review: L, fable high, 0 finds, 0 fixed"),
        "{:?}",
        w.said
    );
    assert!(w.tasks[2].contains("RUNNER NOTE: review `git -C ../pr-watch-work/dev log -p --reverse main0..sha1` (one commit, or one per part); edit and commit nothing; write the finds to /t/state/plans/x-item-review.md."), "{}", w.tasks[2]);
    assert!(w.has("ship sha1"), "{:?}", w.steps);
    for skipped in [pick("Item.", "x"), medium()] {
        let mut one = kit("", &[], vec![ready("sha1", "Item.")]);
        (one.raw_work, one.stop_after) = (Some(vec![skipped]), 1);
        run(&mut one);
        assert_eq!(one.count("session"), 1);
        assert_eq!(one.said_like(&["review"]), Vec::<&str>::new());
    }
}

#[test]
fn review_finds_get_a_fix_and_a_second_review_and_no_third() {
    let sessions = vec![
        ended("READY /t/plan.md", "opus"),
        ready("sha1", "Item."),
        ended("READY 2 finds", "opus"),
        ended("READY sha2 Item. · fixed 2 of 2", "opus"),
        ended("READY 1 find", "opus"),
        ended("READY sha3 Item. · fixed 1 of 1", "opus"),
    ];
    let mut w = kit("", &[], sessions);
    (w.raw_work, w.stop_after) = (Some(vec![medium_parts()]), 6);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(
        w.starting("session"),
        [
            "session plan",
            "session build",
            "session review",
            "session build",
            "session review",
            "session build"
        ]
    );
    assert_eq!(
        w.said_like(&["review"]),
        [
            "review: M, opus high, 2 finds, 2 fixed",
            "review: M, opus high, 1 finds, 1 fixed"
        ]
    );
    assert_eq!(w.drops, 1);
    assert!(w.tasks[3].contains("your commit sha1 is built in this folder; check out nothing. A review found these 2 things.") && w.tasks[3].ends_with("THE PLAN"), "{}", w.tasks[3]);
    assert!(
        w.tasks[5].contains("your commit sha2 is built in this folder"),
        "{}",
        w.tasks[5]
    );
    assert!(w.has("ship sha3") && w.count("ship") == 1, "{:?}", w.steps);
}

#[test]
fn a_review_with_no_answer_lets_the_build_go_on() {
    let mut w = kit(
        "",
        &[],
        vec![
            ended("READY /t/plan.md", "opus"),
            ready("sha1", "Item."),
            ended("", "opus"),
        ],
    );
    (w.raw_work, w.stop_after) = (Some(vec![medium_parts()]), 3);
    run(&mut w);
    assert!(
        w.says("review: M, opus high, no answer (cut off)") && w.has("ship sha1"),
        "{:?} {:?}",
        w.said,
        w.steps
    );
}

#[test]
fn a_fix_that_does_not_finish_goes_to_the_lane_as_it_is_and_a_big_review_says_its_model() {
    let mut w = kit(
        "",
        &[],
        vec![
            ended("READY /t/plan.md", "opus"),
            ready("sha1", "Item."),
            ended("READY 1 find", "opus"),
            ended("FAILED Item. · no way", "opus"),
        ],
    );
    (w.raw_work, w.stop_after) = (Some(vec![medium_parts()]), 4);
    run(&mut w);
    assert_eq!(w.count("session"), 4);
    assert!(
        w.says("review: M, opus high, 1 finds, fixed not said") && !w.has("ship sha1"),
        "{:?}",
        w.steps
    );
    let mut l = kit(
        "",
        &[],
        vec![
            ended("READY /t/plan.md", "opus"),
            ready("sha1", "Item."),
            ended("READY 0 finds", "opus"),
        ],
    );
    (l.raw_work, l.stop_after) = (
        Some(vec![Pick {
            size: "L".into(),
            ..pick("Item.", "x")
        }]),
        3,
    );
    run(&mut l);
    assert!(
        l.says("review: L, fable high, 0 finds, 0 fixed"),
        "{:?}",
        l.said
    );
}

#[test]
fn a_high_item_waits_at_a_shut_gate_and_starts_when_it_opens() {
    let mut w = kit("", &["First.", ""], vec![ready("sha1", "C.")]);
    (w.lifted, w.gates) = (vec![high("C.")], vec![false]);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    let at = |line: &str| {
        w.said
            .iter()
            .position(|said| said.starts_with(line))
            .unwrap_or_else(|| panic!("not said: {line}: {:?}", w.said))
    };
    assert!(
        at("paused by the usage gate") < at("start: C.")
            && !w.said.iter().any(|s| s.contains("gate open")),
        "{:?}",
        w.said
    );
    assert_eq!(w.built(), ["C."]);
    assert!(w.slept >= GATE_WAIT);
    assert!(!w
        .said
        .iter()
        .any(|l| l.contains("past the shut usage gate")));
}

fn urgent(title: &str) -> Pick {
    Pick {
        level: Priority::Urgent,
        ..pick(title, "x")
    }
}

#[test]
fn an_urgent_item_builds_next_without_stopping_the_build_in_flight() {
    let mut w = kit(
        "",
        &["First.", "First.", ""],
        vec![ready("sha1", "First."), ready("sha2", "Second.")],
    );
    w.on_session = Some(|w| {
        if !w.queue.asked {
            (w.queue.asked, w.lifted) = (true, vec![urgent("Second.")]);
        }
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["First.", "Second."]);
    assert!(w.has("ship sha1"), "{:?}", w.steps);
}

#[test]
fn an_urgent_item_starts_past_a_shut_gate() {
    let mut w = kit("", &["First.", ""], vec![ready("sha1", "C.")]);
    (w.lifted, w.gates) = (vec![urgent("C.")], vec![false; 4]);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["C."]);
    let at = |line: &str| w.said.iter().position(|said| said.starts_with(line));
    assert!(
        at("paused by the usage gate").is_none_or(|paused| Some(paused) > at("start: C.")),
        "{:?}",
        w.said
    );
}

#[test]
fn an_urgent_item_waits_when_the_week_is_full() {
    let mut w = kit("", &["First.", ""], vec![ready("sha1", "C.")]);
    (w.lifted, w.weeks) = (vec![urgent("C.")], vec![true]);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    let at = |line: &str| w.said.iter().position(|said| said.starts_with(line));
    assert!(
        at("paused by the usage gate") < at("start: C.")
            && at("paused by the usage gate").is_some(),
        "{:?}",
        w.said
    );
    assert_eq!(w.built(), ["C."]);
}

#[test]
fn a_high_part_starts_after_the_last_one_is_pushed_when_the_gate_opens() {
    let mut w = kit(
        "",
        &["First.", "First.", ""],
        vec![ready("sha1", "C."), ready("sha2", "C.")],
    );
    (w.lifted, w.gates, w.hide_shipping) = (vec![high("C.")], vec![true, false], true);
    w.ships = vec!["shipped".into(); 2];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("session build"), 2, "{:?}", w.steps);
    let at = |line: &str| {
        w.said
            .iter()
            .rposition(|said| said.starts_with(line))
            .unwrap_or_else(|| panic!("not said: {line}: {:?}", w.said))
    };
    assert!(
        at("paused by the usage gate") < at("start: "),
        "the second part waits for the gate: {:?}",
        w.said
    );
}

#[test]
fn a_held_commit_ships_with_the_gate_shut_once_bugs_are_empty() {
    let mut w = kit("", &[""], vec![]);
    (w.record, w.gates, w.bug_counts) = (
        Some(("sha9".into(), "First.".into())),
        vec![false; 4],
        vec![Some(0)],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.starting("ship"), ["ship sha9"]);
    assert_eq!(w.count("session"), 0);
}

#[test]
fn a_lane_with_nothing_high_and_nothing_held_starts_nothing_at_a_shut_gate() {
    let mut w = kit("", &[""], vec![]);
    w.gates = vec![false];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("session"), 0, "{:?}", w.steps);
    assert!(w.said[0].starts_with("paused by the usage gate"));
}

#[test]
fn an_item_whose_picture_is_missing_is_not_built_and_the_next_one_is() {
    let mut w = kit("", &["A.", "B.", ""], vec![ready("b", "x")]);
    w.pictures = vec![false, true];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.pictured, ["A.", "B."]);
    assert_eq!(w.built(), ["B."]);
}

#[test]
fn a_tests_build_already_green_at_base_drops_the_item_and_parks_nothing() {
    let end = "FAILED First. · already fixed at base abc1234: the test passes";
    let mut w = kit(
        "tests",
        &["First.", "Second.", ""],
        vec![ended(end, "sonnet"), ready("sha2", "Second.")],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        w.has(&format!("drop First.: already green at base: {end}"))
            && w.count("park") == 0
            && w.has("ship sha2")
    );
}

#[test]
fn a_part_whose_build_wrote_no_text_waits_for_its_push() {
    let mut w = kit(
        "",
        &[],
        vec![
            ready("p1", "Parts."),
            ready("p2", "Parts."),
            ready("p3", "Parts."),
            ready("n1", "Next."),
        ],
    );
    w.raw_work = Some(vec![
        pick("Parts.", "Built in 3 parts: (1) one; (2) two; (3) three."),
        pick("Next.", "plain"),
    ]);
    w.hide_shipping = true;
    w.stop_after = 4;
    w.on_shipped = Some(|k| {
        k.raw_work = Some(match k.shipped_count {
            1 => vec![
                pick("Next.", "plain"),
                pick(
                    "Parts.",
                    "Built in 3 parts: (1) one; (2) two; (3) three.\nPart 1 built 2026-11-24: one.",
                ),
            ],
            2 => vec![
                pick("Next.", "plain"),
                pick(
                    "Parts.",
                    "Built in 3 parts: (1) one; (2) two; (3) three.\nPart 2 built 2026-11-24: two.",
                ),
            ],
            _ => vec![pick("Next.", "plain")],
        });
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["Parts.", "Parts.", "Parts.", "Next."]);
    assert_eq!(
        w.said_like(&["start: "]),
        [
            "start: Parts.",
            "start: Parts.",
            "start: Parts.",
            "start: Next. (while the item before is tested)"
        ]
    );
}

#[test]
fn an_item_with_no_parts_left_lets_the_next_item_start_during_its_check() {
    let mut w = kit("", &[], vec![ready("p2", "Last."), ready("n1", "Next.")]);
    w.raw_work = Some(vec![
        pick(
            "Last.",
            "Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.",
        ),
        pick("Next.", "plain"),
    ]);
    w.hide_shipping = true;
    w.stop_after = 2;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["Last.", "Next."]);
    assert!(
        w.says("start: Next. (while the item before is tested)"),
        "{:?}",
        w.said
    );
    assert!(w.tasks[1].contains("build on commit p2"), "{}", w.tasks[1]);

    let mut plain = kit("", &[], vec![ready("s1", "Plain."), ready("n1", "Next.")]);
    plain.raw_work = Some(vec![pick("Plain.", "plain"), pick("Next.", "plain")]);
    plain.hide_shipping = true;
    plain.stop_after = 2;
    assert_eq!(run(&mut plain), LoopEnd::Stopped);
    assert_eq!(plain.built(), ["Plain.", "Next."]);
    assert!(
        plain.says("start: Next. (while the item before is tested)"),
        "{:?}",
        plain.said
    );
    assert!(
        plain.tasks[1].contains("build on commit s1"),
        "{}",
        plain.tasks[1]
    );
}

#[test]
fn a_high_item_with_parts_left_keeps_its_worker() {
    let mut w = kit(
        "",
        &[],
        vec![
            ready("v1", "High."),
            ready("v2", "High."),
            ready("f1", "Fresh."),
            ready("p1", "Plain."),
        ],
    );
    w.lifted = vec![lift(pick("High.", "Built in 2 parts: (1) one; (2) two."))];
    w.raw_work = Some(vec![
        lift(pick("High.", "Built in 2 parts: (1) one; (2) two.")),
        pick("Plain.", "plain"),
    ]);
    w.hide_shipping = true;
    w.stop_after = 4;
    w.on_session = Some(|k| {
        if k.tasks.len() == 1 {
            k.part_files
                .push(("High.".into(), 1, pick("High.", &two_parts(1)).text));
            let parts = lift(pick("High.", "Built in 2 parts: (1) one; (2) two."));
            k.lifted = vec![high("Fresh."), parts.clone()];
            k.raw_work = Some(vec![high("Fresh."), parts, pick("Plain.", "plain")]);
        }
    });
    w.on_shipped = Some(|k| {
        k.part_files.clear();
        if k.shipped_count == 1 {
            let next = lift(pick(
                "High.",
                "Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.",
            ));
            k.lifted = vec![high("Fresh."), next.clone()];
            k.raw_work = Some(vec![high("Fresh."), next, pick("Plain.", "plain")]);
        } else if k.shipped_count == 2 {
            k.lifted = vec![high("Fresh.")];
            k.raw_work = Some(vec![high("Fresh."), pick("Plain.", "plain")]);
        } else {
            k.lifted.clear();
            k.raw_work = Some(vec![pick("Plain.", "plain")]);
        }
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["High.", "High.", "Fresh.", "Plain."]);
    assert_eq!(
        w.said_like(&["start: "]),
        [
            "start: High.",
            "start: High. (while the item before is tested)",
            "start: Fresh. (while the item before is tested)",
            "start: Plain. (while the item before is tested)"
        ]
    );

    let mut last = kit(
        "",
        &[],
        vec![ready("v2", "High last."), ready("p1", "Plain.")],
    );
    last.lifted = vec![lift(pick(
        "High last.",
        "Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.",
    ))];
    last.raw_work = Some(vec![
        pick(
            "High last.",
            "Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.",
        ),
        pick("Plain.", "plain"),
    ]);
    last.hide_shipping = true;
    last.stop_after = 2;
    assert_eq!(run(&mut last), LoopEnd::Stopped);
    assert_eq!(last.built(), ["High last.", "Plain."]);
    assert!(
        last.says("start: Plain. (while the item before is tested)"),
        "{:?}",
        last.said
    );
}

#[test]
fn a_tests_batch_with_an_unbuilt_item_still_replays_onto_a_fixed_prior_ship() {
    let mut w = kit(
        "testfix",
        &[],
        vec![ended("READY /t/plan.md", "opus"), ready("b1", "Item 1.")],
    );
    w.raw_work = Some(vec![tested(1, ""), tested(2, "")]);
    w.commit_subjects = vec!["Item 1.".into()];
    w.mark_after = Some(|sha| {
        if sha == "first0" {
            "first0-fixed".into()
        } else {
            sha.into()
        }
    });
    w.stop_after = 2;
    assert_eq!(run_first(&mut w, "first0"), LoopEnd::Stopped);
    assert!(
        w.has("retry Item 2.: its batch build made no commit for it"),
        "{:?}",
        w.steps
    );
    assert!(
        w.has("replay b1 onto first0-fixed from first0"),
        "{:?}",
        w.steps
    );
    assert!(w.has("ship b1'"), "{:?}", w.steps);
}

#[test]
fn a_first_commit_for_a_high_item_with_parts_left_waits_for_its_ship() {
    let mut w = kit("", &[], vec![ready("v2", "High.")]);
    w.lifted = vec![lift(pick("High.", "Built in 2 parts: (1) one; (2) two."))];
    w.raw_work = Some(vec![
        pick("High.", "Built in 2 parts: (1) one; (2) two."),
        pick("Plain.", "plain"),
    ]);
    w.hide_shipping = true;
    w.stop_after = 1;
    w.on_shipped = Some(|k| {
        if k.shipped_count == 1 {
            let next = pick(
                "High.",
                "Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.",
            );
            k.lifted = vec![lift(next.clone())];
            k.raw_work = Some(vec![pick("Plain.", "plain"), next]);
        }
    });
    assert_eq!(run_first(&mut w, "v1"), LoopEnd::Stopped);
    assert_eq!(w.built(), ["High."]);
    assert_eq!(w.said_like(&["start: "]), ["start: High."]);
    assert!(
        w.tasks[0].contains("Part 1 built 2026-11-24")
            && w.tasks[0].contains("build on commit main0"),
        "{}",
        w.tasks[0]
    );
}

#[test]
fn a_resumed_held_item_with_parts_left_waits_for_its_ship_and_keeps_its_lane() {
    let mut w = kit("", &[], vec![ready("p2", "Parts."), ready("n1", "Next.")]);
    w.record = Some(("p1".into(), "Parts.".into()));
    w.raw_work = Some(vec![
        pick("Parts.", "Built in 2 parts: (1) one; (2) two."),
        pick("Next.", "plain"),
    ]);
    w.hide_shipping = true;
    w.stop_after = 2;
    w.on_shipped = Some(|k| {
        k.raw_work = Some(if k.shipped_count == 1 {
            vec![
                pick("Next.", "plain"),
                pick(
                    "Parts.",
                    "Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.",
                ),
            ]
        } else {
            vec![pick("Next.", "plain")]
        });
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["Parts.", "Next."]);
    assert_eq!(
        w.said_like(&["start: "]),
        [
            "start: Parts.",
            "start: Next. (while the item before is tested)"
        ]
    );
    assert_eq!(w.starting("ship"), ["ship p1", "ship p2", "ship n1"]);
}

#[test]
fn has_parts_left_reads_the_part_file_before_the_queue_text() {
    let mut done = kit("", &[], vec![ready("p1", "Done."), ready("n1", "Next.")]);
    done.raw_work = Some(vec![
        pick("Done.", "Built in 2 parts: (1) one; (2) two."),
        pick("Next.", "plain"),
    ]);
    done.on_session = Some(|k| {
        k.part_files.push(("Done.".into(), 1, "**Done.** *(S · bug)* Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.\nPart 2 built 2026-11-24: two.".into()));
    });
    done.hide_shipping = true;
    done.stop_after = 2;
    assert_eq!(run(&mut done), LoopEnd::Stopped);
    assert_eq!(done.built(), ["Done.", "Next."]);
    assert!(
        done.says("start: Next. (while the item before is tested)"),
        "{:?}",
        done.said
    );
}

#[test]
fn a_held_part_in_the_bugs_lane_does_not_hold_the_next_build() {
    let mut w = kit(
        "bugs",
        &[],
        vec![ready("p1", "Parts."), ready("p2", "Parts.")],
    );
    w.raw_work = Some(vec![pick(
        "Parts.",
        "Built in 3 parts: (1) one; (2) two; (3) three.",
    )]);
    w.hide_shipping = true;
    w.ships = vec!["held".into()];
    w.worktree.no_follow = true;
    w.stop_after = 2;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        !w.said
            .iter()
            .any(|s| s.contains("kept, not shipped") || s.contains("dropped")),
        "{:?}",
        w.said
    );
    assert!(w.has("ship p2"), "{:?}", w.steps);
}

#[test]
fn a_restart_keeps_the_half_built_item_before_the_turn() {
    let mut w = kit("", &[], vec![ready("p2", "Parts.")]);
    w.raw_work = Some(vec![
        pick("Other.", "plain"),
        pick(
            "Parts.",
            "Built in 3 parts: (1) one; (2) two; (3) three.\nPart 1 built 2026-11-24: one.",
        ),
    ]);
    w.stop_after = 1;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["Parts."]);
}

#[test]
fn a_first_commit_of_a_plain_item_with_parts_left_waits_for_its_ship() {
    let mut w = kit("", &[], vec![ready("n1", "Next.")]);
    w.first_title = "Parts.".into();
    w.raw_work = Some(vec![
        pick("Parts.", "Built in 2 parts: (1) one; (2) two."),
        pick("Next.", "plain"),
    ]);
    w.hide_shipping = true;
    w.stop_after = 1;
    assert_eq!(run_first(&mut w, "f1"), LoopEnd::Stopped);
    assert!(
        !w.says("start: Next. (while the item before is tested)"),
        "{:?}",
        w.said
    );
}

#[test]
fn a_high_item_with_no_parts_built_between_keeps_the_half_built_item() {
    let mut w = kit(
        "",
        &[],
        vec![
            ready("p1", "Parts."),
            ready("v1", "High."),
            ready("p2", "Parts."),
        ],
    );
    w.raw_work = Some(vec![
        pick("Parts.", "Built in 3 parts: (1) one; (2) two; (3) three."),
        pick("Other.", "plain"),
    ]);
    w.hide_shipping = true;
    w.stop_after = 3;
    w.on_shipped = Some(|k| {
        if k.shipped_count == 1 {
            k.lifted = vec![high("High.")];
            k.raw_work = Some(vec![
                pick("Other.", "plain"),
                pick(
                    "Parts.",
                    "Built in 3 parts: (1) one; (2) two; (3) three.\nPart 1 built 2026-11-24: one.",
                ),
                pick("High.", "plain"),
            ]);
        } else {
            k.lifted.clear();
        }
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["Parts.", "High.", "Parts."]);
}

fn two_parts(built: u32) -> String {
    let mut body = "Built in 2 parts: (1) one; (2) two.".to_string();
    (1..=built).for_each(|n| {
        let _ = write!(body, "\nPart {n} built 2026-11-24: x.");
    });
    body
}

fn three_parts(built: u32) -> String {
    let mut body = "Built in 3 parts: (1) one; (2) two; (3) three.".to_string();
    (1..=built).for_each(|n| {
        let _ = write!(body, "\nPart {n} built 2026-11-24: x.");
    });
    body
}

fn two_part_kit(sessions: Vec<End>, ships: &[&str]) -> Kit {
    let mut w = kit("", &[], sessions);
    w.raw_work = Some(vec![pick("Parts.", &two_parts(0)), pick("Next.", "plain")]);
    w.hide_shipping = true;
    w.ships = ships.iter().map(std::string::ToString::to_string).collect();
    w.on_session = Some(|k| {
        if k.tasks.len() == 1 {
            k.part_files
                .push(("Parts.".into(), 1, pick("Parts.", &two_parts(1)).text));
        }
    });
    w.on_shipped = Some(|k| {
        k.part_files
            .retain(|(_, n, _)| *n > part_number(k.shipped_count));
        k.raw_work = Some(vec![
            pick("Next.", "plain"),
            pick("Parts.", &two_parts(part_number(k.shipped_count.min(1)))),
        ]);
    });
    w
}

fn part_number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

#[test]
fn the_next_part_starts_on_the_part_in_its_checks() {
    let mut w = kit(
        "",
        &[],
        vec![
            ready("p1", "Parts."),
            ready("p2", "Parts."),
            ready("p3", "Parts."),
            ready("n1", "Next."),
        ],
    );
    w.raw_work = Some(vec![
        pick("Parts.", &three_parts(0)),
        pick("Next.", "plain"),
    ]);
    w.hide_shipping = true;
    w.stop_after = 4;
    w.on_session = Some(|k| {
        if k.tasks.len() < 3 {
            let n = part_number(k.tasks.len());
            k.part_files
                .push(("Parts.".into(), n, pick("Parts.", &three_parts(n)).text));
        }
    });
    w.on_shipped = Some(|k| {
        let built = part_number(k.shipped_count);
        k.part_files.retain(|(_, n, _)| *n > built);
        k.raw_work = Some(if built < 3 {
            vec![pick("Next.", "plain"), pick("Parts.", &three_parts(built))]
        } else {
            vec![pick("Next.", "plain")]
        });
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["Parts.", "Parts.", "Parts.", "Next."]);
    let during = " (while the item before is tested)";
    assert_eq!(
        w.said_like(&["start: "]),
        [
            "start: Parts.".to_string(),
            format!("start: Parts.{during}"),
            format!("start: Parts.{during}"),
            format!("start: Next.{during}")
        ]
    );
    assert!(
        w.tasks[1].contains("build on commit p1") && w.tasks[1].contains("Part 1 built"),
        "{}",
        w.tasks[1]
    );
    assert_eq!(
        w.starting("ship"),
        ["ship p1", "ship p2", "ship p3", "ship n1"]
    );
}

fn fixed_first(sha: &str) -> String {
    if sha == "p1" {
        "p1-fixed".into()
    } else {
        sha.into()
    }
}

#[test]
fn a_fixed_parts_next_part_is_replayed_and_ships_after_it() {
    let mut w = two_part_kit(vec![ready("p1", "Parts."), ready("p2", "Parts.")], &[]);
    w.mark_after = Some(fixed_first);
    w.stop_after = 2;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("replay p2 onto p1-fixed from p1"), "{:?}", w.steps);
    assert!(w.has("ship p2'"), "{:?}", w.steps);
}

#[test]
fn a_next_part_that_does_not_replay_is_built_again_with_no_park() {
    let mut w = two_part_kit(
        vec![
            ready("p1", "Parts."),
            ready("p2", "Parts."),
            ready("p2b", "Parts."),
        ],
        &[],
    );
    w.mark_after = Some(fixed_first);
    w.replays = vec![Replayed::Failed];
    w.stop_after = 3;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("park"), 0, "{:?}", w.steps);
    assert_eq!(
        w.dropped
            .iter()
            .filter(|d| **d == ("Parts.".to_string(), 2))
            .count(),
        3,
        "{:?}",
        w.dropped
    );
    assert!(
        w.tasks[2].contains("build on commit p1-fixed"),
        "{}",
        w.tasks[2]
    );
    assert!(w.has("ship p2b"), "{:?}", w.steps);
}

#[test]
fn a_next_part_whose_rebase_session_cannot_start_says_so() {
    let mut w = two_part_kit(
        vec![
            ready("p1", "Parts."),
            ready("p2", "Parts."),
            ready("p2b", "Parts."),
        ],
        &[],
    );
    w.mark_after = Some(fixed_first);
    w.replays = vec![Replayed::WaitsForSource];
    w.stop_after = 3;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("park"), 0, "{:?}", w.steps);
    assert_eq!(w.count("keep build"), 0, "{:?}", w.steps);
    assert_eq!(
        w.said_like(&["  p2 dropped: "]),
        ["  p2 dropped: its rebase session cannot start now, built again"],
        "{:?}",
        w.said
    );
}

#[test]
fn a_parked_parts_next_part_is_dropped_and_parked_once() {
    let mut w = two_part_kit(
        vec![
            ready("p1", "Parts."),
            ready("p2", "Parts."),
            ready("n1", "Next."),
        ],
        &["parked"],
    );
    w.on_shipped = Some(|k| {
        k.part_files.clear();
        k.raw_work = Some(vec![pick("Next.", "plain")]);
    });
    w.stop_after = 3;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(!w.has("ship p2") && w.count("park") == 0, "{:?}", w.steps);
    assert_eq!(
        w.dropped
            .iter()
            .filter(|d| **d == ("Parts.".to_string(), 2))
            .count(),
        2,
        "{:?}",
        w.dropped
    );
    assert!(
        w.tasks[2].contains("build on commit main0"),
        "{}",
        w.tasks[2]
    );
    assert!(
        !w.says("stopping: two items parked in a row"),
        "{:?}",
        w.said
    );

    let mut stopped = ended("", "opus");
    stopped.stopped = true;
    for end in [stopped, ended("WAITING Parts. · which one?", "opus")] {
        let mut w = two_part_kit(
            vec![ready("p1", "Parts."), end, ready("n1", "Next.")],
            &["parked"],
        );
        w.on_shipped = Some(|k| {
            k.part_files.clear();
            k.raw_work = Some(vec![pick("Next.", "plain")]);
        });
        w.on_session = Some(|k| match k.tasks.len() {
            1 => k
                .part_files
                .push(("Parts.".into(), 1, pick("Parts.", &two_parts(1)).text)),
            2 => k.raw_work = Some(vec![pick("Next.", "plain")]),
            _ => {}
        });
        w.stop_after = 3;
        assert_eq!(run(&mut w), LoopEnd::Stopped);
        assert!(w.count("park") == 0 && w.has("ship n1"), "{:?}", w.steps);
    }
}

#[test]
fn a_next_part_is_dropped_when_the_ship_before_it_takes_its_item_out_of_the_queue() {
    let mut w = two_part_kit(
        vec![
            ready("p1", "Parts."),
            ready("p2", "Parts."),
            ready("n1", "Next."),
        ],
        &[],
    );
    w.on_shipped = Some(|k| {
        k.part_files.clear();
        k.raw_work = Some(vec![pick("Next.", "plain")]);
    });
    w.stop_after = 3;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(!w.has("ship p2"), "{:?}", w.steps);
    assert!(
        w.says("  p2 dropped: its item is no longer queued"),
        "{:?}",
        w.said
    );
    assert!(
        w.dropped.contains(&("Parts.".to_string(), 2)),
        "{:?}",
        w.dropped
    );
    assert!(w.has("ship n1") && w.count("park") == 0, "{:?}", w.steps);
    assert!(
        !w.says("stopping: two items parked in a row"),
        "{:?}",
        w.said
    );
}

#[test]
fn a_next_part_ships_when_the_queue_cannot_be_read_after_the_ship_before_it() {
    let mut w = two_part_kit(vec![ready("p1", "Parts."), ready("p2", "Parts.")], &[]);
    w.on_shipped = Some(|k| k.queue.unread = true);
    w.stop_after = 2;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("ship p2"), "{:?}", w.steps);
    assert!(
        !w.says("  p2 dropped: its item is no longer queued"),
        "{:?}",
        w.said
    );
    assert_eq!(w.part_2_drops(), 1, "{:?}", w.dropped);
    assert!(w.says(UNREAD_PARTS), "{:?}", w.said);
}

#[test]
fn a_cut_off_next_part_is_kept_when_the_queue_cannot_be_read() {
    let mut limited = ended("", "opus");
    limited.limited = true;
    let mut w = two_part_kit(
        vec![ready("p1", "Parts."), limited, ready("p2", "Parts.")],
        &[],
    );
    w.on_session = Some(|k| match k.tasks.len() {
        1 => k
            .part_files
            .push(("Parts.".into(), 1, pick("Parts.", &two_parts(1)).text)),
        2 => k.queue.unread = true,
        _ => k.queue.unread = false,
    });
    w.stop_after = 3;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        !w.says("  \"Parts.\" was parked while its next part built: that part is dropped"),
        "{:?}",
        w.said
    );
    assert!(w.says(UNREAD_PARTS), "{:?}", w.said);
    assert_eq!(w.count("park"), 0, "{:?}", w.steps);
    assert!(w.tasks[2].contains("build on commit p1"), "{}", w.tasks[2]);
    assert_eq!(w.part_2_drops(), 2, "{:?}", w.dropped);
}

#[test]
fn a_held_parts_next_part_is_kept_not_shipped() {
    let mut w = two_part_kit(
        vec![ready("p1", "Parts."), ready("p2", "Parts.")],
        &["held"],
    );
    w.stop_after = 2;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(w.has("follow p2 Parts."), "{:?}", w.steps);
    assert!(!w.has("ship p2"), "{:?}", w.steps);
}

#[test]
fn a_cut_off_next_part_is_built_again_on_the_same_base() {
    let mut limited = ended("", "opus");
    limited.limited = true;
    let mut w = two_part_kit(
        vec![ready("p1", "Parts."), limited, ready("p2", "Parts.")],
        &[],
    );
    w.stop_after = 3;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["Parts.", "Parts.", "Parts."]);
    assert!(
        w.tasks[1].contains("build on commit p1") && w.tasks[2].contains("build on commit p1"),
        "{:?}",
        w.tasks
    );
    assert!(w.has("ship p2"), "{:?}", w.steps);

    let mut w = two_part_kit(
        vec![
            ready("p1", "Parts."),
            ended("FAILED Parts. · cannot check here: needs a window", "opus"),
            ready("n1", "Next."),
        ],
        &[],
    );
    w.stop_after = 3;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("park"), 1, "{:?}", w.steps);
    assert!(w.shipped_count >= 1);
}

#[test]
fn a_held_answer_for_an_item_parked_by_hand_does_not_hold_the_next_item() {
    let mut stopped = ended("", "opus");
    stopped.stopped = true;
    let mut w = two_part_kit(
        vec![ready("p1", "Parts."), stopped, ready("n1", "Next.")],
        &["held"],
    );
    w.lane = "bugs".into();
    w.on_shipped = Some(|k| {
        k.part_files.clear();
        k.raw_work = Some(vec![pick("Next.", "plain")]);
    });
    w.on_session = Some(|k| match k.tasks.len() {
        1 => k
            .part_files
            .push(("Parts.".into(), 1, pick("Parts.", &two_parts(1)).text)),
        2 => k.raw_work = Some(vec![pick("Next.", "plain")]),
        _ => {}
    });
    w.stop_after = 3;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        w.has("ship n1") && !w.says("  n1 kept, not shipped"),
        "{:?} {:?}",
        w.steps,
        w.said
    );
}

#[test]
fn a_held_part_stays_when_its_next_part_cannot_check_here() {
    let mut w = two_part_kit(
        vec![
            ready("p1", "Parts."),
            ended("FAILED Parts. · cannot check here: needs a window", "opus"),
            ready("n1", "Next."),
        ],
        &["held"],
    );
    w.stop_after = 3;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.count("park"), 0, "{:?}", w.steps);
    assert!(
        w.dropped.contains(&("Parts.".to_string(), 2)),
        "{:?}",
        w.dropped
    );
}

#[test]
fn a_plan_that_ends_ready_and_cut_off_ships_nothing() {
    let mut plan = ended("READY /t/plan.md", "opus");
    plan.offline = true;
    let mut w = kit("", &[], vec![plan]);
    w.raw_work = Some(vec![Pick {
        size: "M".into(),
        ..pick("A.", "x")
    }]);
    w.stop_after = 1;
    run(&mut w);
    assert_eq!(w.count("ship "), 0, "{:?}", w.steps);
}

#[test]
fn a_ready_word_that_is_no_commit_ships_nothing_and_is_built_again() {
    let mut w = kit(
        "",
        &["A.", "A.", ""],
        vec![ready("/t/plan.md", "A."), ready("sha1", "A.")],
    );
    w.not_commits = vec!["/t/plan.md".into()];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.starting("ship "), ["ship sha1"]);
    assert!(
        w.says("  \"A.\": the READY word /t/plan.md is not a commit: nothing shipped, built again")
    );
}

const SECTIONS: &str =
    "shared `dev/x/all.rs`\n## Part 1: a\nA1\n## Part 2: b\nB2 `dev/x/two.rs`\n## Part 3: c\nC3";
const PLAN_FILE: &str = "/t/state/plans/x-parts.md";

fn sized_parts(size: &str, built: u32) -> Pick {
    let mut body = "Built in 3 parts: 1 a; 2 b; 3 c.".to_string();
    (1..=built).for_each(|n| {
        let _ = write!(body, "\nPart {n} built.");
    });
    Pick {
        text: format!("**Parts.** *({size} · bug)* {body}"),
        size: size.into(),
        ..pick("Parts.", "")
    }
}

fn planned_parts(sessions: Vec<End>) -> Kit {
    sized_plan("M", SECTIONS, sessions)
}

fn sized_plan(size: &str, plan: &str, sessions: Vec<End>) -> Kit {
    let stop = sessions.len();
    let mut w = kit("", &[], sessions);
    w.item_size = size.into();
    w.raw_work = Some(vec![sized_parts(size, 0)]);
    w.plan = plan.into();
    w.hide_shipping = true;
    w.stop_after = stop;
    w.on_session = Some(|k| {
        let n = part_number(k.count("session build"));
        if k.steps.last().is_some_and(|s| s == "session build") && n < 3 {
            k.part_files
                .push(("Parts.".into(), n, sized_parts(&k.item_size, n).text));
        }
    });
    w.on_shipped = Some(|k| {
        let built = part_number(k.shipped_count);
        k.part_files.retain(|(_, n, _)| *n > built);
        k.raw_work = Some(if built < 3 {
            vec![sized_parts(&k.item_size, built)]
        } else {
            vec![]
        });
    });
    w
}

fn plan_ready() -> End {
    ended("READY plan", "opus")
}

fn reviewed() -> End {
    ended("", "opus")
}

impl Kit {
    fn of_label(&self, label: &str) -> Vec<(&String, &Ask)> {
        let labels = self.starting("session ");
        self.tasks
            .iter()
            .zip(self.asks.iter().map(|(_, ask)| ask))
            .zip(labels)
            .filter(|(_, l)| *l == format!("session {label}"))
            .map(|(pair, _)| pair)
            .collect()
    }
}

#[test]
fn three_parts_with_a_plan_that_fits_start_one_plan_session() {
    let mut w = planned_parts(vec![
        plan_ready(),
        ready("p1", "Parts."),
        reviewed(),
        ready("p2", "Parts."),
        reviewed(),
        ready("p3", "Parts."),
        reviewed(),
    ]);
    run(&mut w);
    assert_eq!(w.count("session plan"), 1, "{:?}", w.steps);
    let builds = w.of_label("build");
    assert_eq!(builds.len(), 3, "{:?}", w.steps);
    assert!(
        ["A1", "B2", "C3"]
            .iter()
            .all(|part| builds[1].0.contains(part)),
        "the build gets the whole plan: {}",
        builds[1].0
    );
    assert_eq!(builds[0].1.plans, ["a.txt"]);
    assert!(builds[1].1.plans.is_empty() && builds[2].1.plans.is_empty());
    assert!(w.says("  part 2 reuses the plan a.txt") && w.says("  part 3 reuses the plan a.txt"));
}

fn sizes_of(w: &Kit) -> Vec<(String, String)> {
    w.starting("session ")
        .iter()
        .zip(&w.asks)
        .map(|(label, (size, _))| (label.replace("session ", ""), size.clone()))
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn every_step_of_an_xl_item_built_in_parts_runs_at_the_items_size_whatever_the_plan_says() {
    let plan = "shared\n## Part 1 (S): a\nA1\n## Part 2 (M): b\nB2\n## Part 3 (L): c\nC3";
    let mut w = sized_plan(
        "XL",
        plan,
        vec![
            plan_ready(),
            ready("p1", "Parts."),
            reviewed(),
            ready("p2", "Parts."),
            reviewed(),
            ready("p3", "Parts."),
            reviewed(),
        ],
    );
    run(&mut w);
    assert_eq!(
        sizes_of(&w),
        pairs(&[
            ("plan", "XL"),
            ("build", "XL"),
            ("review", "XL"),
            ("build", "XL"),
            ("review", "XL"),
            ("build", "XL"),
            ("review", "XL"),
        ]),
        "{:?}",
        w.steps
    );
    assert_eq!(
        w.said_like(&["review:"]),
        ["review: XL, fable high, no answer (cut off)"; 3]
    );
}

#[test]
fn one_build_session_is_asked_for_all_the_parts_left_and_one_review_follows() {
    let mut w = kit(
        "",
        &[],
        vec![
            ended("READY /t/plan.md", "opus"),
            ready("p3", "Parts."),
            ended("READY 0 finds", "opus"),
        ],
    );
    let text = format!("**Parts.** *(M · bug)* {}", three_parts(1));
    w.raw_work = Some(vec![Pick {
        text,
        size: "M".into(),
        ..pick("Parts.", "")
    }]);
    w.stop_after = 3;
    w.queue.names_parts = true;
    run(&mut w);
    assert_eq!(
        w.starting("session"),
        ["session plan", "session build", "session review"],
        "{:?}",
        w.steps
    );
    let build = &w.tasks[1];
    assert!(
        build.contains("build ALL its parts not yet built")
            && build.contains("one commit per part")
            && build.contains("compile and test ONCE")
            && build.contains("LSP tool"),
        "{build}"
    );
    assert!(
        w.tasks[2].contains("log -p --reverse main0..p3"),
        "{}",
        w.tasks[2]
    );
    assert!(w.has("ship p3"), "{:?}", w.steps);
}

#[test]
fn a_one_part_xl_item_keeps_its_size_whatever_the_plan_says() {
    let mut w = kit("", &[], vec![plan_ready(), ready("p1", "One."), reviewed()]);
    w.raw_work = Some(vec![Pick {
        size: "XL".into(),
        ..pick("One.", "x")
    }]);
    w.plan = "shared\n## Part 1 (S): a\nA1".into();
    w.stop_after = 3;
    run(&mut w);
    assert_eq!(
        sizes_of(&w),
        pairs(&[("plan", "XL"), ("build", "XL"), ("review", "XL")]),
        "{:?}",
        w.steps
    );
}

#[test]
fn a_file_changed_after_the_plan_gives_part_two_one_replan_on_the_same_file() {
    let mut w = planned_parts(vec![
        plan_ready(),
        ready("p1", "Parts."),
        reviewed(),
        plan_ready(),
        ready("p2", "Parts."),
        reviewed(),
    ]);
    w.touches = vec!["Other item: its fix".into()];
    run(&mut w);
    let plans = w.of_label("plan");
    assert_eq!(plans.len(), 2, "{:?}", w.steps);
    assert!(
        plans[1]
            .0
            .contains(&format!("RE-PLAN: {PLAN_FILE} holds your item's plan")),
        "{}",
        plans[1].0
    );
    let cleared = w
        .writes
        .iter()
        .filter(|(path, text)| path == PLAN_FILE && text.is_empty());
    assert_eq!(cleared.count(), 1, "{:?}", w.writes);
}

#[test]
fn a_plan_wrong_on_part_three_replans_once_then_builds() {
    let mut w = planned_parts(vec![
        plan_ready(),
        ready("p1", "Parts."),
        reviewed(),
        ready("p2", "Parts."),
        reviewed(),
        ended("FAILED Parts. · plan wrong: no such file", "opus"),
        plan_ready(),
        ready("p3", "Parts."),
        reviewed(),
    ]);
    run(&mut w);
    let plans = w.of_label("plan");
    assert_eq!(plans.len(), 2, "{:?}", w.steps);
    assert!(
        plans[1].0.contains("does not fit part 3: no such file"),
        "{}",
        plans[1].0
    );
    assert_eq!(w.of_label("build").len(), 4, "{:?}", w.steps);
}

#[test]
fn part_one_clears_an_old_plan_file_then_plans() {
    let mut w = planned_parts(vec![plan_ready(), ready("p1", "Parts."), reviewed()]);
    w.files.insert(PLAN_FILE.into(), "OLD".into());
    run(&mut w);
    assert_eq!(w.writes[0], (PLAN_FILE.to_string(), String::new()));
    assert_eq!(w.count("session plan"), 1);
    let builds = w.of_label("build");
    assert!(
        builds[0].0.contains("A1") && !builds[0].0.contains("OLD"),
        "{}",
        builds[0].0
    );
    assert!(w.writes[1].0.ends_with("x-parts.base"), "{:?}", w.writes);
}

const KEPT: &str = "/t/state/plans/x-item.kept";

fn fix_cut_off(then: Vec<End>) -> Kit {
    let mut fix = ended("", "opus");
    fix.offline = true;
    let mut sessions = vec![
        ended("READY /t/plan.md", "opus"),
        ready("sha1", "Item."),
        ended("READY 2 finds", "opus"),
        fix,
    ];
    sessions.extend(then);
    let mut w = kit("", &[], sessions);
    w.raw_work = Some(vec![large()]);
    w
}

#[test]
fn a_fix_cut_off_goes_on_from_its_built_commit_and_plans_nothing_new() {
    let mut w = fix_cut_off(vec![ready("sha2", "Item."), ended("READY 0 finds", "opus")]);
    w.stop_after = 6;
    run(&mut w);
    assert_eq!(
        w.starting("session"),
        [
            "session plan",
            "session build",
            "session review",
            "session build",
            "session build",
            "session review"
        ]
    );
    assert!(
        w.tasks[4].contains("git cherry-pick $(git merge-base HEAD sha1)..sha1")
            && w.tasks[4].contains("A review found these 2 things")
            && w.tasks[4].ends_with("THE PLAN"),
        "{}",
        w.tasks[4]
    );
    assert!(
        w.says("  part 1 goes on from its built commit sha1: 2 finds left"),
        "{:?}",
        w.said
    );
    let kept: Vec<&str> = w
        .writes
        .iter()
        .filter(|(path, _)| path == KEPT)
        .map(|(_, text)| text.lines().next().unwrap_or_default())
        .collect();
    assert_eq!(
        kept,
        [
            "part 1 round 0 finds 0 sha1",
            "part 1 round 1 finds 2 sha1",
            "part 1 round 1 finds 2 sha1",
            "part 1 round 1 finds 0 sha2",
            ""
        ]
    );
    assert!(w.has("ship sha2"), "{:?}", w.steps);
}

#[test]
fn a_kept_commit_that_is_gone_is_planned_and_built_again() {
    let mut w = fix_cut_off(vec![
        ended("READY /t/plan.md", "opus"),
        ready("sha2", "Item."),
        ended("READY 0 finds", "opus"),
    ]);
    w.worktree.lost_commit = true;
    w.stop_after = 7;
    run(&mut w);
    assert_eq!(w.count("session plan"), 2, "{:?}", w.steps);
    assert!(w.tasks.iter().all(|task| !task.contains("cherry-pick")));
}

#[test]
fn the_kept_commit_is_on_disk_while_a_fix_or_a_resume_runs() {
    let mut w = fix_cut_off(vec![ready("sha2", "Item."), ended("READY 0 finds", "opus")]);
    w.stop_after = 6;
    w.on_session = Some(|k| {
        let held = k.files.get(KEPT).cloned().unwrap_or_default();
        k.writes.push(("seen".into(), held));
    });
    run(&mut w);
    let seen: Vec<&str> = w
        .writes
        .iter()
        .filter(|(path, _)| path == "seen")
        .map(|(_, held)| held.as_str())
        .collect();
    let first: Vec<&str> = seen
        .iter()
        .map(|held| held.lines().next().unwrap_or_default())
        .collect();
    assert_eq!(
        first,
        [
            "",
            "",
            "part 1 round 0 finds 0 sha1",
            "part 1 round 1 finds 2 sha1",
            "part 1 round 1 finds 2 sha1",
            "part 1 round 1 finds 0 sha2"
        ]
    );
    assert_eq!(w.files[KEPT], "");
}

#[test]
fn a_resume_cut_off_is_gone_on_from_at_the_next_start_too() {
    let mut cut = ended("", "opus");
    cut.offline = true;
    let mut w = fix_cut_off(vec![
        cut,
        ready("sha2", "Item."),
        ended("READY 0 finds", "opus"),
    ]);
    w.stop_after = 7;
    run(&mut w);
    assert_eq!(w.count("session plan"), 1, "{:?}", w.steps);
    assert!(
        w.tasks[5].contains("git cherry-pick $(git merge-base HEAD sha1)..sha1"),
        "{}",
        w.tasks[5]
    );
    assert!(w.has("ship sha2"), "{:?}", w.steps);
}

#[test]
fn a_runner_that_died_in_a_review_goes_on_from_the_built_commit() {
    for round in [0, 1] {
        let mut w = kit(
            "",
            &[],
            vec![ready("sha2", "Item."), ended("READY 0 finds", "opus")],
        );
        w.raw_work = Some(vec![large()]);
        w.files
            .insert(KEPT.into(), format!("part 1 round {round} finds 0 sha1\n"));
        w.stop_after = 2;
        run(&mut w);
        assert_eq!(w.count("session plan"), 0, "{:?}", w.steps);
        assert!(
            w.tasks[0].contains("git cherry-pick $(git merge-base HEAD sha1)..sha1")
                && !w.tasks[0].contains("A review found"),
            "{}",
            w.tasks[0]
        );
        assert_eq!(w.count("session review"), 1, "{:?}", w.steps);
        assert!(
            w.says("  part 1 goes on from its built commit sha1: its review left"),
            "{:?}",
            w.said
        );
        assert_eq!(w.files[KEPT], "");
        assert!(w.has("ship sha2"), "{:?}", w.steps);
    }
}

#[test]
fn only_the_build_session_of_a_cloud_lane_gets_a_cloud_task_with_the_next_branch() {
    let sessions = vec![
        ended("READY /t/plan.md", "opus"),
        ready("sha1", "Item."),
        ended("READY 0 finds", "opus"),
    ];
    let mut w = kit("testfix", &[], sessions);
    (w.raw_work, w.stop_after, w.cloud.on, w.tries) = (Some(vec![large()]), 3, true, 1);
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    let tasks: Vec<_> = w.asks.iter().map(|(_, ask)| ask.cloud.as_ref()).collect();
    assert!(tasks[0].is_none() && tasks[2].is_none(), "{tasks:?}");
    let build = tasks[1].expect("the build asks for the cloud");
    assert_eq!(build.branch, "cloud/testfix/item-2");
    assert!(build.task.starts_with("CLOUD PROMPT"), "{}", build.task);
    assert!(build.task.contains("THE PLAN"), "{}", build.task);
    assert!(build.task.ends_with("Your branch: cloud/testfix/item-2"));
    let mut mac = kit("testfix", &[], vec![ready("sha1", "Item.")]);
    (mac.raw_work, mac.stop_after) = (Some(vec![pick("Item.", "x")]), 1);
    run(&mut mac);
    assert!(mac.asks.iter().all(|(_, ask)| ask.cloud.is_none()));
}

#[test]
fn a_shipped_item_says_the_cloud_comparison_when_the_world_has_one() {
    let mut w = kit("testfix", &["First.", ""], vec![ready("sha1", "First.")]);
    w.compare = "  cloud vs Mac, last 5 each: 18 min vs 31 min an item".into();
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        w.said
            .iter()
            .any(|l| l.contains("cloud vs Mac, last 5 each")),
        "{:?}",
        w.said
    );
    let mut quiet = kit("testfix", &["First.", ""], vec![ready("sha1", "First.")]);
    run(&mut quiet);
    assert!(quiet.said.iter().all(|l| !l.contains("cloud vs Mac")));
}

#[test]
fn a_plan_cut_by_a_refused_connection_is_planned_again_not_skipped() {
    let mut plan = ended("", "opus");
    plan.offline = true;
    let mut w = kit("", &[], vec![plan]);
    w.raw_work = Some(vec![Pick {
        size: "M".into(),
        ..pick("A.", "x")
    }]);
    w.stop_after = 1;
    run(&mut w);
    assert!(
        !w.says("  no plan came: the build goes on without one"),
        "{:?}",
        w.steps
    );
}

#[test]
fn a_plan_that_ends_with_no_plan_and_no_cut_goes_on_without_one() {
    let plan = ended("done, no plan", "opus");
    let mut w = kit("", &[], vec![plan]);
    w.raw_work = Some(vec![Pick {
        size: "L".into(),
        ..pick("A.", "x")
    }]);
    w.stop_after = 1;
    run(&mut w);
    assert!(
        w.says("  no plan came: the build goes on without one"),
        "{:?}",
        w.steps
    );
}

#[test]
fn a_cut_plan_session_gives_the_old_plan_file_back() {
    let mut plan = ended("", "opus");
    plan.offline = true;
    let mut w = planned_parts(vec![plan]);
    w.files.insert(PLAN_FILE.into(), "OLD".into());
    run(&mut w);
    assert_eq!(
        w.writes.last().unwrap(),
        &(PLAN_FILE.to_string(), "OLD".to_string())
    );
    assert!(
        !w.writes.iter().any(|(p, _)| p.ends_with("x-parts.base")),
        "{:?}",
        w.writes
    );
}

#[test]
fn a_build_loop_started_on_the_restart_hold_waits_once_then_goes_on() {
    let mut w = kit("", &["A.", ""], vec![ready("a", "A.")]);
    w.restart_looks = 2;
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.said[0], "waits: a restart on new code");
    assert_eq!(
        w.said
            .iter()
            .filter(|line| *line == "waits: a restart on new code")
            .count(),
        1
    );
    assert!(w.slept >= 60);
    assert_ne!(w.tasks.len(), 0);
}

fn cloud_plan_kit(plan: &str) -> Kit {
    let sessions = vec![
        ended("READY /t/plan.md", "opus"),
        ready("sha1", "Item."),
        ended("READY 0 finds", "opus"),
    ];
    let mut w = kit("testfix", &[], sessions);
    (w.raw_work, w.stop_after, w.cloud.on) = (Some(vec![large()]), 3, true);
    w.plan = plan.into();
    w.here = vec!["4d3f7fd1b".into()];
    w.cloud.off_origin = true;
    w
}

fn cloud_asked(w: &Kit) -> bool {
    w.asks.iter().any(|(_, ask)| ask.cloud.is_some())
}

#[test]
fn a_commit_only_on_the_mac_is_pushed_by_its_branch_and_the_cloud_build_starts() {
    let mut w = cloud_plan_kit("cherry-pick 4d3f7fd1b");
    w.branches = vec!["main".into(), "bug-x".into()];
    run(&mut w);
    assert_eq!(w.pushed, ["bug-x"]);
    assert!(cloud_asked(&w));
}

#[test]
fn a_commit_no_branch_can_push_sends_the_build_to_the_mac_with_one_line() {
    for (branches, fails) in [
        (vec![], false),
        (vec!["main".to_string()], false),
        (vec!["bug-x".to_string()], true),
    ] {
        let mut w = cloud_plan_kit("cherry-pick 4d3f7fd1b");
        (w.branches, w.cloud.push_fails) = (branches, fails);
        run(&mut w);
        assert!(!w.pushed.iter().any(|b| b == "main"));
        assert!(!cloud_asked(&w));
        assert!(
            w.says(
                "  the plan names 4d3f7fd1b, which is not on origin, so this build runs on this machine"
            ),
            "{:?}",
            w.said
        );
    }
}

#[test]
fn a_stopped_branch_that_holds_the_commit_is_never_pushed() {
    let mut both = cloud_plan_kit("cherry-pick 4d3f7fd1b");
    both.branches = vec!["stopped/tools-1".into(), "tools/first-item".into()];
    run(&mut both);
    assert_eq!(both.pushed, ["tools/first-item"]);
    assert!(cloud_asked(&both));
    let mut only = cloud_plan_kit("cherry-pick 4d3f7fd1b");
    only.branches = vec!["stopped/tools-1".into()];
    run(&mut only);
    assert!(only.pushed.is_empty(), "{:?}", only.pushed);
    assert!(!cloud_asked(&only));
    assert!(
        only.says(
            "  the plan names 4d3f7fd1b, which is not on origin, so this build runs on this machine"
        ),
        "{:?}",
        only.said
    );
}

#[test]
fn commits_on_origin_and_words_that_are_no_commit_here_push_nothing() {
    let mut on = cloud_plan_kit("cherry-pick 4d3f7fd1b");
    on.cloud.off_origin = false;
    run(&mut on);
    let mut none = cloud_plan_kit("see deadbeef0 and nothing else");
    none.branches = vec!["bug-x".into()];
    run(&mut none);
    assert!(on.pushed.is_empty() && none.pushed.is_empty());
    assert!(cloud_asked(&on) && cloud_asked(&none));
}

#[test]
fn unparked_item_checks_its_parked_build_with_no_build_session() {
    let mut w = kit("", &["First item.", ""], vec![]);
    w.parked_builds
        .insert("First item.".into(), "parked0123".into());
    w.replays = vec![Replayed::On("moved0123".into())];
    run(&mut w);
    assert!(w.has("ship moved0123"), "{:?}", w.steps);
    assert!(w.tasks.is_empty(), "{:?}", w.tasks);
    assert!(
        w.says("start: First item. (from its parked build parked0)"),
        "{:?}",
        w.said
    );
}

#[test]
fn unparked_item_whose_parked_build_fails_rebase_builds_from_plan() {
    let mut w = kit(
        "",
        &["First item.", ""],
        vec![ready("built0123", "First item.")],
    );
    w.parked_builds
        .insert("First item.".into(), "parked0123".into());
    w.replays = vec![Replayed::Failed];
    run(&mut w);
    assert!(!w.has("drop parked First item."), "{:?}", w.steps);
    assert_eq!(w.parked_builds.len(), 1);
    assert!(
        w.said.iter().any(|line| line.contains("parked0")
            && line.contains("does not rebase onto main")
            && line.contains("plan")),
        "{:?}",
        w.said
    );
    assert_eq!(w.built(), ["First item."]);
    assert!(w.has("ship built0123"), "{:?}", w.steps);
}

#[test]
fn unparked_item_whose_rebase_waits_for_source_keeps_its_parked_build() {
    let mut w = kit("", &["First item.", "First item.", ""], vec![]);
    w.parked_builds
        .insert("First item.".into(), "parked0123".into());
    w.replays = vec![Replayed::WaitsForSource, Replayed::On("moved0123".into())];
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(!w.has("drop parked First item."), "{:?}", w.steps);
    assert!(
        w.says(
            "  the rebase session of parked build parked0 for \"First item.\" cannot start now: kept for the next pass"
        ),
        "{:?}",
        w.said
    );
    assert!(w.tasks.is_empty(), "{:?}", w.tasks);
    assert!(w.has("ship moved0123"), "{:?}", w.steps);
}

#[test]
fn finish_and_plan_build_reset_worker_standing_to_idle() {
    let mut w = kit(
        "",
        &["First item.", "Second item.", ""],
        vec![
            ended("READY sha0 First item.", "sonnet"),
            ended("READY sha1 Second item.", "sonnet"),
        ],
    );
    w.flying = Some("shipped".into());
    w.on_shipped = Some(|w| {
        assert_eq!(
            w.standings.last().map(String::as_str),
            Some("standing Idle"),
            "finish must reset standing to Idle before blocking on ship.shipped(): {:?}",
            w.standings
        );
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
}

#[test]
fn a_failed_build_while_shipping_retries_on_main() {
    let mut w = kit(
        "",
        &["First.", "Second.", "Second.", ""],
        vec![
            ready("sha1", "First."),
            ended("FAILED base sha1 does not compile", "opus"),
            ready("sha2", "Second."),
        ],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert!(
        !w.stops.contains(&prw_dev::standing::Stop::Error),
        "{:?}",
        w.stops
    );
    assert!(!w.says("stopping: the build session did not finish"));
    assert!(
        w.tasks[1].contains("build on commit sha1"),
        "{}",
        w.tasks[1]
    );
    assert!(
        w.tasks[2].contains("build on commit main0"),
        "{}",
        w.tasks[2]
    );
    assert!(w.has("ship sha2"), "{:?}", w.steps);
}

#[test]
fn a_failed_build_on_main_after_shipping_retry_still_stops() {
    let mut w = kit(
        "",
        &["First.", "Second.", "Second.", ""],
        vec![
            ready("sha1", "First."),
            ended("FAILED base sha1 does not compile", "opus"),
            ended("FAILED on main", "opus"),
        ],
    );
    assert_eq!(run(&mut w), LoopEnd::Stopping);
    assert!(w.says("stopping: the build session did not finish"));
    assert_eq!(w.tasks.len(), 3);
}

#[test]
fn waking_from_a_pause_repicks_from_queue_and_main() {
    let mut w = kit("", &["Old.", "New.", ""], vec![ready("sha1", "New.")]);
    w.head = "main0".into();
    w.on_ready = Some(|w| {
        if w.head == "main0" {
            w.head = "main1".into();
            prw_dev::session::waits::Ready::Go { waited: true }
        } else {
            prw_dev::session::waits::Ready::Go { waited: false }
        }
    });
    assert_eq!(run(&mut w), LoopEnd::Stopped);
    assert_eq!(w.built(), ["New."]);
    assert!(
        w.tasks[0].contains("build on commit main1"),
        "{}",
        w.tasks[0]
    );
}
