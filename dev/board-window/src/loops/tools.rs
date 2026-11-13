// The tools runner's loop (it was runner/ts/toolsloop.ts; tmux pr-watch-tools-runner, LANE=tools; the maintainer, 2026-10-07:
// "I hoped it would be automated", then a third runner, "tool runner"): the tools' own queue (the item files of
// dev/queue/tools/) built by itself, one item at a time, beside the feature and bug runners. Each pass: the clone takes main
// when it can, its stop, the usage gate, the lock on origin, the old inbox, the groom after an add; then its first item by the
// queue rule: a fresh worktree of the repo at main on branch tools/<slug> (../pr-watch-work/tools), a plan session for an item
// of size M or larger, then one build session there (runner/prompt-tools.md, the lane's settings; plan.rs), then the check and
// the landing or the park (toolsland/). A VIP mark goes first, past the usage gate (your Pause still holds it). An empty queue
// waits, never ends. Its queue.log lines start "[tools] ". Pure: the runner's world comes in as a `ToolsWorld`, the real one
// is toolsworld.rs.
use super::pass::{gate_wait, idle_wait, nap, new_code, pause_here, stopped, vip_past_gate, LockGate, LoopEnd, PassWorld, Tries, BETWEEN};
use super::plan::{plan_and_build, plan_note, Ask, Build};
use super::prompts::review_prompt;
use crate::queue::text::slug_of;
use crate::session::End;
use crate::ship::short;

pub const AGAIN_WAIT: u64 = 1800; // seconds before the same item again after the network

/// An item the loop picked: its file's name (<id>.json), its title, its whole text (what the runner counts its builds by)
/// and its size (S, M, L or XL)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick {
    pub name: String,
    pub title: String,
    pub text: String,
    pub size: String,
}

/// What a build came to: built (landed or parked), again later (nothing kept), or stopping (no worktree)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Built {
    Built,
    Again,
    Stopping,
}

/// What the tools loop needs of the world beside a pass's: the item's worktree and its git, the queue folder, the sessions, the
/// landing (toolsland/), the groom and the old inbox
pub trait ToolsWorld: PassWorld {
    /// The tools root in the live folder: the clone's dev/
    fn t(&self) -> String;
    /// The item's worktree: ../pr-watch-work/tools
    fn wt(&self) -> String;
    /// tools-flight <args>: the devboard's Tools In flight
    fn flight(&mut self, args: &[&str]);
    /// One Claude session in the worktree, for an item of that size
    fn session(&mut self, task: &str, label: &str, size: &str, ask: &Ask) -> End;
    /// "" when none
    fn read(&mut self, path: &str) -> String;
    /// The sha checked out there
    fn head(&mut self, dir: &str) -> String;
    /// Where a build writes its item's whole new text (a part built)
    fn part_path(&mut self, item: &str) -> String;
    /// That file removed
    fn drop_part(&mut self, item: &str);
    /// The worktree gone, and `branch` with it when named
    fn drop_tree(&mut self, branch: &str);
    /// The built item checked, then landed or parked
    fn land(&mut self, item: &str, branch: &str);
    /// Parked with `why`, its branch kept
    fn park_item(&mut self, item: &str, branch: &str, why: &str);
    /// The clone takes main once nothing is in the way
    fn settle_live(&mut self);
    /// The lane runs on Antigravity: the usage gate is not asked, its builds spend none of the Claude week
    fn agy_on(&mut self) -> bool;
    /// The groom after an add to the tools' queue, with the titles added
    fn groom(&mut self, added: &[String]);
    /// The queue's turn moves on past the item started
    fn turn(&mut self, item: &str);
    /// The first item of the queue folder by the queue rule, none when it has none it can build now
    fn first_item(&mut self) -> Option<Pick>;
    /// The first VIP mark's item, a mark or an item a mark needs
    fn vip_item(&mut self) -> Option<Pick>;
    /// Its build ended: that item's mark is gone (`name`: its file's)
    fn vip_done(&mut self, name: &str);
    /// The first file of the queue it cannot read as an item, "" when none
    fn unread_line(&mut self) -> String;
    /// The titles of the files added since the last look (hand-written ones committed first)
    fn new_items(&mut self) -> Vec<String>;
    /// The *.item files left in inbox/tools/ (the old tools inbox), by name: each with its title
    fn old_inbox(&mut self) -> Vec<(String, String)>;
    /// One of them through queue-add, then to inbox/tools/done/: "" when queued, else the why it was refused
    fn take_old(&mut self, name: &str) -> String;
    fn branch_exists(&mut self, branch: &str) -> bool;
    /// A new worktree of the repo at main on `branch`, the board's types copied in
    fn fresh_tree(&mut self, branch: &str) -> bool;
    /// runner/prompt-tools.md
    fn prompt(&mut self) -> String;
    /// runner/prompt-plan.md
    fn plan_prompt(&mut self) -> String;
    /// runner/prompt-review.md
    fn review_prompt(&mut self) -> String;
    /// The Review row for that size, "<model> <effort> <workflows>"
    fn review_on(&mut self, size: &str) -> String;
    /// A new plan file, state/plans/tools-<slug>.md (its folder made)
    fn plan_file(&mut self, slug: &str) -> String;
    /// Returns once a Claude session may start: true; false when its stop came first
    fn ready(&mut self) -> bool;
    /// Returns once no ticket session waits for the Mac
    fn hold_while(&mut self);
}

