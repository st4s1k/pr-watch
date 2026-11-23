//! The story half of the board: the story, planning, a row per subtask and repo, the bar, the legend, acceptance, the
//! branches, next and waits, and the PRs that need you. Sessions, stories and Slack are in `sessions.rs`; Jira and the
//! clock come in later parts.
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::thread;

use crate::acceptance::{Acceptance, Planning};
use crate::checks::{checks_of, UrlCheck};
use crate::facts::Facts;
use crate::locate::Story;
use crate::model::{Group, StepState, Tone};
use crate::stack::{stack, Chain};
use crate::status::PrStatus;
use crate::subtask::{Job, Part, Pr, Subtask};
use crate::words::{Words, CLOSED, STEPS};
use crate::work::TodoBlock;

/// Subtasks are read this many at a time.
const AT_ONCE: usize = 3;

#[derive(Debug, PartialEq)]
pub struct StoryHead {
    pub key: String,
    pub code: String,
    pub title: String,
    pub kind: String,
    pub folder: String,
    pub work: String,
}

#[derive(Debug, PartialEq)]
pub struct Bar {
    pub done: usize,
    pub now: usize,
    pub total: usize,
    pub segments: Vec<(Tone, usize)>,
}

#[derive(Debug, PartialEq)]
pub struct Legend {
    pub label: &'static str,
    pub count: usize,
    pub tone: Tone,
}

/// A PR that needs you, or is approved.
#[derive(Debug, PartialEq)]
pub struct PrRef {
    pub number: u64,
    pub url: String,
    pub status: String,
    pub key: String,
}

#[derive(Debug, PartialEq)]
pub struct Board {
    pub service: String,
    pub branch: String,
    pub pinned: bool,
    pub away: bool,
    pub story: StoryHead,
    pub planning: Planning,
    pub subtasks: Vec<Subtask>,
    pub bar: Bar,
    pub legend: Vec<Legend>,
    pub acceptance: Acceptance,
    pub stack: Vec<Chain>,
    pub next: String,
    pub waits: String,
    pub attention: Vec<PrRef>,
    pub approved: Vec<PrRef>,
    pub checks: Vec<UrlCheck>,
    pub status: String,
}

/// A subtask's title without a leading tag in brackets: `^\[[^\]]+\]\s*`.
fn without_tag(title: &str) -> &str {
    match title
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
    {
        Some((tag, rest)) if !tag.is_empty() => rest.trim_start(),
        _ => title,
    }
}

/// A summary's story code: `^([A-Z][A-Z0-9]*-\d+):`.
pub(crate) fn summary_code(summary: &str) -> String {
    let name = summary
        .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit()))
        .unwrap_or(summary.len());
    let digits = summary[name..].strip_prefix('-').map_or(0, |rest| {
        rest.chars().take_while(char::is_ascii_digit).count()
    });
    let end = name + 1 + digits;
    if summary.starts_with(|c: char| c.is_ascii_uppercase())
        && digits > 0
        && summary[end..].starts_with(':')
    {
        summary[..end].to_string()
    } else {
        String::new()
    }
}

/// A summary without its `^[A-Z]+-\d+:\s*` code.
fn without_code(summary: &str) -> &str {
    let letters = summary.chars().take_while(char::is_ascii_uppercase).count();
    let digits = summary[letters..].strip_prefix('-').map_or(0, |rest| {
        rest.chars().take_while(char::is_ascii_digit).count()
    });
    match summary.get(letters + 1 + digits..) {
        Some(rest) if letters > 0 && digits > 0 && rest.starts_with(':') => rest[1..].trim_start(),
        _ => summary,
    }
}

/// Whether `heading` names `name` as a whole word: `(?<![\w-])name(?![\w-])`, with no case.
fn says(heading: &str, name: &str) -> bool {
    let (heading, name) = (heading.to_lowercase(), name.to_lowercase());
    let inside = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    !name.is_empty()
        && heading.match_indices(&name).any(|(at, _)| {
            !heading[..at].chars().next_back().is_some_and(inside)
                && !heading[at + name.len()..]
                    .chars()
                    .next()
                    .is_some_and(inside)
        })
}

