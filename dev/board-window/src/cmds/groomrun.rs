use super::files::{age_of, alive};
use super::survived::Survived;
use super::{groom, groomcheck};
use crate::cmds::devhome::DevHome;
use crate::devchat::NAME as DEV;
use crate::program::PROGRAM;
use crate::queue::Queue;
use crate::reader::{holds, Kept};
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::world::Real as SessionWorld;
use crate::session::{End, Opts, World as _};
use serde_json::Value;
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const WAIT: u64 = 30;
const NO_PID: u64 = 10;
const GUARD: u64 = 60;

pub trait GroomWorld {
    fn tools(&self) -> String;
    fn repo(&self) -> String;
    fn scope(&self) -> String;
    fn want(&mut self, lines: &[String]);
    fn wanted(&mut self) -> Vec<String>;
    fn take(&mut self) -> Vec<String>;
    fn paused(&mut self) -> bool;
    fn lock(&mut self) -> bool;
    fn wait(&mut self);
    fn unlock(&mut self);
    fn groomed(&mut self);
    fn begin(&mut self);
    fn summary(&mut self) -> String;
    fn tell(&mut self, line: &str) -> Option<String>;
    fn clean(&mut self, titles: &[String]) -> bool;
    fn sweep_task(&mut self) -> Option<String>;
    fn session(&mut self, task: &str, label: &str) -> End;
    fn say(&mut self, line: &str);
}

fn named(list: &str) -> &str {
    match list {
        "Queue" => "the Queue",
        "Refactor" => "the Refactor lane",
        "tools" => "the tools' queue",
        other => other,
    }
}

pub fn started_by(lines: &[String]) -> String {
    let mut counts: Vec<(&str, usize)> = vec![];
    for line in lines {
        let list = line.split('\t').next().unwrap_or("");
        match counts.iter_mut().find(|(seen, _)| *seen == list) {
            Some((_, n)) => *n += 1,
            None => counts.push((list, 1)),
        }
    }
    let part = |(i, (list, n)): (usize, &(&str, usize))| {
        format!(
            "{n} {}to {}",
            if i == 0 { "added " } else { "" },
            named(list)
        )
    };
    counts
        .iter()
        .enumerate()
        .map(part)
        .collect::<Vec<_>>()
        .join(", ")
}

pub const DECIDE: &str = "You decide every case yourself and ask nobody; report what you did, never a question. \
When two decisions disagree, the newer decision wins; a Needs loop is broken by the DECISIONS order, the item the older \
decision rules keeps its place. What no decision settles stays as it is. ";

pub const FOLD_BY_FEATURE: &str = "Fold by feature, in every lane: all the items for one feature, such as the gallery items or the New ticket chat items, \
become one item shipped in parts. Items linked by Needs become its parts, in the order of their Needs. \
A file both only name is no reason to fold: README, DECISIONS, CHANGELOG, or a mod.rs, lib.rs or main.rs list.";

pub const FOLD_PARTS: &str = "The merged item's text says \"Built in <N> parts: 1 <what part 1 does>; 2 <what part 2 does>\" \
and holds each part's own text, part 1 first.";

const END: &str = "Never end your reply while something of yours runs. End with exactly one last line: READY groom, or FAILED groom · <why>.";

pub fn fold_rules(t: &str, repo: &str, scope: &str) -> String {
    let tools = scope == "tools";
    let lane = if tools {
        "--lane tools"
    } else {
        "[--lane bugs for a Bugs item, --lane refactor for a Refactor item]"
    };
    let drop = if tools {
        "tools"
    } else {
        "<queue|bugs|refactor>"
    };
    let how = format!(
        "To fold: put the merged item in a file and run {t}/{PROGRAM} run queue-add <name> <file> {lane} --force, then for each part still queued \
{t}/{PROGRAM} run groom drop {drop} \"<part title start>\" \"folded into <the merged title>\"."
    );
    format!(
        "Then carry out these rules yourself. \
(a) two or more S · docs items fold into one docs item. \
(b) two or more small refactor items (title starting \"Move-out:\", S or M) fold into an open wave of at most 6 \
parts, or a new wave; L and XL stay alone. \
(c) an item's kind follows the Kinds line in {repo}/BUILDING.md's Rules for building; a wrong kind you fix yourself \
({t}/{PROGRAM} run groom words: the item's text with the right kind). \
{how} {FOLD_PARTS} The merged item keeps every part's facts and every maintainer line (Confirmed, Spec, Placed) and \
the oldest \
part's Queued: line. \
An item whose code a queued spec's later step rewrites anyway is left as it is, never dropped. \
A queued app item that names a loose file for new code (new code goes in bin/<feature>/), or asks to raise \
tests/architecture.json, is rewritten to follow the rule (groom words). \
An item is about 10 lines: what you'll see first, then the smallest build; an XL is split into parts, each its own item."
    )
}