/// The item's worktree as the prompts name it: its folder, its branch and the sha it was made at
pub struct Tree<'a> {
    pub wt: &'a str,
    pub branch: &'a str,
    pub head: &'a str,
}

/// tools/<slug>, or tools/<slug>-2, -3 … while `taken` says a parked item (or an earlier try) keeps that branch
pub fn free_branch(title: &str, taken: &mut dyn FnMut(&str) -> bool) -> String {
    let name = format!("tools/{}", slug_of(title));
    let mut free = name.clone();
    let mut n = 2;
    while taken(&free) {
        free = format!("{name}-{n}");
        n += 1;
    }
    free
}

/// The build session's task: runner/prompt-tools.md, then the runner's note
pub fn build_prompt(prompt: &str, tree: &Tree, item: &str, text: &str) -> String {
    let Tree { wt, branch, head } = tree;
    format!("{}\n\nRUNNER NOTE: your folder is {wt}, on branch {branch}, made from main at {}. Your item: {item}{text}", prompt.trim_end(), short(head))
}

/// Where the item's words are: its file in the queue folder (read only); a pair's JSON holds its fields and names its words
/// (content: a file under queue/items/). The build changes them (a part built, a new title) only by writing the whole new text
/// to `part`, which the runner puts in the item after the merge. "" for an item with no file
pub fn item_note(t: &str, name: &str, part: &str) -> String {
    if name.is_empty() {
        return String::new();
    }
    let pair = if name.ends_with(".json") { format!("; a pair: its words are in the file its content names, under {t}/queue/items/") } else { String::new() };
    let change = if part.is_empty() { ".".to_string() } else { format!("; to change it (a part built, a new title) write its whole new text to {part}.") };
    format!(" Your item's text: {t}/queue/tools/{name} (read only{pair}){change}")
}

/// The plan session's task: runner/prompt-plan.md, then the runner's note (its folder, the plan's file, the build's words when
/// it found the last plan wrong)
pub fn plan_prompt(prompt: &str, tree: &Tree, file: &str, wrong: &str, item: &str, text: &str) -> String {
    let Tree { wt, branch, head } = tree;
    let corrected = if wrong.is_empty() { String::new() } else { format!(" The build found your last plan wrong: {wrong}. Correct the plan.") };
    format!(
        "{}\n\nRUNNER NOTE: you plan for the tools runner: the tools are the pr-watch repo's dev/ folder; your folder is {wt}, on branch {branch}, made from main at {} (read in it; edit and commit nothing). In place of WORK.md and DECISIONS.md read README.md and specs/ for your item; the item's own text is in its file in the queue folder (named below; read it, never change it). Never touch the live folder, its state/ or sessions/ (the plan file below is the one thing you write there). Write the plan to {file}.{corrected} Your item: {item}{text}",
        prompt.trim_end(),
        short(head)
    )
}

