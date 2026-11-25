// The groom session (the maintainer, 2026-10-07: "you can even groom the queue"; then, 2026-10-19, once a day was too slow: groom each
// time an item is added). After a pass applies items, one short session looks at the lists: it drops what it proves shipped or
// duplicated and decides the rest itself (prw-dev run groom drop, move and words; state/groom.json). Two scopes: the queues (PR
// Watch's Queue, Bugs and Refactor lane; their runners share one) and the tools' queue (the tools runner's own). A groom's drops start
// no groom: only an add does. What was added waits in a wants file until a session takes it; a lock keeps one session per scope, and
// the one that holds it runs what was added meanwhile. The twin of what runner/ts/groom.ts and groomworld.mjs were: `groom_on`,
// `sweep_on` and the prompts take the world as a `GroomWorld`; the real one is below: the scope's wants file (state/.groom-wanted, the
// tools': .groom-wanted-tools) and lock (state/.groom.lock, .groom-tools.lock; its pid, the same text node wrote, so a runner on the
// old code and one on the new keep out of each other), state/.groomed (when the last groom began), the record (groom.rs) and a Claude
// session in the clone. One groom runs at a time on the queue: a sweep waits for the lock, and what was added meanwhile is groomed after it.
use super::files::{age_of, alive};
use super::survived::Survived;
use super::{groom, groomcheck};
use crate::cmds::devhome::DevHome;
use crate::devchat::NAME as DEV;
use crate::program::PROGRAM;
use crate::queue::Queue;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::world::Real as SessionWorld;
use crate::session::{End, Opts, World as _};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const WAIT: u64 = 30; // seconds a sweep waits between looks at a lock another groom holds
const NO_PID: u64 = 10; // seconds a lock may stand with no pid in it: its holder is still writing
const GUARD: u64 = 60; // seconds a takeover guard may stand: an older one was left by a runner that died inside

/// What a groom needs of the world. The scope: queues, tools or all (the model sweep's, every lane)
pub trait GroomWorld {
    /// The tools root
    fn tools(&self) -> String;
    /// The pr-watch clone
    fn repo(&self) -> String;
    fn scope(&self) -> String;
    /// "<list>\t<title>" lines added to the scope's wants file
    fn want(&mut self, lines: &[String]);
    /// The lines waiting there
    fn wanted(&mut self) -> Vec<String>;
    /// All the wanted lines, taken out in one step: an add made meanwhile is not lost, it waits for the next take
    fn take(&mut self) -> Vec<String>;
    /// The scope's groom lock taken; one held by a dead pid is taken over
    fn lock(&mut self) -> bool;
    /// One look later: a lock another groom holds
    fn wait(&mut self);
    fn unlock(&mut self);
    /// state/.groomed: the last groom began now
    fn groomed(&mut self);
    /// groom begin <scope>: that scope's record afresh
    fn begin(&mut self);
    /// groom summary <scope>: what the session did, in one line
    fn summary(&mut self) -> String;
    /// A line told to the dev chat (pr-watch-dev): why it was not reached, none when it was
    fn tell(&mut self, line: &str) -> Option<String>;
    /// groom-check add: the code finds nothing about these items, no session
    fn clean(&mut self, titles: &[String]) -> bool;
    /// groom-check sweep: the task of a sweep that is due (marked as begun by asking), else none
    fn sweep_task(&mut self) -> Option<String>;
    /// One Claude session in the clone
    fn session(&mut self, task: &str, label: &str) -> End;
    /// A queue.log line
    fn say(&mut self, line: &str);
}

/// A list's name in a sentence
fn named(list: &str) -> &str {
    match list {
        "Queue" => "the Queue",
        "Refactor" => "the Refactor lane",
        "tools" => "the tools' queue",
        other => other, // Bugs
    }
}