pub fn freedom(t: &str, list: &str) -> String {
    let g = format!("{t}/{PROGRAM} run groom");
    format!(
        "You may change the queues any way you see fit (order, priorities, folds, words, lanes, parks, later, done). \
         Move items with {g} move {list} \"<title start>\" <to> \"<why>\", where <to> is: \
         queued (a later or parked item whose reason is gone), \
         later (a queued item that disagrees with a decision and is still valuable; the why becomes its Valuable line), \
         parked (waits on the maintainer; name what it waits for), \
         done (shipped on main; the commit sha first, then the proof), \
         or a lane word, queue, bugs, refactor or tools (moves the item to that lane). \
         Each item has a priority, low, medium (a new item), high or urgent, and a lane builds the highest first. \
         To put a queued item first in its lane, set it high: {t}/{PROGRAM} run priority <queue|bugs|testfix|tools|refactor> \"<title start>\" <low|medium|high>. \
         Set priorities by kind: in the Tools lane, speed and cost of the dev process are high and quality of life is low; a bug that breaks a lane is high, other bugs are medium. \
         Never set urgent, and never change a priority the maintainer set. Your order moves stay inside one priority. \
         Order only with a need, a priority or \"Placed: last\". \
         Rewrite an item's words with {g} words {list} \"<title start>\" <file> (the file has no bold title line; title, tag, needs and Confirmed stay). \
         The one exception: a real cut (an item gone with nothing left holding its words) never deletes. \
         Write the four lines Why:, Replaced by:, Proof: and Lost if deleted: to a file in your scratchpad and run {g} cut {list} \"<title start>\" <file>. \
         A fold part, a split, a rewritten text or a built item is no cut. \
         Never cut an item again for the why of its \"kept, not cut\" Confirmed line. \
         Keep what the maintainer's words hold. \
         Never touch code, commit or push."
    )
}

pub fn groom_prompt(t: &str, repo: &str, scope: &str, added: &[String]) -> String {
    let home = DevHome::of(t);
    let home = home.display();
    let news = format!(
        "New: {}.",
        added
            .iter()
            .map(|a| format!("\"{a}\""))
            .collect::<Vec<_>>()
            .join("; ")
    );
    let list = if scope == "tools" {
        "tools"
    } else {
        "<queue|bugs|refactor>"
    };
    let keep = format!("{} {DECIDE}", freedom(t, list));
    let folds = fold_rules(t, repo, scope);
    let overlap = format!(
        "For each new item run {t}/{PROGRAM} run overlap \"<title start>\". It names the items that mention the same files; the items of one feature may share none. {FOLD_BY_FEATURE} "
    );
    if scope == "tools" {
        return format!(
            "An item was added to the pr-watch dev tools' own queue, and the runner grooms it; you are that short \
session, started by the runner; nobody is watching. {news} The list: the item files in {home}/queue/tools/ \
(one file per item; the runner reads them in the queue rule's order). Read the new items first. {overlap}\
Check every item against {t}/../docs/development/dev-tools.md and {t}/specs/, \
and each new item against every other item. Shipped (what it asks is on main already: its code and tests, \
git -C {t} log and the files in {t}) and proven: \
{t}/{PROGRAM} run groom move tools \"<title start>\" done \"<sha> <the proof in a few words>\". \
{folds} {keep}{END}"
        );
    }
    format!(
        "An item was added to the pr-watch queue, and the runner grooms its lists; you are that short session, \
started by the runner; nobody is watching. {news} The lists: the item files of the app queue ({home}/queue/app/), \
the Bugs ({home}/queue/bugs/), the Refactor lane ({home}/queue/refactor/), the parked ones that wait for the maintainer ({home}/queue/parked/app/, \
{home}/queue/parked/bugs/, {home}/queue/parked/refactor/) and the later ones ({home}/queue/later/app/, {home}/queue/later/bugs/, \
{home}/queue/later/refactor/), one file per item. \
Read the new items first. {overlap}Check every item against DECISIONS.md (git -C {repo} show \
origin/main:DECISIONS.md, its lines starting \"- **\"; a decision is a file in decisions/, open the ones an item touches) and the newest decisions (git -C {repo} log -5 -p \
origin/main -- DECISIONS.md decisions/), and each new item against every other item. Shipped (what it asks is on main \
already: its code and tests, CHANGELOG.md, a release; git -C {repo} log --oneline -300, grep the code) \
and proven: {t}/{PROGRAM} run groom move <queue|bugs|refactor> \"<title start>\" done \"<sha> <the proof in a few words>\". {folds} {keep}{END}"
    )
}

