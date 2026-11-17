//! One subtask row: a subtask in one repo, its steps 7–11 and Merged (ticket-workflow) from facts: the branch exists,
//! WORK.md's boxes, a draft folder, the PRs and their CI and reviews; its state in a few words, and what is next.
use std::path::{Path, PathBuf};

use crate::ci::{pr_status, with_number, Ci};
use crate::facts::{Check, Facts, GhPr, PrSay, Review};
use crate::linked::Deploy;
use crate::model::{Step, StepState, Tone};
use crate::words::{Words, STEPS};
use crate::work::{Blocker, Bullet, TodoBlock, Work};

mod prs;
use prs::{Branches, Prs};

/// A subtask's row in one repo of several: `id` is its key, or key@repo for the rows after the first.
pub struct Part {
    pub id: String,
    pub name: String,
    pub home: bool,
}

/// What a subtask row is read from. `todo` is the row's own Todo block (none: the key's own in WORK.md).
pub struct Job {
    pub key: String,
    pub title: String,
    pub place: String,
    pub repo: Option<PathBuf>,
    pub current: bool,
    pub active: bool,
    pub todo: Option<TodoBlock>,
    pub part: Option<Part>,
    /// Its Jira export says closed (Closed, Done, Resolved, Won't do).
    pub closed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pr {
    pub number: u64,
    pub url: String,
    pub state: String,
    pub title: String,
    pub follow: bool,
    pub ci: String,
    pub ci_state: String,
    pub ci_failed: Vec<String>,
    pub ci_optional: usize,
    pub branch: String,
    pub base: String,
    pub status: String,
    pub tone: Tone,
    pub todo: String,
    pub approvals: u32,
    pub changes: u32,
    pub comments: u32,
    pub threads: u32,
    pub said: Vec<PrSay>,
    pub head: String,
    pub checks: Vec<Check>,
    pub deploy: Option<Deploy>,
}

/// The PR a row shows: its number, page and state.
#[derive(Clone, Debug, PartialEq)]
pub struct PrLink {
    pub number: u64,
    pub url: String,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Subtask {
    pub id: String,
    pub part: String,
    pub key: String,
    pub title: String,
    pub place: String,
    pub repo: Option<PathBuf>,
    pub current: bool,
    pub active: bool,
    pub group: String,
    pub tone: Tone,
    pub state: String,
    pub brief: String,
    pub steps: Vec<Step>,
    pub done: usize,
    pub now: usize,
    pub pr: Option<PrLink>,
    pub prs: Vec<Pr>,
    pub branch: String,
    pub has_branch: bool,
    pub base: String,
    pub drafted: bool,
    pub waits: String,
    pub next: String,
    pub blocker: String,
    pub version: String,
    /// The AC items of its Todo block, one per AC number: the number, its box, its line.
    pub acs: Vec<(u32, Option<bool>, String)>,
}

/// What a todo line is about: verify, hand, tests, else code.
/// (`full reactor|reactor|\bverify|BUILD SUCCESS|checkstyle`, then `\bstage\b|\bstaged\b|hand over|PR text|\bpush\b|
/// \bcommit\b`, then `\btests?\b|\bAC \d|IT helper|undo check`, all with no case.)
pub fn kind(text: &str) -> &'static str {
    let t = text.to_lowercase();
    let after_ac = t.match_indices("ac ").any(|(at, _)| {
        !t[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
            && t[at + 3..].starts_with(|c: char| c.is_ascii_digit())
    });
    if t.contains("reactor")
        || Words::has_word(&t, "verify", false)
        || t.contains("build success")
        || t.contains("checkstyle")
    {
        "verify"
    } else if Words::has_word(&t, "stage", true)
        || Words::has_word(&t, "staged", true)
        || t.contains("hand over")
        || t.contains("pr text")
        || Words::has_word(&t, "push", true)
        || Words::has_word(&t, "commit", true)
    {
        "hand"
    } else if Words::has_word(&t, "test", true)
        || Words::has_word(&t, "tests", true)
        || after_ac
        || t.contains("it helper")
        || t.contains("undo check")
    {
        "tests"
    } else {
        "code"
    }
}

/// What a subtask waits on, from its own Todo block: a PR to merge, a version to be released.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waits {
    pub pr: String,
    pub version: String,
    pub text: String,
}

impl Waits {
    /// What the row waits for: the PR when there is one, else the version.
    fn on(&self) -> &str {
        if self.pr.is_empty() {
            &self.version
        } else {
            &self.pr
        }
    }
}

/// `only after ((?:[\w.-]+ )?#\d+) merges`: "platform #358" is a PR in another repo.
fn merge_wait(text: &str) -> Option<String> {
    const LEAD: &str = "only after ";
    for (at, _) in text.match_indices(LEAD) {
        let rest = &text[at + LEAD.len()..];
        let name = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')))
            .unwrap_or(rest.len());
        let named = (name > 0 && rest[name..].starts_with(' ')).then_some(name + 1);
        for skip in named.into_iter().chain([0]) {
            let Some(digits) = rest[skip..].strip_prefix('#') else {
                continue;
            };
            let n = digits.chars().take_while(char::is_ascii_digit).count();
            if n > 0 && digits[n..].starts_with(" merges") {
                return Some(rest[..skip + 1 + n].to_string());
            }
        }
    }
    None
}

/// `\d+\.\d+\.\d+` at the start of `s`: the version.
fn version_at(s: &str) -> Option<String> {
    let mut len = 0;
    for part in 0..3 {
        if part > 0 {
            if !s[len..].starts_with('.') {
                return None;
            }
            len += 1;
        }
        let n = s[len..].chars().take_while(char::is_ascii_digit).count();
        if n == 0 {
            return None;
        }
        len += n;
    }
    Some(s[..len].to_string())
}

/// `→\s*`?(\d+\.\d+\.\d+)`?\s+once released`, else `needs\s+`?(\d+\.\d+\.\d+)`.
fn version_wait(text: &str) -> Option<String> {
    for (at, _) in text.match_indices('→') {
        let rest = text[at + '→'.len_utf8()..].trim_start();
        let rest = rest.strip_prefix('`').unwrap_or(rest);
        if let Some(version) = version_at(rest) {
            let tail = &rest[version.len()..];
            let tail = tail.strip_prefix('`').unwrap_or(tail);
            let after = tail.trim_start();
            if after.len() < tail.len() && after.starts_with("once released") {
                return Some(version);
            }
        }
    }
    text.match_indices("needs").find_map(|(at, word)| {
        let rest = &text[at + word.len()..];
        let spaced = rest.trim_start();
        if spaced.len() == rest.len() {
            return None;
        }
        version_at(spaced.strip_prefix('`').unwrap_or(spaced))
    })
}

pub fn waits_for(todo: &TodoBlock) -> Waits {
    let pr = merge_wait(&todo.text).unwrap_or_default();
    let version = version_wait(&todo.text).unwrap_or_default();
    let mut parts = Vec::new();
    if !pr.is_empty() {
        parts.push(format!("{pr} to merge"));
    }
    if !version.is_empty() {
        parts.push(format!("the {version} release"));
    }
    Waits {
        pr,
        version,
        text: parts.join(", then "),
    }
}

/// `(full (?:reactor run|build) green[^:]*:\s*\d+ tests)`: the run's own words.
fn full_run(notes: &str) -> Option<&str> {
    notes.match_indices("full ").find_map(|(at, _)| {
        let rest = &notes[at + 5..];
        let after = rest
            .strip_prefix("reactor run")
            .or_else(|| rest.strip_prefix("build"))?
            .strip_prefix(" green")?;
        let (_, tail) = after.split_once(':')?;
        let numbers = tail.trim_start();
        let n = numbers.chars().take_while(char::is_ascii_digit).count();
        (n > 0 && numbers[n..].starts_with(" tests"))
            .then(|| &notes[at..notes.len() - numbers.len() + n + " tests".len()])
    })
}

/// What the notes say about the tests: the full run's count, else the module tests' line.
pub fn tests_fact(notes: &str) -> String {
    if let Some(found) = full_run(notes) {
        return Words::plain(found);
    }
    notes
        .find("module tests green:")
        .map(|at| Words::plain(notes[at..].split('\n').next().unwrap_or_default()))
        .map_or(String::new(), |line| line.chars().take(60).collect())
}

/// The PR WORK.md's stack names for `branch`: `#(\d+)\s+`?<branch>`?`.
pub fn stack_pr(work: Option<&Work>, branch: &str) -> String {
    let text = work.map_or("", |w| w.stack.as_str());
    for (at, _) in text.match_indices('#') {
        let rest = &text[at + 1..];
        let n = rest.chars().take_while(char::is_ascii_digit).count();
        let after = &rest[n..];
        let spaced = after.trim_start();
        let named = spaced
            .strip_prefix('`')
            .unwrap_or(spaced)
            .starts_with(branch);
        if n > 0 && spaced.len() < after.len() && named {
            return format!("#{}", &rest[..n]);
        }
    }
    String::new()
}

/// A title without its leading `[ABC-12]` tag: `^\[[A-Z]+-\d+\]\s*`.
fn without_key_tag(title: &str) -> &str {
    let Some(inner) = title.strip_prefix('[') else {
        return title;
    };
    let letters = inner.chars().take_while(char::is_ascii_uppercase).count();
    let after = &inner[letters..];
    let digits = after
        .strip_prefix('-')
        .map_or(0, |d| d.chars().take_while(char::is_ascii_digit).count());
    match after.get(1 + digits..) {
        Some(rest) if letters > 0 && digits > 0 && rest.starts_with(']') => rest[1..].trim_start(),
        _ => title,
    }
}

const BRANCH: usize = 0;
const CODE: usize = 1;
const TESTS: usize = 2;
const VERIFY: usize = 3;
const HAND_OVER: usize = 4;
const MERGED: usize = 5;

/// `^\**Drafted` on any line.
fn drafted_in(text: &str) -> bool {
    text.lines()
        .any(|line| line.trim_start_matches('*').starts_with("Drafted"))
}

/// `^see (the )?blocker` with no case.
fn sees_blocker(next: &str) -> bool {
    let t = next.to_lowercase();
    t.starts_with("see blocker") || t.starts_with("see the blocker")
}

/// `\bPlan:\s*(.+)`: what a blocker's plan says.
fn plan_of(blocker: &str) -> Option<&str> {
    blocker.match_indices("Plan:").find_map(|(at, _)| {
        let word = !blocker[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        let line = blocker[at + 5..].trim_start().split('\n').next()?;
        (word && !line.is_empty()).then_some(line)
    })
}

impl Subtask {
    /// The row of `job`: its branches, PRs, CI and reviews asked of `facts`, its steps and its next move.
    pub fn read(
        facts: &dyn Facts,
        job: &Job,
        work: Option<&Work>,
        folder: &Path,
        head: &str,
    ) -> Subtask {
        let branches = Branches::read(facts, job.repo.as_deref(), &job.key);
        let at = job.repo.as_deref().unwrap_or(Path::new(""));
        let prs = Prs::read(facts, at, &branches.found, &branches.branch);
        let pr_list = prs.list(facts);
        let row = Row::new(facts, job, work, folder, head, &branches, &prs);
        let steps = row.steps();
        let (group, tone, state, brief) = row.words(&steps);
        Subtask {
            id: job.part.as_ref().map_or(&job.key, |p| &p.id).clone(),
            part: job.part.as_ref().map_or(String::new(), |p| p.name.clone()),
            key: job.key.clone(),
            title: job.title.clone(),
            place: job.place.clone(),
            repo: job.repo.clone(),
            current: job.current,
            active: row.active,
            group,
            tone,
            state,
            brief,
            done: steps.iter().filter(|s| s.state == StepState::Done).count(),
            now: steps.iter().filter(|s| s.state == StepState::Now).count(),
            steps,
            pr: row.live.or(prs.own).map(|p| PrLink {
                number: p.number,
                url: p.url.clone(),
                state: p.state.clone(),
            }),
            prs: pr_list,
            branch: branches.branch.clone(),
            has_branch: branches.has_branch,
            base: row.todo.base.clone(),
            drafted: row.drafted,
            waits: if row.waiting {
                row.waits.text.clone()
            } else {
                String::new()
            },
            next: row.next(),
            blocker: row.blocker(),
            version: row.waits.version.clone(),
            acs: row.ac_list(),
        }
    }
}

impl Job {
    /// Its own Todo block, else the key's in WORK.md.
    fn todo(&self, work: Option<&Work>) -> TodoBlock {
        match &self.todo {
            None => work
                .and_then(|w| w.todo.get(&self.key))
                .cloned()
                .unwrap_or_default(),
            Some(own) => own.clone(),
        }
    }

    /// The row of the repo that holds the key's own notes.
    fn home(&self) -> bool {
        self.part.as_ref().is_none_or(|p| p.home)
    }

    /// WORK.md's progress notes of the key: the home row's only.
    fn progress<'a>(&self, work: Option<&'a Work>) -> &'a str {
        if !self.home() {
            return "";
        }
        work.and_then(|w| w.progress.get(&self.key))
            .map_or("", String::as_str)
    }
}