/// A file left in the old tools inbox (inbox/tools/: sessions still write there) goes into the queue folder, not unseen (the
/// maintainer, 2026-10-24: "Runner takes them"); one queue-add refuses goes to done/ as <name>.failed
pub fn take_old_inbox(w: &mut dyn ToolsWorld) {
    for (name, title) in w.old_inbox() {
        let why = w.take_old(&name);
        let named = if title.is_empty() { &name } else { &title };
        w.say(&if why.is_empty() { format!("  taken from the old inbox: {named}") } else { format!("  not taken from the old inbox: {named}: {why}") });
    }
}

/// A file of the queue the runner cannot read as an item, said once while it stays (never "empty" while one is there;
/// 2026-10-08: six items written as bullets waited six hours). `heard`: the one said last. The idle words are said again when
/// it changes. Returns the one there now
pub fn unread_said(w: &mut dyn ToolsWorld, heard: &str) -> String {
    let line = w.unread_line();
    if line == heard {
        return line;
    }
    if !line.is_empty() {
        w.say(&format!("the tools' queue has a file it cannot read as an item (its first line begins \"**<title>**\"): {line}"));
    }
    w.set_idle(false);
    line
}

/// One item of the tools loop, as plan.rs builds it: its sessions in the worktree, on `branch`
struct OneItem<'a> {
    w: &'a mut dyn ToolsWorld,
    pick: &'a Pick,
    branch: &'a str,
}

impl OneItem<'_> {
    /// The runner's note of the item's words (`part`: where a build writes its new text, "" for a plan), after the prompt
    /// `told` makes of the worktree
    fn task(&mut self, part: &str, told: impl FnOnce(&Tree, &str) -> String) -> String {
        let wt = self.w.wt();
        let head = self.w.head(&wt);
        let note = item_note(&self.w.t(), &self.pick.name, part);
        told(&Tree { wt: &wt, branch: self.branch, head: &head }, &note)
    }
}

impl Build for OneItem<'_> {
    fn say(&mut self, line: &str) {
        self.w.say(line);
    }

    fn read(&mut self, path: &str) -> String {
        self.w.read(path)
    }

    fn plan_file(&mut self) -> String {
        self.w.plan_file(&slug_of(&self.pick.title))
    }

    fn session(&mut self, task: &str, label: &str, ask: &Ask) -> End {
        self.w.session(task, label, &self.pick.size, ask)
    }

    fn size(&self) -> String {
        self.pick.size.clone()
    }

    fn plan_task(&mut self, file: &str, wrong: &str) -> String {
        let (prompt, item) = (self.w.plan_prompt(), self.pick.title.clone());
        self.task("", |tree, note| plan_prompt(&prompt, tree, file, wrong, &item, note))
    }

    fn build_task(&mut self, plan: &str) -> String {
        let (prompt, item) = (self.w.prompt(), self.pick.title.clone());
        let part = self.w.part_path(&item);
        let task = self.task(&part, |tree, note| build_prompt(&prompt, tree, &item, note));
        if plan.is_empty() { task } else { task + &plan_note(plan, "PARKED ") }
    }

    /// A retry or a second build starts in a worktree of its own
    fn fresh(&mut self, first: bool) -> bool {
        if first {
            return true;
        }
        self.w.drop_tree(self.branch);
        self.w.fresh_tree(self.branch)
    }

    fn review_file(&mut self) -> String {
        self.w.plan_file(&format!("{}-review", slug_of(&self.pick.title)))
    }

    fn review_task(&mut self, file: &str, sha: &str) -> String {
        let (prompt, item) = (self.w.review_prompt(), self.pick.title.clone());
        self.task("", |tree, note| review_prompt(&prompt, tree.wt, sha, file, &format!("{item}{note}"), false))
    }

    fn review_on(&mut self) -> String {
        self.w.review_on(&self.pick.size)
    }

    /// The board's In flight says planning, then building
    fn stage(&mut self, note: &str) {
        self.w.flight(&["build", "--note", note]);
    }
}

/// The build's own words in its result line: what follows its first word
fn said(result: &str) -> &str {
    result.split_once(' ').map_or(result, |(_, words)| words)
}