pub fn acted(line: &str) -> bool {
    line.split(" · ").any(|part| {
        let digits = part.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0 && !part.starts_with('0') && part[digits..].starts_with(' ')
    })
}

pub fn report(w: &mut dyn GroomWorld) {
    let done = w.summary();
    w.say(&format!("groom: {done}"));
    if !acted(&done) {
        return;
    }
    if let Some(why) = w.tell(&format!("groom: {done}")) {
        w.say(&format!("groom: {DEV} not reached ({why})"));
    }
}

fn taken(w: &mut dyn GroomWorld, ran: &mut usize) -> bool {
    let lines = w.take();
    if lines.is_empty() {
        return false;
    }
    let titles: Vec<String> = lines
        .iter()
        .map(|l| l.split('\t').nth(1).unwrap_or(l).to_string())
        .collect();
    if w.clean(&titles) {
        w.say(&format!(
            "groom: {}: the code check found nothing, no session",
            started_by(&lines)
        ));
        return true;
    }
    w.groomed();
    w.begin();
    w.say(&format!("groom: {}", started_by(&lines)));
    let task = groom_prompt(&w.tools(), &w.repo(), &w.scope(), &titles);
    let end = w.session(&task, "groom");
    report(w);
    if end.limited || end.offline || end.login {
        w.want(&lines);
        return false;
    }
    *ran += 1;
    true
}

pub fn groom_on(w: &mut dyn GroomWorld, list: &str, added: &[String]) -> usize {
    if !added.is_empty() {
        w.want(
            &added
                .iter()
                .map(|title| format!("{list}\t{title}"))
                .collect::<Vec<_>>(),
        );
    }
    if w.paused() {
        let waiting = w.wanted().len();
        if waiting > 0 {
            w.say(&format!("groom: paused by you, {waiting} wait for Resume"));
        }
        return 0;
    }
    let mut ran = 0;
    while !w.wanted().is_empty() && w.lock() {
        let more = taken(w, &mut ran);
        w.unlock();
        if !more {
            break;
        }
    }
    ran
}

pub fn sweep_on(w: &mut dyn GroomWorld) -> bool {
    if w.paused() {
        return false;
    }
    if !w.lock() {
        w.say("groom: the sweep waits for the groom that runs");
        while !w.lock() {
            w.wait();
        }
    }
    let task = w.sweep_task();
    if let Some(task) = &task {
        w.groomed();
        w.begin();
        w.session(task, "groom");
        report(w);
    }
    w.unlock();
    task.is_some()
}

pub fn sweep_then(w: &mut dyn GroomWorld, after: &mut [&mut dyn GroomWorld]) -> usize {
    let mut ran = usize::from(sweep_on(w));
    for a in after.iter_mut() {
        ran += groom_on(&mut **a, "", &[]);
    }
    ran
}

pub struct Real {
    session: SessionWorld,
    scope: String,
    state: PathBuf,
    wants: PathBuf,
    locks: Vec<PathBuf>,
}

pub fn real(tools: &Path, scope: &str) -> Real {
    let state = DevHome::of(tools).join("state");
    let locks = [
        (scope != "tools", ".groom.lock"),
        (scope != "queues", ".groom-tools.lock"),
    ];
    Real {
        session: SessionWorld::at(tools, &Queue::at(tools).branch.repo, Flags::default()),
        scope: scope.to_string(),
        state: state.clone(),
        wants: state.join(if scope == "tools" {
            ".groom-wanted-tools"
        } else {
            ".groom-wanted"
        }),
        locks: locks
            .into_iter()
            .filter(|(mine, _)| *mine)
            .map(|(_, name)| state.join(name))
            .collect(),
    }
}

fn make(path: &Path) -> bool {
    let made = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path);
    made.and_then(|mut file| file.write_all(std::process::id().to_string().as_bytes()))
        .is_ok()
}

fn rid(path: &Path) {
    let _ = fs::remove_file(path);
}