impl Pr {
    fn of(p: &GhPr, rv: Review, ci: Option<Ci>, deploy: Option<Deploy>, follow: bool) -> Pr {
        let (word, tone, todo_line) = pr_status(&p.state, ci.as_ref(), &rv);
        Pr {
            number: p.number,
            url: p.url.clone(),
            state: p.state.clone(),
            title: Words::plain(without_key_tag(&p.title)),
            follow,
            ci: ci.as_ref().map_or(String::new(), |c| c.text.clone()),
            ci_state: ci.as_ref().map_or("", |c| c.state.word()).into(),
            ci_failed: ci.as_ref().map_or_else(Vec::new, |c| c.failed.clone()),
            ci_optional: ci.as_ref().map_or(0, |c| c.optional),
            branch: p.head.clone(),
            base: p.base.clone(),
            status: word,
            tone,
            todo: if todo_line.is_empty() {
                String::new()
            } else {
                with_number(&todo_line, p.number)
            },
            approvals: rv.approvals,
            changes: rv.changes,
            comments: rv.comments,
            threads: rv.threads,
            said: rv.said,
            head: rv.head,
            checks: rv.checks,
            deploy,
        }
    }
}

/// What a row's steps and words are read from.
struct Row<'a> {
    job: &'a Job,
    work: Option<&'a Work>,
    todo: TodoBlock,
    items: Vec<Bullet>,
    acs: Vec<Bullet>,
    notes: String,
    branches: &'a Branches,
    prs: &'a Prs<'a>,
    live: Option<&'a GhPr>,
    closed: bool,
    active: bool,
    drafted: bool,
    waiting: bool,
    waits: Waits,
    blocker_of: Option<&'a Blocker>,
}

