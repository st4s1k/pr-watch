//! One subtask row: a subtask in one repo, its steps 7–11 and Merged (ticket-workflow) from facts: the branch exists,
//! WORK.md's boxes, a draft folder, the PRs and their CI and reviews; its state in a few words, and what is next.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::ci::{pr_status, severity, with_number, Ci, CiState};
use crate::facts::{Check, Facts, GhPr, PrSay, Review, Run};
use crate::linked::{followed, host_repo, pr_state, Deploy};
use crate::model::{Step, StepState, Tone};
use crate::words::{Words, STEPS};
use crate::work::{Bullet, TodoBlock, Work};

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

/// An open follow-up PR with its CI and word.
struct Follow {
    pr: GhPr,
    ci: Option<Ci>,
    status: (String, Tone, String),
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
        let key = job.key.as_str();
        let home = job.part.as_ref().is_none_or(|p| p.home);
        let todo = match &job.todo {
            None => work
                .and_then(|w| w.todo.get(key))
                .cloned()
                .unwrap_or_default(),
            Some(own) => own.clone(),
        };
        let is_ac = |i: &Bullet| {
            i.text
                .strip_prefix("AC ")
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        };
        let (acs, items): (Vec<Bullet>, Vec<Bullet>) = todo.items.iter().cloned().partition(is_ac);
        let progress = if home {
            work.and_then(|w| w.progress.get(key))
                .map_or("", String::as_str)
        } else {
            ""
        };
        let notes = format!("{progress}\n{}", todo.text);
        let repo = job.repo.as_deref();
        let at = repo.unwrap_or(Path::new(""));
        let names = repo.map_or_else(Vec::new, |r| facts.branches(r));
        // The subtask's branches here: feature/KEY and feature/KEY-<suffix>, or another stem carrying the key. Every PR
        // of each stem, open or merged; a closed one that never merged is left out.
        let ours: Vec<String> = names
            .iter()
            .filter(|n| !Words::key_of(n, &[key.to_string()]).is_empty())
            .cloned()
            .collect();
        let own_stem = format!("feature/{key}");
        let side_stems: BTreeSet<String> = ours
            .iter()
            .map(|n| Words::branch_stem(n, key))
            .filter(|s| *s != own_stem)
            .collect();
        let stems: Vec<String> = std::iter::once(own_stem.clone())
            .chain(side_stems)
            .collect();
        let mut by_number: BTreeMap<u64, GhPr> = BTreeMap::new();
        if repo.is_some() {
            for stem in &stems {
                for p in facts.prs_for(at, stem) {
                    by_number.insert(p.number, p);
                }
            }
        }
        let found: Vec<GhPr> = by_number
            .into_values()
            .filter(|p| p.state == "OPEN" || p.state == "MERGED")
            .collect();
        // Its own branch: a stem that exists or had a PR (feature/KEY first), else the first PR's, else the oldest branch
        let heads: BTreeSet<&str> = ours
            .iter()
            .map(String::as_str)
            .chain(found.iter().map(|p| p.head.as_str()))
            .collect();
        let branch = stems
            .iter()
            .find(|b| heads.contains(b.as_str()))
            .cloned()
            .or_else(|| found.first().map(|p| p.head.clone()))
            .or_else(|| ours.last().cloned())
            .unwrap_or(own_stem);
        let has_branch = names.contains(&branch);
        let pr: Option<&GhPr> = found
            .iter()
            .filter(|p| p.head == branch)
            .max_by_key(|p| (p.state == "OPEN", p.number));
        let merged = pr.is_some_and(|p| p.state == "MERGED");
        let main_open = pr.is_some_and(|p| p.state == "OPEN");
        let others: Vec<&GhPr> = found
            .iter()
            .filter(|p| pr.is_none_or(|main| main.number != p.number))
            .collect();
        let info: BTreeMap<u64, Review> = found
            .iter()
            .filter(|p| p.state == "OPEN")
            .map(|p| (p.number, facts.pr_info(at, p)))
            .collect();
        let follows: Vec<Follow> = others
            .iter()
            .filter(|p| p.state == "OPEN")
            .map(|p| {
                let review = &info[&p.number];
                let ci = Ci::summary(&review.checks, &facts.runs(at, &p.head), Some(*p));
                let status = pr_status("OPEN", ci.as_ref(), review);
                Follow {
                    pr: (*p).clone(),
                    ci,
                    status,
                }
            })
            .collect();
        let worst = follows
            .iter()
            .fold(None::<&Follow>, |worst, f| match worst {
                Some(w) if severity(&f.status.0) >= severity(&w.status.0) => Some(w),
                _ => Some(f),
            });
        let follow = follows.iter().find(|f| f.pr.head == head).or(worst);
        let nums = follows
            .iter()
            .map(|f| format!("#{}", f.pr.number))
            .collect::<Vec<_>>()
            .join(", ");
        // Closed in Jira with no PR of its own open: finished, every step done, whatever made it so (a bug fixed under
        // other tickets' PRs: ABC-4655, the board said 0/6)
        let closed = job.closed && !merged && !main_open && follows.is_empty();
        // The steps and the row's CI are the subtask's own PR's; a follow-up's CI shows only on its own PR line
        let main_ci = pr
            .filter(|_| main_open)
            .and_then(|p| Ci::summary(&info[&p.number].checks, &facts.runs(at, &branch), Some(p)));
        let main_status = pr
            .filter(|_| main_open)
            .map(|p| pr_status("OPEN", main_ci.as_ref(), &info[&p.number]));
        let live: Option<&GhPr> = if main_open { pr } else { follow.map(|f| &f.pr) };
        let mut cis: BTreeMap<u64, Option<Ci>> = follows
            .iter()
            .map(|f| (f.pr.number, f.ci.clone()))
            .collect();
        if let Some(p) = pr.filter(|_| main_open) {
            cis.insert(p.number, main_ci.clone());
        }
        // A merged PR's deploy run (checknews tells it): its repo's push runs on its base, asked once for each, while it
        // is followed
        let now = facts.now_ms();
        let mut pushes: BTreeMap<String, Option<Vec<Run>>> = BTreeMap::new();
        for p in found
            .iter()
            .filter(|p| followed(&p.state, &p.merged_at, now) && !host_repo(&p.url).is_empty())
        {
            let place = format!("{} {}", host_repo(&p.url), p.base);
            pushes
                .entry(place)
                .or_insert_with(|| facts.push_runs(&host_repo(&p.url), &p.base));
        }
        let entry = |p: &GhPr| -> Pr {
            let rv = info.get(&p.number).cloned().unwrap_or_default();
            let ci = cis.get(&p.number).cloned().flatten();
            let runs = if followed(&p.state, &p.merged_at, now) {
                pushes
                    .get(&format!("{} {}", host_repo(&p.url), p.base))
                    .and_then(Option::as_ref)
            } else {
                None
            };
            let deploy = runs
                .map(|runs| pr_state(&p.state, &p.merged_at, runs))
                .filter(|d| d.state != "merged");
            let (word, tone, todo_line) = pr_status(&p.state, ci.as_ref(), &rv);
            Pr {
                number: p.number,
                url: p.url.clone(),
                state: p.state.clone(),
                title: Words::plain(without_key_tag(&p.title)),
                follow: pr.is_none_or(|main| main.number != p.number),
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
        };
        let pr_list: Vec<Pr> = pr
            .into_iter()
            .chain(others.iter().copied())
            .map(entry)
            .collect();
        let active = job.active && !closed && (!merged || follow.is_some());
        let drafted = (home && facts.list(&folder.join(format!("draft-{key}"))).is_some())
            || drafted_in(&todo.text);
        let base = pr.map_or(todo.base.as_str(), |p| p.base.as_str());
        let base = if base.is_empty() {
            todo.base.as_str()
        } else {
            base
        };
        let waits = waits_for(&todo);
        let blocker_of = work
            .and_then(|w| w.blocker.as_ref())
            .filter(|b| home && b.keys.iter().any(|k| k == key));
        let blocked = blocker_of.is_some();

        let by = |k: &str| {
            items
                .iter()
                .filter(move |i| kind(&i.full) == k)
                .collect::<Vec<_>>()
        };
        let ticked = |xs: &[&Bullet]| !xs.is_empty() && xs.iter().all(|i| i.boxed == Some(true));
        let mut st = [StepState::Todo; 6];
        let yes = |b: bool| if b { StepState::Done } else { StepState::Todo };
        st[BRANCH] = yes(has_branch || pr.is_some());
        st[CODE] = yes(pr.is_some() || drafted || ticked(&by("code")));
        st[TESTS] = yes(pr.is_some()
            || drafted
            || ticked(&by("tests"))
            || (by("tests").is_empty()
                && st[CODE] == StepState::Done
                && st[BRANCH] == StepState::Done));
        st[VERIFY] = yes(pr.is_some() || ticked(&by("verify")));
        st[HAND_OVER] = match (pr, main_ci.as_ref().map(|c| c.state)) {
            (None, _) => StepState::Todo,
            (_, Some(CiState::Failed)) => StepState::Failed,
            (_, Some(CiState::Running)) => StepState::Now,
            _ => StepState::Done,
        };
        st[MERGED] = yes(merged);
        if merged || closed {
            st = [StepState::Done; 6];
        }
        let waiting = pr.is_none() && (blocked || (drafted && !waits.text.is_empty()));
        if active && pr.is_none() && !waiting {
            if let Some(first) = st.iter().position(|s| *s == StepState::Todo) {
                st[first] = StepState::Now;
            }
        }
        let done_items = items.iter().filter(|i| i.boxed == Some(true)).count();
        let mut said: [String; 6] = Default::default();
        said[BRANCH] = if has_branch || pr.is_some() {
            if base.is_empty() {
                branch.clone()
            } else {
                format!("{branch} from {base}")
            }
        } else if drafted {
            format!("no branch yet, draft in draft-{key}/")
        } else if closed {
            "no branch".into()
        } else {
            "no branch yet".into()
        };
        said[CODE] = if let (Some(r), false) = (repo, job.place.is_empty()) {
            format!("in {}", Words::basename(r))
        } else if drafted && pr.is_none() {
            format!("drafted in draft-{key}/")
        } else if !items.is_empty() {
            format!("{done_items} of {} todo items done", items.len())
        } else {
            String::new()
        };
        said[TESTS] = tests_fact(&notes);
        if notes.contains("full reactor run green") || notes.contains("full build green") {
            said[VERIFY] = "full build passed".into();
        }
        if let Some(p) = pr {
            let ci = main_ci
                .as_ref()
                .map_or(String::new(), |c| format!(" · CI {}", c.state.word()));
            said[HAND_OVER] = format!("PR #{} into {}{ci}", p.number, p.base);
        }
        said[MERGED] = match pr {
            Some(p) if merged => {
                let day: String = p.merged_at.chars().take(10).collect();
                let more = match follows.len() {
                    0 => String::new(),
                    1 => format!(", follow-up {nums} open"),
                    _ => format!(", follow-ups {nums} open"),
                };
                format!("#{} merged {day}{more}", p.number)
            }
            _ if closed => "closed in Jira".into(),
            _ if !base.is_empty() && base != "main" => match stack_pr(work, base) {
                s if !s.is_empty() => format!("after {s} merges"),
                _ => format!("after {base} merges"),
            },
            _ => String::new(),
        };
        let steps: Vec<Step> = STEPS
            .iter()
            .enumerate()
            .map(|(i, name)| Step {
                name: (*name).into(),
                state: st[i],
                fact: if st[i] != StepState::Todo || i == BRANCH || i == MERGED {
                    said[i].clone()
                } else {
                    String::new()
                },
            })
            .collect();

        let waits_on = if waits.pr.is_empty() {
            &waits.version
        } else {
            &waits.pr
        };
        let prs = live.map_or(String::new(), |l| {
            if !follows.is_empty() && !main_open {
                format!("PR {nums}")
            } else {
                format!("PR #{}", l.number)
            }
        });
        let s = |group: &str, tone: Tone, words: &str, brief: &str| {
            (
                group.to_string(),
                tone,
                words.to_string(),
                brief.to_string(),
            )
        };
        let (group, tone, words, brief) = if let Some((word, tone, _)) = &main_status {
            s(tone.group(), *tone, &format!("{word} · {prs}"), word)
        } else if merged && !follows.is_empty() {
            s(
                "waiting",
                Tone::Amber,
                &format!("follow-ups · {prs}"),
                "follow-ups open",
            )
        } else if let (true, Some(p)) = (merged, pr) {
            s(
                "merged",
                Tone::Green,
                &format!("merged · PR #{}", p.number),
                "merged",
            )
        } else if closed {
            s("merged", Tone::Green, "closed in Jira", "closed")
        } else if let Some(b) = blocker_of {
            let why = b.why.get(key).map_or("", String::as_str);
            s(
                "blocked",
                Tone::Amber,
                &format!("blocked · {why}"),
                "blocked",
            )
        } else if waiting {
            let lead = if drafted {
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
        } else if active {
            // What is true now, not a step's name made a verb: "branching" and "handing over" read as something
            // running (the maintainer, 2026-10-09: "those states are unclear, either name them better, or add a legend")
            let words = match st.iter().position(|s| *s == StepState::Now) {
                Some(BRANCH) if drafted => "drafted",
                Some(BRANCH) => "no branch",
                Some(CODE) => "coding",
                Some(TESTS) => "testing",
                Some(VERIFY) => "verifying",
                Some(HAND_OVER) => "ready for PR",
                _ => "working",
            };
            s("running", Tone::Blue, words, words)
        } else {
            s("to do", Tone::Dim, "to do", "")
        };

        let mut next = String::new();
        if let (Some(p), Some((_, _, todo_line))) = (pr, &main_status) {
            next = with_number(todo_line, p.number);
        } else if let Some(w) = worst {
            next = with_number(&w.status.2, w.pr.number);
        } else if !merged && !closed {
            next = items
                .iter()
                .chain(&acs)
                .find(|i| i.boxed != Some(true))
                .map_or(String::new(), |i| Words::first_clause(&i.text));
        }
        let blocker = blocker_of
            .and_then(|b| b.said.get(key))
            .cloned()
            .unwrap_or_default();
        if blocked && (next.is_empty() || sees_blocker(&next)) {
            // "see Blocker" says nothing on its own: the blocker's plan, else its first sentence
            next = Words::first_clause(plan_of(&blocker).unwrap_or(&blocker));
        }
        let shown = live.or(pr);
        Subtask {
            id: job.part.as_ref().map_or(key, |p| p.id.as_str()).into(),
            part: job.part.as_ref().map_or(String::new(), |p| p.name.clone()),
            key: job.key.clone(),
            title: job.title.clone(),
            place: job.place.clone(),
            repo: job.repo.clone(),
            current: job.current,
            active,
            group,
            tone,
            state: words,
            brief,
            done: steps.iter().filter(|s| s.state == StepState::Done).count(),
            now: steps.iter().filter(|s| s.state == StepState::Now).count(),
            steps,
            pr: shown.map(|p| PrLink {
                number: p.number,
                url: p.url.clone(),
                state: p.state.clone(),
            }),
            prs: pr_list,
            branch,
            has_branch,
            base: todo.base.clone(),
            drafted,
            waits: if waiting {
                waits.text.clone()
            } else {
                String::new()
            },
            next,
            blocker,
            version: waits.version.clone(),
            acs: acs
                .iter()
                .flat_map(|a| {
                    Work::ac_numbers(&a.text)
                        .into_iter()
                        .map(|n| (n, a.boxed, a.full.clone()))
                })
                .collect(),
        }
    }
}

/// `^see (the )?blocker` with no case.
fn sees_blocker(next: &str) -> bool {
    let t = next.to_lowercase();
    t.starts_with("see blocker") || t.starts_with("see the blocker")
}

#[cfg(test)]
#[path = "tests/subtask.rs"]
mod tests;
