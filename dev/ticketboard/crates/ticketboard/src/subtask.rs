use std::path::{Path, PathBuf};

use crate::ci::Ci;
use crate::facts::{Check, Facts, GhPr, PrSay, Review};
use crate::linked::Deploy;
use crate::model::{Group, Step, StepState, Tone};
use crate::status::PrStatus;
use crate::words::{Words, STEPS};
use crate::work::{Blocker, Bullet, TodoBlock, Work};

mod prs;
use prs::{Branches, Prs};

pub struct Part {
    pub id: String,
    pub name: String,
    pub home: bool,
}

pub struct Job {
    pub key: String,
    pub title: String,
    pub place: String,
    pub repo: Option<PathBuf>,
    pub current: bool,
    pub active: bool,
    pub todo: Option<TodoBlock>,
    pub part: Option<Part>,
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
    pub standing: PrStatus,
    pub approvals: u32,
    pub changes: u32,
    pub comments: u32,
    pub threads: u32,
    pub said: Vec<PrSay>,
    pub head: String,
    pub checks: Vec<Check>,
    pub deploy: Option<Deploy>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PrLink {
    pub number: u64,
    pub url: String,
    pub state: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BranchState {
    pub has_branch: bool,
    pub drafted: bool,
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
    pub group: Group,
    pub tone: Tone,
    pub state: String,
    pub brief: String,
    pub steps: Vec<Step>,
    pub done: usize,
    pub now: usize,
    pub pr: Option<PrLink>,
    pub prs: Vec<Pr>,
    pub branch: String,
    pub branch_state: BranchState,
    pub base: String,
    pub waits: String,
    pub next: String,
    pub blocker: String,
    pub version: String,
    pub acs: Vec<(u32, Option<bool>, String)>,
}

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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waits {
    pub pr: String,
    pub version: String,
    pub text: String,
}

impl Waits {
    fn on(&self) -> &str {
        if self.pr.is_empty() {
            &self.version
        } else {
            &self.pr
        }
    }
}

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

pub fn tests_fact(notes: &str) -> String {
    if let Some(found) = full_run(notes) {
        return Words::plain(found);
    }
    notes
        .find("module tests green:")
        .map(|at| Words::plain(notes[at..].split('\n').next().unwrap_or_default()))
        .map_or(String::new(), |line| line.chars().take(60).collect())
}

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

fn drafted_in(text: &str) -> bool {
    text.lines()
        .any(|line| line.trim_start_matches('*').starts_with("Drafted"))
}

fn sees_blocker(next: &str) -> bool {
    let t = next.to_lowercase();
    t.starts_with("see blocker") || t.starts_with("see the blocker")
}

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
        let (group, state, brief) = row.words(&steps);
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
            tone: group.tone(),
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
            branch_state: BranchState {
                has_branch: branches.has_branch,
                drafted: row.drafted,
            },
            base: row.todo.base.clone(),
            waits: if row.state.waiting {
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
    fn todo(&self, work: Option<&Work>) -> TodoBlock {
        match &self.todo {
            None => work
                .and_then(|w| w.todo_blocks.get(&self.key)?.first())
                .cloned()
                .unwrap_or_default(),
            Some(own) => own.clone(),
        }
    }

    fn home(&self) -> bool {
        self.part.as_ref().is_none_or(|p| p.home)
    }

    fn progress<'a>(&self, work: Option<&'a Work>) -> &'a str {
        if !self.home() {
            return "";
        }
        work.and_then(|w| w.progress.get(&self.key))
            .map_or("", String::as_str)
    }
}

impl Pr {
    fn of(p: &GhPr, rv: Review, ci: Option<&Ci>, deploy: Option<Deploy>, follow: bool) -> Pr {
        let standing = PrStatus::of(&p.state, ci, &rv);
        Pr {
            number: p.number,
            url: p.url.clone(),
            state: p.state.clone(),
            title: Words::plain(without_key_tag(&p.title)),
            follow,
            ci: ci.map_or(String::new(), |c| c.text.clone()),
            ci_state: ci.map_or("", |c| c.state.word()).into(),
            ci_failed: ci.map_or_else(Vec::new, |c| c.failed.clone()),
            ci_optional: ci.map_or(0, |c| c.optional),
            branch: p.head.clone(),
            base: p.base.clone(),
            status: standing.word(),
            standing,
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

struct RowState {
    closed: bool,
    waiting: bool,
}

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
    state: RowState,
    active: bool,
    drafted: bool,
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
            state: RowState { closed, waiting },
            active,
            drafted,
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
        if merged || self.state.closed {
            st = [StepState::Done; 6];
        }
        if self.active && pr.is_none() && !self.state.waiting {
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
        } else if self.state.closed {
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
            _ if self.state.closed => "closed in Jira".into(),
            _ if !base.is_empty() && base != "main" => match stack_pr(self.work, base) {
                s if !s.is_empty() => format!("after {s} merges"),
                _ => format!("after {base} merges"),
            },
            _ => String::new(),
        }
    }

    fn label(&self) -> String {
        self.live.map_or(String::new(), |l| {
            if !self.prs.follows.is_empty() && !self.prs.main_open() {
                format!("PR {}", self.prs.nums())
            } else {
                format!("PR #{}", l.number)
            }
        })
    }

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

    fn words(&self, steps: &[Step]) -> (Group, String, String) {
        let prs = self.prs;
        let waits_on = self.waits.on();
        let label = self.label();
        let s =
            |group: Group, words: &str, brief: &str| (group, words.to_string(), brief.to_string());
        if let Some(status) = &prs.main_standing {
            let word = status.word();
            s(status.tone().group(), &format!("{word} · {label}"), &word)
        } else if prs.merged() && !prs.follows.is_empty() {
            s(
                Group::Waiting,
                &format!("follow-ups · {label}"),
                "follow-ups open",
            )
        } else if let (true, Some(p)) = (prs.merged(), prs.own) {
            s(
                Group::Merged,
                &format!("merged · PR #{}", p.number),
                "merged",
            )
        } else if self.state.closed {
            s(Group::Merged, "closed in Jira", "closed")
        } else if let Some(b) = self.blocker_of {
            let why = b.why.get(&self.job.key).map_or("", String::as_str);
            s(Group::Blocked, &format!("blocked · {why}"), "blocked")
        } else if self.state.waiting {
            let lead = if self.drafted {
                "drafted · waits for "
            } else {
                "waits for "
            };
            s(
                Group::Waiting,
                &format!("{lead}{waits_on}"),
                &format!("waits for {waits_on}"),
            )
        } else if self.active {
            let words = self.doing(steps);
            s(Group::Running, words, words)
        } else {
            s(Group::ToDo, "to do", "")
        }
    }

    fn next(&self) -> String {
        let prs = self.prs;
        let mut next = String::new();
        if let (Some(p), Some(status)) = (prs.own, &prs.main_standing) {
            next = status.todo(p.number);
        } else if let Some(w) = prs.worst() {
            next = w.standing.todo(w.pr.number);
        } else if !prs.merged() && !self.state.closed {
            next = self
                .items
                .iter()
                .chain(&self.acs)
                .find(|i| i.boxed != Some(true))
                .map_or(String::new(), |i| Words::first_clause(&i.text));
        }
        if self.blocker_of.is_some() && (next.is_empty() || sees_blocker(&next)) {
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