/// One item, from a fresh worktree to landed or parked
pub fn build_item(w: &mut dyn ToolsWorld, pick: &Pick) -> Built {
    let item = pick.title.as_str();
    let branch = free_branch(item, &mut |branch| w.branch_exists(branch));
    let no_tree = format!("stopping: no worktree at {} for {branch} (see queue.log)", w.wt());
    w.drop_part(item); // a new text left by a build cut short is no part of this one
    if !w.fresh_tree(&branch) {
        w.say(&no_tree);
        return Built::Stopping;
    }
    w.flight(&["build", "--item", item, "--branch", &branch, "--by", "runner"]);
    w.say(&format!("start: {item}"));
    w.turn(item);
    let Some(end) = plan_and_build(&mut OneItem { w: &mut *w, pick, branch: &branch }) else {
        w.say(&no_tree);
        return Built::Stopping;
    };
    if end.result.starts_with("READY") {
        w.hold_while(); // a ticket session waits for the Mac: no check starts
        w.land(item, &branch);
    } else if !end.result.is_empty() {
        w.park_item(item, &branch, &format!("the build session says: {}", said(&end.result)));
    } else if end.stopped {
        w.drop_tree(&branch); // its stop came while paused: nothing kept, built afresh
        w.flight(&["clear"]);
        return Built::Again;
    } else if end.limited || end.offline || end.login || end.credit {
        w.say(&if end.limited {
            format!("  the account's usage limit: the same item {}", end.limit_wait.again)
        } else if end.login {
            "  the login failed: the same item again once it works".to_string() // no nap: the login wait holds the start
        } else {
            "  the network or the API is down: the same item again in 30 min".to_string()
        });
        w.drop_tree(&branch); // nothing kept: built afresh
        w.flight(&["clear"]);
        nap(w, if end.limited { end.limit_wait.seconds } else if end.login { 0 } else { AGAIN_WAIT });
        return Built::Again;
    } else {
        w.park_item(item, &branch, "the build session did not finish (no result line)");
    }
    Built::Built
}

/// The loop until its stop, or an item that does not move
pub fn tools_loop(w: &mut dyn ToolsWorld) -> LoopEnd {
    let mut built = Tries::default();
    let mut lock = LockGate::default();
    let mut heard = String::new();
    let code = w.code();
    w.say("started: the queue folder, one item at a time");
    loop {
        w.settle_live(); // first: stopped, this runner settles it no more
        if w.came() {
            return stopped(w, "stopped (STOP-tools file)");
        }
        let vip = w.vip_item(); // a VIP mark: past the usage gate (your Pause still holds it)
        let agy = w.agy_on(); // an Antigravity build spends none of the week
        vip_past_gate(w, vip.as_ref().map(|vip| vip.title.as_str()), agy);
        if !agy && vip.is_none() && !w.gate() {
            gate_wait(w);
            continue;
        }
        if !lock.take(w) {
            lock.wait(w); // another Mac builds: its queue changes too
            continue;
        }
        take_old_inbox(w); // before the groom, which then looks at what came
        let added = w.new_items();
        w.groom(&added); // an item added: the groom looks at the queue
        let pick = if vip.is_some() { vip.clone() } else { w.first_item() };
        heard = unread_said(w, &heard);
        let Some(pick) = pick else {
            let words = if heard.is_empty() { "the tools' queue is empty: waiting for an item" } else { "the tools' queue holds no item it can read: waiting for one" };
            if idle_wait(w, words, &code) {
                return LoopEnd::Stopped; // the restart is asked
            }
            continue;
        };
        w.set_idle(false);
        if vip.is_none() && built.stuck(&pick.text) {
            w.say(&format!("no progress on \"{}\" twice: stopping", pick.title)); // by its text: an item built in parts moves
            return LoopEnd::Stopping;
        }
        if pause_here(w, &pick.title) {
            built.again(); // its "pause here": it waits there, a look is no build try
            continue;
        }
        if !w.ready() {
            continue; // paused, or the health check red: its stop ends it
        }
        if w.vip_item().map(|now| now.name) != vip.as_ref().map(|vip| vip.name.clone()) {
            continue; // a mark came (or went) during the wait: pick again, VIPs first
        }
        let done = build_item(w, &pick);
        if vip.is_some() && done == Built::Built {
            w.vip_done(&pick.name); // cut off or no worktree: the mark stays
        }
        if done == Built::Stopping {
            return LoopEnd::Stopping;
        }
        if done == Built::Again {
            built.again();
        }
        nap(w, BETWEEN);
        if new_code(w, &code) {
            return LoopEnd::Stopped; // between two items
        }
    }
}