impl<'a> Row<'a> {
    fn new(
        facts: &dyn Facts,
        job: &'a Job,
        work: Option<&'a Work>,
        folder: &Path,
        head: &str,
        branches: &'a Branches,
        prs: &'a Prs<'a>,
    ) -> Row<'a> {
        let key = job.key.as_str();
        let home = job.home();
        let todo = job.todo(work);
        let is_ac = |i: &Bullet| {
            i.text
                .strip_prefix("AC ")
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        };
        let (acs, items): (Vec<Bullet>, Vec<Bullet>) = todo.items.iter().cloned().partition(is_ac);
        let notes = format!("{}\n{}", job.progress(work), todo.text);
        // Closed in Jira with no PR of its own open: finished, every step done, whatever made it so (a bug fixed under
        // other tickets' PRs: ABC-4655, the board said 0/6)
        let closed = job.closed && !prs.merged() && !prs.main_open() && prs.follows.is_empty();
        let active = job.active && !closed && (!prs.merged() || !prs.follows.is_empty());
        let drafted = (home && facts.list(&folder.join(format!("draft-{key}"))).is_some())
            || drafted_in(&todo.text);
        let waits = waits_for(&todo);
        let blocker_of = work
            .and_then(|w| w.blocker.as_ref())
            .filter(|b| home && b.keys.iter().any(|k| k == key));
        let waiting =
            prs.own.is_none() && (blocker_of.is_some() || (drafted && !waits.text.is_empty()));
        Row {
            job,
            work,
            todo,
            items,
            acs,
            notes,
            branches,
            prs,
            live: prs.live(head),
            closed,
            active,
            drafted,
            waiting,
            waits,
            blocker_of,
        }
    }

    fn base(&self) -> &str {
        let own = self.prs.own.map_or("", |p| p.base.as_str());
        if own.is_empty() {
            &self.todo.base
        } else {
            own
        }
    }

    fn steps(&self) -> Vec<Step> {
        let (states, said) = (self.states(), self.said());
        STEPS
            .iter()
            .enumerate()
            .map(|(i, name)| Step {
                name: (*name).into(),
                state: states[i],
                fact: if states[i] != StepState::Todo || i == BRANCH || i == MERGED {
                    said[i].clone()
                } else {
                    String::new()
                },
            })
            .collect()
    }

    fn states(&self) -> [StepState; 6] {
        let pr = self.prs.own;
        let (drafted, merged) = (self.drafted, self.prs.merged());
        let by = |k: &str| {
            self.items
                .iter()
                .filter(move |i| kind(&i.full) == k)
                .collect::<Vec<_>>()
        };
        let ticked = |xs: &[&Bullet]| !xs.is_empty() && xs.iter().all(|i| i.boxed == Some(true));
        let mut st = [StepState::Todo; 6];
        let yes = |b: bool| if b { StepState::Done } else { StepState::Todo };
        st[BRANCH] = yes(self.branches.has_branch || pr.is_some());
        st[CODE] = yes(pr.is_some() || drafted || ticked(&by("code")));
        st[TESTS] = yes(pr.is_some()
            || drafted
            || ticked(&by("tests"))
            || (by("tests").is_empty()
                && st[CODE] == StepState::Done
                && st[BRANCH] == StepState::Done));
        st[VERIFY] = yes(pr.is_some() || ticked(&by("verify")));
        st[HAND_OVER] = self.prs.hand_over();
        st[MERGED] = yes(merged);
        if merged || self.closed {
            st = [StepState::Done; 6];
        }
        if self.active && pr.is_none() && !self.waiting {
            if let Some(first) = st.iter().position(|s| *s == StepState::Todo) {
                st[first] = StepState::Now;
            }
        }
        st
    }

    fn said(&self) -> [String; 6] {
        let mut said: [String; 6] = Default::default();
        said[BRANCH] = self.branch_said();
        said[CODE] = self.code_said();
        said[TESTS] = tests_fact(&self.notes);
        if self.notes.contains("full reactor run green") || self.notes.contains("full build green")
        {
            said[VERIFY] = "full build passed".into();
        }
        if let Some(p) = self.prs.own {
            let ci = self
                .prs
                .main_ci
                .as_ref()
                .map_or(String::new(), |c| format!(" · CI {}", c.state.word()));
            said[HAND_OVER] = format!("PR #{} into {}{ci}", p.number, p.base);
        }
        said[MERGED] = self.merged_said();
        said
    }

    fn branch_said(&self) -> String {
        let (branch, base) = (&self.branches.branch, self.base());
        if self.branches.has_branch || self.prs.own.is_some() {
            if base.is_empty() {
                branch.clone()
            } else {
                format!("{branch} from {base}")
            }
        } else if self.drafted {
            format!("no branch yet, draft in draft-{}/", self.job.key)
        } else if self.closed {
            "no branch".into()
        } else {
            "no branch yet".into()
        }
    }

    fn code_said(&self) -> String {
        let job = self.job;
        if let (Some(r), false) = (job.repo.as_deref(), job.place.is_empty()) {
            format!("in {}", Words::basename(r))
        } else if self.drafted && self.prs.own.is_none() {
            format!("drafted in draft-{}/", job.key)
        } else if !self.items.is_empty() {
            let done = self.items.iter().filter(|i| i.boxed == Some(true)).count();
            format!("{done} of {} todo items done", self.items.len())
        } else {
            String::new()
        }
    }

    fn merged_said(&self) -> String {
        let base = self.base();
        match self.prs.own {
            Some(p) if self.prs.merged() => {
                let day: String = p.merged_at.chars().take(10).collect();
                format!("#{} merged {day}{}", p.number, self.prs.follow_note())
            }
            _ if self.closed => "closed in Jira".into(),
            _ if !base.is_empty() && base != "main" => match stack_pr(self.work, base) {
                s if !s.is_empty() => format!("after {s} merges"),
                _ => format!("after {base} merges"),
            },
            _ => String::new(),
        }
    }

    /// "PR #n", or "PR #a, #b" when follow-ups are open and its own PR is not; "" with no live PR.
    fn label(&self) -> String {
        self.live.map_or(String::new(), |l| {
            if !self.prs.follows.is_empty() && !self.prs.main_open() {
                format!("PR {}", self.prs.nums())
            } else {
                format!("PR #{}", l.number)
            }
        })
    }

    /// What is true now, not a step's name made a verb: "branching" and "handing over" read as something
    /// running (the maintainer, 2026-10-09: "those states are unclear, either name them better, or add a legend").
    fn doing(&self, steps: &[Step]) -> &'static str {
        match steps.iter().position(|s| s.state == StepState::Now) {
            Some(BRANCH) if self.drafted => "drafted",
            Some(BRANCH) => "no branch",
            Some(CODE) => "coding",
            Some(TESTS) => "testing",
            Some(VERIFY) => "verifying",
            Some(HAND_OVER) => "ready for PR",
            _ => "working",
        }
    }

    /// The row's group, tone, state words and brief.
    fn words(&self, steps: &[Step]) -> (String, Tone, String, String) {
        let prs = self.prs;
        let waits_on = self.waits.on();
        let label = self.label();
        let s = |group: &str, tone: Tone, words: &str, brief: &str| {
            (
                group.to_string(),
                tone,
                words.to_string(),
                brief.to_string(),
            )
        };
        if let Some((word, tone, _)) = &prs.main_status {
            s(tone.group(), *tone, &format!("{word} · {label}"), word)
        } else if prs.merged() && !prs.follows.is_empty() {
            s(
                "waiting",
                Tone::Amber,
                &format!("follow-ups · {label}"),
                "follow-ups open",
            )
        } else if let (true, Some(p)) = (prs.merged(), prs.own) {
            s(
                "merged",
                Tone::Green,
                &format!("merged · PR #{}", p.number),
                "merged",
            )
        } else if self.closed {
            s("merged", Tone::Green, "closed in Jira", "closed")
        } else if let Some(b) = self.blocker_of {
            let why = b.why.get(&self.job.key).map_or("", String::as_str);
            s(
                "blocked",
                Tone::Amber,
                &format!("blocked · {why}"),
                "blocked",
            )
        } else if self.waiting {
            let lead = if self.drafted {
                "drafted · waits for "
            } else {
                "waits for "
            };
            s(
                "waiting",
                Tone::Amber,
                &format!("{lead}{waits_on}"),
                &format!("waits for {waits_on}"),
            )
        } else if self.active {
            let words = self.doing(steps);
            s("running", Tone::Blue, words, words)
        } else {
            s("to do", Tone::Dim, "to do", "")
        }
    }

    fn next(&self) -> String {
        let prs = self.prs;
        let mut next = String::new();
        if let (Some(p), Some((_, _, todo_line))) = (prs.own, &prs.main_status) {
            next = with_number(todo_line, p.number);
        } else if let Some(w) = prs.worst() {
            next = with_number(&w.status.2, w.pr.number);
        } else if !prs.merged() && !self.closed {
            next = self
                .items
                .iter()
                .chain(&self.acs)
                .find(|i| i.boxed != Some(true))
                .map_or(String::new(), |i| Words::first_clause(&i.text));
        }
        if self.blocker_of.is_some() && (next.is_empty() || sees_blocker(&next)) {
            // "see Blocker" says nothing on its own: the blocker's plan, else its first sentence
            let blocker = self.blocker();
            next = Words::first_clause(plan_of(&blocker).unwrap_or(&blocker));
        }
        next
    }

    fn blocker(&self) -> String {
        self.blocker_of
            .and_then(|b| b.said.get(&self.job.key))
            .cloned()
            .unwrap_or_default()
    }

    /// The AC items of its Todo block, one per AC number: the number, its box, its line.
    fn ac_list(&self) -> Vec<(u32, Option<bool>, String)> {
        self.acs
            .iter()
            .flat_map(|a| {
                Work::ac_numbers(&a.text)
                    .into_iter()
                    .map(|n| (n, a.boxed, a.full.clone()))
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/subtask.rs"]
mod tests;