/// The row a subtask key has in each repo: one per repo its Where cell names, home first, then every repo beside this
/// one with a branch carrying the key, named in Where or not (the maintainer, 2026-10-07: ABC-3853's open PRs in
/// architecture and platform hid behind a 100% bar).
fn jobs(facts: &dyn Facts, at: &Story) -> Vec<Job> {
    let work = at.work.as_ref();
    let current_key = Words::keys_in(&at.head)
        .into_iter()
        .next()
        .unwrap_or_default();
    let in_progress: BTreeSet<&str> = work.map_or_else(BTreeSet::new, |w| {
        w.progress.keys().map(String::as_str).collect()
    });
    let mine = at
        .service
        .rsplit('-')
        .next()
        .unwrap_or_default()
        .to_string();
    let elsewhere = Story::found_in(facts, &at.root, &at.subs_keys);
    let mut jobs = Vec::new();
    for k in &at.subs_keys {
        let row = at.rows.iter().rev().find(|r| r.get("subtask") == Some(k)); // the last row of a key wins
        let cell = |name: &str| row.and_then(|r| r.get(name)).cloned().unwrap_or_default();
        let titled = Some(cell("title")).filter(|t| !t.is_empty());
        let summary = at
            .xmls
            .get(k)
            .map(|x| x.summary.clone())
            .unwrap_or_default();
        let named = titled.unwrap_or(summary);
        let title = Words::plain(without_tag(&named));
        // One row per repo the Where cell names, home first; a later name that is no repo is a word of the note
        let mut parts: Vec<(String, Option<PathBuf>, String)> = Vec::new();
        let mut names = Words::where_repos(&cell("where"));
        if names.is_empty() {
            names.push(String::new());
        }
        for (i, name) in names.iter().enumerate() {
            let mut other = name.to_lowercase();
            if other.is_empty() || other == mine || other == at.service {
                other = String::new();
            }
            let mut repo = Some(at.root.clone());
            if !other.is_empty() {
                repo = Story::sibling_repo(facts, &at.root, &other).filter(|r| facts.exists(r));
                if i > 0 && repo.is_none() {
                    continue;
                }
            }
            if parts.iter().all(|q| q.1 != repo) {
                let shown = if other.is_empty() {
                    mine.clone()
                } else {
                    other.clone()
                };
                parts.push((shown, repo, other));
            }
        }
        for repo in elsewhere.get(k).into_iter().flatten() {
            let alias = Words::repo_alias(&at.service, &Words::basename(repo));
            if parts.iter().all(|q| q.1.as_ref() != Some(repo)) {
                parts.push((alias.clone(), Some(repo.clone()), alias));
            }
        }
        let blocks: &[TodoBlock] = work
            .and_then(|w| w.todo_blocks.get(k))
            .map_or(&[], Vec::as_slice);
        let closed = at
            .xmls
            .get(k)
            .is_some_and(|x| CLOSED.contains(&x.status.to_lowercase().as_str())); // its own export's Jira status
        let part_names: Vec<&str> = parts.iter().map(|q| q.0.as_str()).collect();
        let here = parts
            .iter()
            .position(|q| q.1.as_ref() == Some(&at.root))
            .unwrap_or(0); // the row the checked-out branch is on
        let several = parts.len() > 1;
        for (i, (name, repo, other)) in parts.iter().enumerate() {
            // the row's own Todo block names its repo ("### KEY (platform), …"); the home row also takes one that
            // names no repo of this subtask
            let todo = several.then(|| {
                blocks
                    .iter()
                    .find(|b| says(&b.heading, name))
                    .or_else(|| {
                        blocks
                            .iter()
                            .filter(|_| i == 0)
                            .find(|b| !part_names.iter().any(|n| says(&b.heading, n)))
                    })
                    .cloned()
                    .unwrap_or_default()
            });
            let current = *k == current_key && i == here;
            jobs.push(Job {
                key: k.clone(),
                title: title.clone(),
                place: other.clone(),
                repo: repo.clone(),
                current,
                active: current || in_progress.contains(k.as_str()),
                todo,
                closed,
                part: several.then(|| Part {
                    id: if i == 0 {
                        k.clone()
                    } else {
                        format!("{k}@{name}")
                    },
                    name: name.clone(),
                    home: i == 0,
                }),
            });
        }
    }
    jobs
}