/// What started the groom, from the "<list>\t<title>" lines: "1 added to the Queue, 2 to Bugs"
pub fn started_by(lines: &[String]) -> String {
    let mut counts: Vec<(&str, usize)> = vec![]; // in the order first seen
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

/// The groom asks nothing (the maintainer, 2026-11-08 19:00: "groom should not ask questions, ever, it shoudl be an independent
/// operator, it grooms, it's responsibility is grooming, not doubting itself"): each case has an action it takes alone
pub const DECIDE: &str = "You decide every case yourself and ask nobody; report what you did, never a question. \
When two decisions disagree, the newer decision wins; a Needs loop is broken by the DECISIONS order, the item the older \
decision rules keeps its place. What no decision settles stays as it is. ";

/// When items fold: the groom's, the sweep's and queue-add's question say it the same (DECISIONS, the groom's entry, Then of 2026-11-14,
/// 12:06 and 12:08: by feature, shipped in parts, in every lane; it widens the same-code rule of 2026-11-08)
pub const FOLD_BY_FEATURE: &str = "Fold by feature, in every lane: all the items for one feature, such as the gallery items or the New ticket chat items, \
become one item shipped in parts. Items linked by Needs become its parts, in the order of their Needs. \
A file both only name is no reason to fold: README, DECISIONS, CHANGELOG, or a mod.rs, lib.rs or main.rs list.";

/// How a fold writes its parts: the text an item built in parts has (reader/parts.rs reads it)
pub const FOLD_PARTS: &str = "The merged item's text says \"Built in <N> parts: 1 <what part 1 does>; 2 <what part 2 does>\" \
and holds each part's own text, part 1 first.";

const END: &str = "Never end your reply while something of yours runs. End with exactly one last line: READY groom, or FAILED groom · <why>.";

/// The rules the session carries out itself (the maintainer, 2026-10-20: the queue was grouped by hand, "make sure what we did now
/// with the queue becomes part of the grooming session"): the folds and the kind. How a fold is done the same in both
/// scopes: queue-add for the merged item, groom drop for each part (their queues are the folders dev/queue/<lane>/)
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

/// What the groom may change itself, and the one exception (a real cut opens a delete topic): shared by an add's groom and the sweep
pub fn freedom(t: &str, list: &str) -> String {
    let g = format!("{t}/{PROGRAM} run groom");
    format!(
        "You may change the queues any way you see fit (order, VIP, folds, words, lanes, parks, later, done). \
         Move items with {g} move {list} \"<title start>\" <to> \"<why>\", where <to> is: \
         queued (a later or parked item whose reason is gone), \
         later (a queued item that disagrees with a decision and is still valuable; the why becomes its Valuable line), \
         parked (waits on the maintainer; name what it waits for), \
         done (shipped on main; the commit sha first, then the proof), \
         or a lane word, queue, bugs, refactor or tools (moves the item to that lane). \
         To put a queued item first in its lane, mark it VIP: {t}/{PROGRAM} run vip <queue|bugs|testfix|tools|refactor> \"<title start>\". \
         Order only with a need, VIP or \"Placed: last\". \
         Rewrite an item's words with {g} words {list} \"<title start>\" <file> (the file has no bold title line; title, tag, needs and Confirmed stay). \
         The one exception: a real cut (an item gone with nothing left holding its words) never deletes. \
         Write the four lines Why:, Replaced by:, Proof: and Lost if deleted: to a file in your scratchpad and run {g} cut {list} \"<title start>\" <file>. \
         A fold part, a split, a rewritten text or a built item is no cut. \
         Never cut an item again for the why of its \"kept, not cut\" Confirmed line. \
         Keep what the maintainer's words hold. \
         Never touch code, commit or push."
    )
}

/// The groom session's task: `added` the new titles, read first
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

/// Whether a summary line says the session did something: any of its counts is above 0
pub fn acted(line: &str) -> bool {
    line.split(" · ").any(|part| {
        let digits = part.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0 && !part.starts_with('0') && part[digits..].starts_with(' ')
    })
}

/// What a groom session did, said in queue.log as "groom: <summary>" and told to the dev chat once when it did something (a count
/// above 0); one that did nothing tells nobody. A chat that is not reached is one queue.log line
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

/// One take of the wants under the lock: whether the loop goes on. A session cut by the usage limit, the network or the login wants
/// its lines again and ends the loop (the next pass tries it: going on here would spin)
fn taken(w: &mut dyn GroomWorld, ran: &mut usize) -> bool {
    let lines = w.take();
    if lines.is_empty() {
        return false; // the holder before us took them
    }
    let titles: Vec<String> = lines
        .iter()
        .map(|l| l.split('\t').nth(1).unwrap_or(l).to_string())
        .collect();
    if w.clean(&titles) {
        // the code check finds nothing (the maintainer, 2026-11-06 10:37: "yes to both groom questions"): the model is skipped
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

/// After an add: `added` the titles just added to `list` (none: only what is wanted already). Runs a groom session for what is wanted
/// while the scope's lock is ours, again for an add made meanwhile. How many sessions ran. A lock held by another runner: none, the
/// wants kept; that holder's loop, or either runner's next pass, runs them
pub fn groom_on(w: &mut dyn GroomWorld, list: &str, added: &[String]) -> usize {
    if !added.is_empty() {
        w.want(
            &added
                .iter()
                .map(|title| format!("{list}\t{title}"))
                .collect::<Vec<_>>(),
        );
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

/// The model sweep (the maintainer, 2026-11-06 10:37): when the code check says one is due (a short list once a day, every live item
/// once a week; groomcheck/), one session reads the list it built. The scope's lock keeps it from an add's groom: a held lock makes it wait, and it asks
/// for nothing meanwhile, so nothing is marked as begun. A sweep cut by the usage limit waits for the next day's. Whether a session ran
pub fn sweep_on(w: &mut dyn GroomWorld) -> bool {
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

/// A sweep, then the grooms of what was added while it ran (they wait in the wants files). How many sessions ran
pub fn sweep_then(w: &mut dyn GroomWorld, after: &mut [&mut dyn GroomWorld]) -> usize {
    let mut ran = usize::from(sweep_on(w));
    for a in after.iter_mut() {
        ran += groom_on(&mut **a, "", &[]);
    }
    ran
}

/// The real world of one scope's groom in a tools folder
pub struct Real {
    session: SessionWorld,
    scope: String,
    wants: PathBuf,
    locks: Vec<PathBuf>,
}

/// The groom's real world for `scope` (queues, tools or all). The sweep (all) takes both locks, so no add's groom runs beside it
pub fn real(tools: &Path, scope: &str) -> Real {
    let state = DevHome::of(&tools).join("state");
    let locks = [
        (scope != "tools", ".groom.lock"),
        (scope != "queues", ".groom-tools.lock"),
    ];
    Real {
        session: SessionWorld::at(tools, &Queue::at(tools).branch.repo, Flags::default()),
        scope: scope.to_string(),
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

/// A file made with this pid in it; false when it is there
fn make(path: &Path) -> bool {
    let made = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path);
    made.and_then(|mut file| file.write_all(std::process::id().to_string().as_bytes()))
        .is_ok()
}

fn rid(path: &Path) {
    let _ = fs::remove_file(path); // gone already
}

/// The lock's holder runs: its pid is alive and that process did not begin after the lock was written (a younger one got the pid from a
/// reboot; a process `ps` cannot tell about still holds); however long it holds. No pid yet: a holder a moment old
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

/// One lock taken; a dead holder's taken over, by only one runner at a time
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
        rid(lock); // looked at again inside the guard: the other may have just done it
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

    /// One of the record's verbs for this scope (groom.rs): what it printed, "" when it broke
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
                    .map(|l| format!("{l}\n"))
                    .collect::<String>()
                    .as_bytes(),
            );
        }
    }

    fn wanted(&mut self) -> Vec<String> {
        lines_of(&self.wants)
    }

    /// One rename: an add after it starts a new file, none is lost
    fn take(&mut self) -> Vec<String> {
        let mine = PathBuf::from(format!("{}.{}", self.wants.display(), std::process::id()));
        if fs::rename(&self.wants, &mine).is_err() {
            return vec![];
        }
        let taken = lines_of(&mine);
        rid(&mine);
        taken
    }

    /// Every lock of the scope, or none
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

    /// The check not answering "clean" (a refusal, a queue it cannot read, a check that broke): the model runs, as before
    fn clean(&mut self, titles: &[String]) -> bool {
        let asked: Vec<String> = ["add".to_string()]
            .into_iter()
            .chain(titles.iter().cloned())
            .collect();
        Survived::of(|| groomcheck::run(&self.tools_dir(), &asked))
            .is_some_and(|said| said.is_ok_and(|said| said.trim() == "clean"))
    }

    /// Nothing due prints nothing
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