fn held(lock: &Path) -> bool {
    let Some(age) = age_of(lock) else {
        return false;
    };
    let text = fs::read_to_string(lock).unwrap_or_default();
    let pid = text.trim();
    let runs = if !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()) {
        pid.parse().is_ok_and(alive)
            && crate::reader::procs::run_of(pid).is_none_or(|(ran, _)| ran + 1 >= age)
    } else {
        age < NO_PID
    };
    runs
}

fn take_lock(lock: &Path) -> bool {
    if make(lock) {
        return true;
    }
    let guard = PathBuf::from(format!("{}.takeover", lock.display()));
    if age_of(&guard).unwrap_or(0) > GUARD {
        rid(&guard);
    }
    if held(lock) || !make(&guard) {
        return false;
    }
    let got = !held(lock) && {
        rid(lock);
        make(lock)
    };
    rid(&guard);
    got
}

fn lines_of(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

impl Real {
    fn tools_dir(&self) -> PathBuf {
        self.session.ship.q.tools.clone()
    }

    fn record(&self, verb: &str) -> String {
        Survived::of(|| {
            groom::run_on(
                &self.session.ship.q,
                &[verb.to_string(), self.scope.clone()],
            )
            .printed()
        })
        .unwrap_or_default()
    }
}

impl GroomWorld for Real {
    fn tools(&self) -> String {
        self.tools_dir().display().to_string()
    }

    fn repo(&self) -> String {
        self.session.ship.q.branch.repo.display().to_string()
    }

    fn scope(&self) -> String {
        self.scope.clone()
    }

    fn want(&mut self, lines: &[String]) {
        if let Ok(mut file) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.wants)
        {
            let _ = file.write_all(
                lines
                    .iter()
                    .fold(String::new(), |mut out, l| {
                        let _ = writeln!(out, "{l}");
                        out
                    })
                    .as_bytes(),
            );
        }
    }

    fn wanted(&mut self) -> Vec<String> {
        lines_of(&self.wants)
    }

    fn take(&mut self) -> Vec<String> {
        let mine = PathBuf::from(format!("{}.{}", self.wants.display(), std::process::id()));
        if fs::rename(&self.wants, &mine).is_err() {
            return vec![];
        }
        let taken = lines_of(&mine);
        rid(&mine);
        taken
    }

    fn paused(&mut self) -> bool {
        let now =
            self.scope == "all" && std::env::var_os("PRW_GROOM_NOW").is_some_and(|v| v == "1");
        !now && holds::read(&mut Kept::default(), &self.state)
            .job_paused("groom")
            .is_some()
    }

    fn lock(&mut self) -> bool {
        for (i, lock) in self.locks.iter().enumerate() {
            if !take_lock(lock) {
                self.locks[..i].iter().for_each(|got| rid(got));
                return false;
            }
        }
        true
    }

    fn wait(&mut self) {
        std::thread::sleep(std::time::Duration::from_secs(WAIT));
    }

    fn unlock(&mut self) {
        self.locks.iter().for_each(|lock| rid(lock));
    }

    fn groomed(&mut self) {
        let _ = fs::write(DevHome::of(self.tools_dir()).join("state/.groomed"), "");
    }

    fn begin(&mut self) {
        self.record("begin");
    }

    fn summary(&mut self) -> String {
        self.record("summary")
    }

    fn tell(&mut self, line: &str) -> Option<String> {
        self.session.ship.tell_dev(line)
    }

    fn clean(&mut self, titles: &[String]) -> bool {
        let asked: Vec<String> = ["add".to_string()]
            .into_iter()
            .chain(titles.iter().cloned())
            .collect();
        Survived::of(|| groomcheck::run(&self.tools_dir(), &asked))
            .is_some_and(|said| said.is_ok_and(|said| said.trim() == "clean"))
    }

    fn sweep_task(&mut self) -> Option<String> {
        let said =
            Survived::of(|| groomcheck::run(&self.tools_dir(), &["sweep".to_string()]))?.ok()?;
        let task: Value = serde_json::from_str(&said).ok()?;
        task["prompt"].as_str().map(String::from)
    }

    fn session(&mut self, task: &str, label: &str) -> End {
        SessionCmd::start(
            &self.tools_dir(),
            &self.session.ship.q.branch.repo,
            task,
            label,
            Opts::default(),
        )
    }

    fn say(&mut self, line: &str) {
        self.session.say(line);
    }
}