/// The subtasks' rows, `AT_ONCE` at a time and in order.
fn read_rows(facts: &dyn Facts, at: &Story, jobs: &[Job]) -> Vec<Subtask> {
    let mut rows = Vec::new();
    for chunk in jobs.chunks(AT_ONCE) {
        thread::scope(|scope| {
            let reading: Vec<_> = chunk
                .iter()
                .map(|job| {
                    scope.spawn(move || {
                        Subtask::read(facts, job, at.work.as_ref(), &at.folder, &at.head)
                    })
                })
                .collect();
            for r in reading {
                rows.push(r.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
            }
        });
    }
    rows
}

impl Board {
    /// The board of the story `at`: `planned` is the planning steps a session was seen doing.
    pub fn read(facts: &dyn Facts, at: &Story, planned: &[String]) -> Board {
        let work = at.work.as_ref();
        let jobs = jobs(facts, at);
        let subs = read_rows(facts, at, &jobs);
        let started = subs.iter().any(|s| s.steps[0].state == StepState::Done);
        let planning = Planning::read(
            facts,
            &at.folder,
            &at.story_key,
            &at.work_text,
            work,
            started,
            planned,
        );
        let bar = Bar::read(&subs);
        Board {
            service: at.service.clone(),
            branch: at.head.clone(),
            pinned: at.pinned,
            away: at.away,
            story: StoryHead::read(at),
            legend: Legend::all(&subs),
            acceptance: Acceptance::of(facts, work, &subs),
            stack: stack(facts, &subs),
            next: Self::next(&planning, &subs),
            waits: Self::waits(&subs),
            attention: PrRef::attention(&subs),
            approved: PrRef::approved(&subs),
            checks: checks_of(&at.work_text),
            status: Self::status(at, &bar, &subs),
            planning,
            bar,
            subtasks: subs,
        }
    }

    /// What to do next while planning: the first of the ticket-workflow skill's steps 1–6 not done, the brief left out (it
    /// is only for a ticket that is not obvious).
    fn next_step(name: &str) -> &'static str {
        match name {
            "Read" => "Read the ticket with the jira-ticket skill",
            "Architecture" => "Check the architecture",
            "Survey" => "Survey the repo",
            "Order" => "Order the subtasks",
            "WORK.md" => "Write WORK.md",
            _ => "",
        }
    }

    fn next(planning: &Planning, subs: &[Subtask]) -> String {
        let cur = subs
            .iter()
            .position(|s| s.current)
            .or_else(|| subs.iter().position(|s| s.active));
        if !planning.done {
            let step = planning
                .steps
                .iter()
                .find(|s| s.state != StepState::Done && s.name != "Brief");
            Self::next_step(step.map_or("", |s| s.name.as_str())).to_string()
        } else if let Some(i) = cur {
            let cur = &subs[i];
            if cur.next.is_empty() {
                let later = subs
                    .iter()
                    .enumerate()
                    .find(|(j, s)| s.group != Group::Merged && *j != i);
                later
                    .filter(|(_, s)| !s.next.is_empty())
                    .map_or(String::new(), |(_, s)| format!("{}: {}", s.key, s.next))
            } else if cur.next.contains(&cur.key) {
                cur.next.clone()
            } else {
                format!("{} ({})", cur.next, cur.key)
            }
        } else {
            String::new()
        }
    }

    fn status(at: &Story, bar: &Bar, subs: &[Subtask]) -> String {
        [at.story_key.clone(), format!("{}/{}", bar.done, bar.total)]
            .into_iter()
            .chain(
                subs.iter()
                    .filter(|s| s.group != Group::Merged && s.group != Group::ToDo)
                    .map(|s| {
                        let part = if s.id != s.key {
                            format!(" {}", s.part)
                        } else {
                            String::new()
                        };
                        format!("{}{part} {}", Words::short(&s.key), s.brief)
                    }),
            )
            .collect::<Vec<_>>()
            .join(" · ")
    }

    fn waits(subs: &[Subtask]) -> String {
        subs.iter()
            .filter(|s| !s.waits.is_empty())
            .map(|s| format!("{} waits for {}", s.key, s.waits))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

impl StoryHead {
    fn read(at: &Story) -> StoryHead {
        let work = at.work.as_ref();
        let sx = &at.sx;
        let code = work
            .map(|w| w.code.clone())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| summary_code(&sx.summary));
        let title = work
            .map(|w| w.title.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| Words::plain(without_code(&sx.summary)));
        let kind = work
            .map(|w| w.kind.clone())
            .filter(|k| !k.is_empty())
            .unwrap_or_else(|| sx.kind.to_lowercase());
        StoryHead {
            key: at.story_key.clone(),
            code,
            title,
            kind,
            folder: at.folder.display().to_string(),
            work: if work.is_some() {
                at.work_path.display().to_string()
            } else {
                String::new()
            },
        }
    }
}

impl Bar {
    fn read(subs: &[Subtask]) -> Bar {
        let total = subs.len() * STEPS.len();
        let done: usize = subs.iter().map(|s| s.done).sum();
        let segments = [Tone::Green, Tone::Blue, Tone::Red, Tone::Amber]
            .into_iter()
            .filter_map(|tone| {
                let steps: usize = subs.iter().filter(|s| s.tone == tone).map(|s| s.done).sum();
                (steps > 0).then_some((tone, steps))
            })
            .collect();
        Bar {
            done,
            now: subs.iter().map(|s| s.now).sum(),
            total,
            segments,
        }
    }
}

impl Legend {
    fn all(subs: &[Subtask]) -> Vec<Legend> {
        Group::ALL
            .into_iter()
            .filter_map(|g| {
                let count = subs.iter().filter(|s| s.group == g).count();
                (count > 0).then_some(Legend {
                    label: g.as_str(),
                    count,
                    tone: g.tone(),
                })
            })
            .collect()
    }
}

impl PrRef {
    fn of(p: &Pr, key: &str) -> PrRef {
        PrRef {
            number: p.number,
            url: p.url.clone(),
            status: p.status.clone(),
            key: key.into(),
        }
    }

    // Every open PR of the story that needs you (required CI failed, changes asked, comments), and the approved ones
    fn open(subs: &[Subtask]) -> impl Iterator<Item = (&Pr, &str)> {
        subs.iter().flat_map(|s| {
            s.prs
                .iter()
                .filter(|p| p.state == "OPEN")
                .map(|p| (p, s.key.as_str()))
        })
    }

    fn attention(subs: &[Subtask]) -> Vec<PrRef> {
        let mut red: Vec<_> = Self::open(subs)
            .filter(|(p, _)| p.standing.tone() == Tone::Red)
            .collect();
        red.sort_by_key(|(p, _)| (p.standing.rank(), p.number));
        red.into_iter().map(|(p, key)| Self::of(p, key)).collect()
    }

    fn approved(subs: &[Subtask]) -> Vec<PrRef> {
        Self::open(subs)
            .filter(|(p, _)| p.standing == PrStatus::Approved)
            .map(|(p, key)| Self::of(p, key))
            .collect()
    }
}

/// The board of the fixture's story `key` ("" for the checked-out branch's), for tests; panics with the why when there is
/// none.
#[cfg(test)]
pub fn board(fake: &crate::fake::Fake, key: &str) -> Board {
    planned_board(fake, key, &[])
}

/// `board`, with the planning steps a session was seen doing.
#[cfg(test)]
pub fn planned_board(fake: &crate::fake::Fake, key: &str, planned: &[String]) -> Board {
    use crate::fake::{CWD, TICKETS};
    use std::path::Path;
    match Story::locate(fake, Path::new(CWD), key, Path::new(TICKETS)) {
        Ok(story) => Board::read(fake, &story, planned),
        Err(not) => panic!("no board: {}", not.why),
    }
}

/// A subtask's row by its key; panics when there is none.
#[cfg(test)]
pub fn sub<'a>(board: &'a Board, key: &str) -> &'a Subtask {
    board
        .subtasks
        .iter()
        .find(|s| s.key == key)
        .unwrap_or_else(|| panic!("no subtask {key}"))
}

/// A row's steps by their state.
#[cfg(test)]
pub fn states(s: &Subtask) -> Vec<&'static str> {
    s.steps.iter().map(|x| x.state.word()).collect()
}

#[cfg(test)]
#[path = "tests/board.rs"]
mod tests;
