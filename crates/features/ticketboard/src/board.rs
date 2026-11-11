//! The story half of the board: the story, planning, a row per subtask and repo, the bar, the legend, acceptance, the
//! branches, next and waits, and the PRs that need you. Sessions, stories, Slack, Jira and the clock come in later
//! parts.
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::thread;

use crate::acceptance::{Acceptance, Planning};
use crate::checks::{checks_of, UrlCheck};
use crate::ci::severity;
use crate::facts::Facts;
use crate::locate::Story;
use crate::model::{StepState, Tone};
use crate::stack::{stack, Chain};
use crate::subtask::{Job, Part, Subtask};
use crate::words::{basename, keys_in, plain, repo_alias, short, where_repos, CLOSED, STEPS};
use crate::work::TodoBlock;

/// Subtasks are read this many at a time.
const AT_ONCE: usize = 3;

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
fn summary_code(summary: &str) -> String {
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
/// one with a branch carrying the key, named in Where or not (the maintainer, 2026-10-07: ABC-7095's open PRs in
/// architecture and platform hid behind a 100% bar).
fn jobs(facts: &dyn Facts, at: &Story) -> Vec<Job> {
    let work = at.work.as_ref();
    let current_key = keys_in(&at.head).into_iter().next().unwrap_or_default();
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
        let title = plain(without_tag(&named));
        // One row per repo the Where cell names, home first; a later name that is no repo is a word of the note
        let mut parts: Vec<(String, Option<PathBuf>, String)> = Vec::new();
        let mut names = where_repos(&cell("where"));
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
            let alias = repo_alias(&at.service, &basename(repo));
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

fn pick(p: &crate::subtask::Pr, key: &str) -> PrRef {
    PrRef {
        number: p.number,
        url: p.url.clone(),
        status: p.status.clone(),
        key: key.into(),
    }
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
        let total = subs.len() * STEPS.len();
        let done: usize = subs.iter().map(|s| s.done).sum();
        let legend = [
            ("needs you", Tone::Red),
            ("running", Tone::Blue),
            ("waiting", Tone::Amber),
            ("blocked", Tone::Amber),
            ("approved", Tone::Green),
            ("merged", Tone::Green),
            ("to do", Tone::Dim),
        ]
        .into_iter()
        .filter_map(|(label, tone)| {
            let count = subs.iter().filter(|s| s.group == label).count();
            (count > 0).then_some(Legend { label, count, tone })
        })
        .collect();
        let segments = [Tone::Green, Tone::Blue, Tone::Red, Tone::Amber]
            .into_iter()
            .filter_map(|tone| {
                let steps: usize = subs.iter().filter(|s| s.tone == tone).map(|s| s.done).sum();
                (steps > 0).then_some((tone, steps))
            })
            .collect();
        let cur = subs
            .iter()
            .position(|s| s.current)
            .or_else(|| subs.iter().position(|s| s.active));
        let next = if !planning.done {
            let step = planning
                .steps
                .iter()
                .find(|s| s.state != StepState::Done && s.name != "Brief");
            next_step(step.map_or("", |s| s.name.as_str())).to_string()
        } else if let Some(i) = cur {
            let cur = &subs[i];
            if cur.next.is_empty() {
                let later = subs
                    .iter()
                    .enumerate()
                    .find(|(j, s)| s.group != "merged" && *j != i);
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
        };
        // Every open PR of the story that needs you (required CI failed, changes asked, comments), and the approved ones
        let open: Vec<(&crate::subtask::Pr, &str)> = subs
            .iter()
            .flat_map(|s| {
                s.prs
                    .iter()
                    .filter(|p| p.state == "OPEN")
                    .map(|p| (p, s.key.as_str()))
            })
            .collect();
        let mut red: Vec<_> = open.iter().filter(|(p, _)| p.tone == Tone::Red).collect();
        red.sort_by_key(|(p, _)| (severity(&p.status), p.number));
        let attention = red.into_iter().map(|(p, key)| pick(p, key)).collect();
        let approved = open
            .iter()
            .filter(|(p, _)| p.status == "approved")
            .map(|(p, key)| pick(p, key))
            .collect();
        let sx = &at.sx;
        let story_code = work
            .map(|w| w.code.clone())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| summary_code(&sx.summary));
        let story_title = work
            .map(|w| w.title.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| plain(without_code(&sx.summary)));
        let story_kind = work
            .map(|w| w.kind.clone())
            .filter(|k| !k.is_empty())
            .unwrap_or_else(|| sx.kind.to_lowercase());
        let acceptance = match work {
            Some(w) if !w.acceptance.is_empty() => {
                Acceptance::from_table(facts, &w.acceptance, &subs)
            }
            Some(w) => Acceptance::from_items(&subs, w.ac_total, &w.covers, &w.order),
            None => Acceptance::from_items(&subs, 0, &Default::default(), &[]),
        };
        let status = [at.story_key.clone(), format!("{done}/{total}")]
            .into_iter()
            .chain(
                subs.iter()
                    .filter(|s| s.group != "merged" && s.group != "to do")
                    .map(|s| {
                        let part = if s.id != s.key {
                            format!(" {}", s.part)
                        } else {
                            String::new()
                        };
                        format!("{}{part} {}", short(&s.key), s.brief)
                    }),
            )
            .collect::<Vec<_>>()
            .join(" · ");
        Board {
            service: at.service.clone(),
            branch: at.head.clone(),
            pinned: at.pinned,
            away: at.away,
            story: StoryHead {
                key: at.story_key.clone(),
                code: story_code,
                title: story_title,
                kind: story_kind,
                folder: at.folder.display().to_string(),
                work: if work.is_some() {
                    at.work_path.display().to_string()
                } else {
                    String::new()
                },
            },
            planning,
            bar: Bar {
                done,
                now: subs.iter().map(|s| s.now).sum(),
                total,
                segments,
            },
            legend,
            acceptance,
            stack: stack(facts, &subs),
            next,
            waits: subs
                .iter()
                .filter(|s| !s.waits.is_empty())
                .map(|s| format!("{} waits for {}", s.key, s.waits))
                .collect::<Vec<_>>()
                .join("; "),
            attention,
            approved,
            checks: checks_of(&at.work_text),
            status,
            subtasks: subs,
        }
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
mod tests {
    use std::path::PathBuf;

    use serde_json::{json, Value};

    use super::*;
    use crate::fake::{Fake, TICKETS, WORK};

    fn prs() -> Value {
        Fake::new().fact("prs")
    }

    fn with_reviews(reviews: Value) -> Board {
        let mut all = json!({"353": {"decision": "APPROVED", "approvals": 1}});
        for (n, review) in reviews.as_object().into_iter().flatten() {
            all[n] = review.clone();
        }
        board(
            &Fake::new().with(json!({"runs": {}, "reviews": all}), Value::Null),
            "",
        )
    }

    #[test]
    fn the_story_comes_from_the_checked_out_branch_planning_collapses_once_work_md_has_its_sections(
    ) {
        let b = board(&Fake::new(), "");
        assert_eq!(
            (
                b.story.key.as_str(),
                b.story.code.as_str(),
                b.branch.as_str()
            ),
            ("ABC-100", "INV-7", "feature/ABC-102")
        );
        let keys: Vec<_> = b.subtasks.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["ABC-101", "ABC-102", "ABC-103"]);
        assert!(b.planning.done);
    }

    #[test]
    fn comments_change_requests_and_approvals() {
        let b = with_reviews(json!({"152": {"comments": 2, "threads": 3}}));
        let s = sub(&b, "ABC-102");
        assert_eq!(
            (s.state.as_str(), s.tone, s.group.as_str(), s.next.as_str()),
            (
                "2 comments · PR #152",
                Tone::Red,
                "needs you",
                "Answer 2 comments on PR #152"
            )
        );
        let one = PrRef {
            number: 152,
            url: "https://github.example/acme/acme-invoices/pull/152".into(),
            status: "2 comments".into(),
            key: "ABC-102".into(),
        };
        assert_eq!(b.attention, [one]);
        assert_eq!(
            b.approved.iter().map(|p| p.number).collect::<Vec<_>>(),
            [353]
        );
        let b = with_reviews(json!({"152": {"changes": 1, "comments": 2}}));
        let s = sub(&b, "ABC-102");
        assert_eq!(
            (s.state.as_str(), s.next.as_str()),
            (
                "changes asked · PR #152",
                "Make the changes asked for on PR #152"
            )
        );
        let b = with_reviews(json!({"152": {"decision": "APPROVED", "approvals": 2}}));
        let s = sub(&b, "ABC-102");
        assert_eq!(
            (s.state.as_str(), s.tone, s.next.as_str()),
            ("approved · PR #152", Tone::Green, "Merge PR #152")
        );
    }

    #[test]
    fn acceptance_grouped_the_bar_legend_next_waits_and_status_line_the_buttons_and_prs() {
        let b = board(&Fake::new(), "");
        assert_eq!((b.acceptance.met, b.acceptance.total), (0, 6));
        let groups: Vec<_> = b
            .acceptance
            .groups
            .iter()
            .map(|g| {
                (
                    g.mark.as_str(),
                    g.acs.as_str(),
                    g.what.as_str(),
                    g.need.as_str(),
                )
            })
            .collect();
        assert_eq!(
            groups,
            [
                ("◐", "AC 2–6", "tests drafted in ABC-103", ""),
                (
                    "○",
                    "AC 1",
                    "InvoiceMailed letter carries an optional footer",
                    "needs 0.4.20"
                )
            ]
        );
        let bar = Bar {
            done: 11,
            now: 1,
            total: 18,
            segments: vec![(Tone::Green, 5), (Tone::Blue, 4), (Tone::Amber, 2)],
        };
        assert_eq!(b.bar, bar);
        let legend: Vec<_> = b.legend.iter().map(|l| (l.label, l.count)).collect();
        assert_eq!(legend, [("running", 1), ("waiting", 1), ("approved", 1)]);
        assert_eq!(
            b.next,
            "Wait for CI on PR #152, then for its review (ABC-102)"
        );
        assert_eq!(
            b.waits,
            "ABC-103 waits for #353 to merge, then the 0.4.20 release"
        );
        assert_eq!(
            b.status,
            "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353"
        );
        assert!(b.story.work.ends_with("ABC-100/WORK.md"));
        let seen: Vec<_> = sub(&b, "ABC-102")
            .prs
            .iter()
            .map(|p| (p.number, p.state.as_str(), p.follow, p.title.as_str()))
            .collect();
        assert_eq!(
            seen,
            [(
                152,
                "OPEN",
                false,
                "Display language from invoices.language"
            )]
        );
        assert!(sub(&b, "ABC-103").prs.is_empty());
    }

    #[test]
    fn on_main_the_newest_branch_with_a_story_is_used_and_no_row_is_current() {
        let b = board(&Fake::new().with(json!({"head": "main"}), Value::Null), "");
        assert_eq!(b.story.key, "ABC-100");
        assert!(!b.subtasks.iter().any(|s| s.current));
    }

    #[test]
    fn a_title_loses_any_tag_in_brackets() {
        let tagged = Fake::edited(&[("| ABC-102 | Display", "| ABC-102 | [BE/Infra] Display")]);
        assert_eq!(
            sub(&board(&tagged, ""), "ABC-102").title,
            "Display language from invoices.language"
        );
    }

    /// ABC-102 in two repos: Where says "invoices, platform", and its platform half has a Todo block of its own.
    fn two_repos() -> Board {
        let f = Fake::edited(&[
            (
                "| ABC-102 | Display language from invoices.language | dev.one | invoices |",
                "| ABC-102 | Display language from invoices.language | dev.one | invoices, platform |",
            ),
            (
                "### ABC-103 (invoices)",
                "### ABC-102 (platform), branch `feature/ABC-102-letter` from `main`\n- [x] the letter half\n\n### ABC-103 (invoices)",
            ),
        ]);
        let platform = json!({"feature/ABC-102-letter": {"number": 360, "state": "OPEN", "baseRefName": "main",
            "title": "[ABC-102] Letter half", "url": "https://github.example/acme/acme-platform/pull/360"},
            "feature/ABC-101": prs()["feature/ABC-101"].clone()});
        let refs = json!({"acme-invoices": ["feature/ABC-102", "feature/ABC-99", "feature/ABC-98", "main"],
            "acme-platform": ["feature/ABC-102-letter", "feature/ABC-101", "main"]});
        board(
            &f.with(
                json!({"refs": refs, "repo_prs": {"acme-platform": platform}}),
                Value::Null,
            ),
            "",
        )
    }

    #[test]
    fn several_repos_a_row_per_repo_each_with_its_own_branch_steps_and_pr_a_tree_in_each_repo() {
        let b = two_repos();
        let rows: Vec<&Subtask> = b.subtasks.iter().filter(|s| s.key == "ABC-102").collect();
        let (home, other) = (rows[0], rows[1]);
        let seen: Vec<_> = [home, other]
            .iter()
            .map(|s| (s.id.as_str(), s.part.as_str(), s.repo.clone()))
            .collect();
        assert_eq!(
            seen,
            [
                (
                    "ABC-102",
                    "invoices",
                    Some(PathBuf::from("/work/acme-invoices"))
                ),
                (
                    "ABC-102@platform",
                    "platform",
                    Some(PathBuf::from("/work/acme-platform"))
                )
            ]
        );
        assert_eq!(home.state, "CI running · PR #152");
        assert_eq!(
            other.prs.iter().map(|p| p.number).collect::<Vec<_>>(),
            [360]
        );
        assert_eq!(other.steps[0].fact, "feature/ABC-102-letter from main");
        assert_eq!(
            (other.state.as_str(), home.current, other.current),
            ("in review · PR #360", true, false)
        );
        assert_eq!(
            (
                b.subtasks.len(),
                b.bar.total,
                b.status.contains("102 platform in review")
            ),
            (4, 24, true)
        );
        let platform: Vec<_> = b
            .stack
            .iter()
            .filter(|c| c.repo == "acme-platform")
            .flat_map(|c| {
                c.nodes
                    .iter()
                    .map(|n| (n.branch.as_str(), n.number, n.id.as_str()))
            })
            .collect();
        assert!(platform.contains(&("feature/ABC-102-letter", Some(360), "ABC-102@platform")));
        let invoices: Vec<_> = b
            .stack
            .iter()
            .filter(|c| c.repo == "acme-invoices")
            .flat_map(|c| {
                c.nodes
                    .iter()
                    .filter(|n| n.key == "ABC-102")
                    .map(|n| n.id.as_str())
            })
            .collect();
        assert_eq!(invoices, ["ABC-102"]);
    }

    #[test]
    fn several_repos_the_blocker_and_the_notes_stay_on_the_home_row_a_word_that_is_no_repo_is_no_row(
    ) {
        let f = Fake::edited(&[
            (
                "| invoices |\n| ABC-103",
                "| invoices, platform |\n| ABC-103",
            ),
            (
                "## Blocker: none for the code",
                "## Blocker\n\n- ABC-102: waits for the platform release",
            ),
        ]);
        let b = board(
            &f.with(json!({"repo_prs": {"acme-platform": {}}}), Value::Null),
            "",
        );
        let s: Vec<&Subtask> = b.subtasks.iter().filter(|x| x.key == "ABC-102").collect();
        assert_eq!(
            s.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
            ["ABC-102", "ABC-102@platform"]
        );
        assert_eq!(
            (
                s[1].blocker.as_str(),
                s[1].steps[2].fact.as_str(),
                s[1].steps[0].fact.as_str()
            ),
            ("", "", "no branch yet")
        );
        let word = Fake::edited(&[(
            "| invoices |\n| ABC-103",
            "| invoices, see notes |\n| ABC-103",
        )])
        .with(json!({"siblings": ["acme-platform"]}), Value::Null);
        let ids: Vec<_> = board(&word, "")
            .subtasks
            .iter()
            .map(|x| x.id.clone())
            .collect();
        assert_eq!(ids, ["ABC-101", "ABC-102", "ABC-103"]);
    }

    // ticket-settle's section (skills-prw/ticket-settle): a fresh chat reads it, the board does not. Written with bullets,
    // boxes, a table and a subtask key, the shapes the board does read elsewhere in the file.
    #[test]
    fn a_hand_over_section_changes_nothing_on_the_board() {
        let hand_over = "\n## Hand-over ABC-7-acme-invoices\n\nCut off: ABC-101 pushed.\n\n- [ ] AC 1 still to check\n- **ABC-101**: waiting on review\n\n\
            | AC | What |\n|---|---|\n| 9 | not an acceptance row |\n\n### ABC-102 (not a todo block)\n- [ ] not a step\n";
        let plain = board(&Fake::new(), "");
        let with_it = board(
            &Fake::new().edit(WORK, |t| format!("{}\n{hand_over}", t.trim_end())),
            "",
        );
        assert_eq!(with_it, plain);
    }

    // A ticket with no subtasks (a task, a bug): no subtask table in WORK.md and none in its export. It is its own one
    // subtask: its branch, PR and CI make that row, its ACs follow that PR, and planning is over once its branch exists.
    const FOLDER: &str = "/fixture/tickets/acme-invoices/ABC-140";
    // Written by hand: no subtask table, no Build order, no Todo
    const WORK_MD: &str = r#"# ABC-140 — INV-9: Refund Notes Carry Their Stamps

Story · one change in invoices

## Scope

- Refund notes carry their reason.

## Done

- [x] Branch pushed, PR #400 opened.

## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | a refund note carries its reason | `RefundNoteTest#carriesReason` | ABC-140 |
"#;

    fn on_it() -> Fake {
        let pr = json!({"number": 400, "state": "OPEN", "baseRefName": "main", "headRefOid": "abc400",
            "title": "[ABC-140] Refund notes carry their reason", "url": "https://github.example/acme/acme-invoices/pull/400"});
        let mut refs = Fake::new().fact("refs");
        refs["acme-invoices"] = json!(["feature/ABC-140", "main"]);
        Fake::new().with(
            json!({"head": "feature/ABC-140", "local": ["feature/ABC-140", "main"], "refs": refs,
                "prs": {"feature/ABC-140": pr}, "runs": {}, "tests": ["RefundNoteTest#carriesReason"]}),
            json!({format!("{FOLDER}/WORK.md"): WORK_MD}),
        )
    }

    #[test]
    fn a_ticket_with_no_subtasks_is_its_own_one_subtask_its_branch_and_pr_planning_over_its_ac_on_its_pr(
    ) {
        let b = board(&on_it(), "");
        let rows: Vec<_> = b
            .subtasks
            .iter()
            .map(|s| {
                (
                    s.key.as_str(),
                    s.title.as_str(),
                    s.current,
                    s.branch.as_str(),
                    s.pr.as_ref().map(|p| p.number),
                    s.state.as_str(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [(
                "ABC-140",
                "INV-9: Refund Notes Carry Their Stamps",
                true,
                "feature/ABC-140",
                Some(400),
                "in review · PR #400"
            )]
        );
        assert_eq!(
            (b.planning.done, b.next.as_str(), b.status.as_str()),
            (
                true,
                "Get PR #400 reviewed (ABC-140)",
                "ABC-140 · 5/6 · 140 in review"
            )
        );
        let groups: Vec<_> = b
            .acceptance
            .groups
            .iter()
            .map(|g| (g.state.as_str(), g.acs.as_str(), g.what.as_str()))
            .collect();
        assert_eq!(groups, [("tested", "AC 1", "tested in ABC-140 (#400)")]);
    }

    #[test]
    fn with_no_branch_yet_the_tickets_row_is_to_do_and_planning_goes_on() {
        let b = board(&Fake::new(), "ABC-140");
        let rows: Vec<_> = b
            .subtasks
            .iter()
            .map(|s| (s.key.as_str(), s.has_branch, s.state.as_str()))
            .collect();
        assert_eq!(rows, [("ABC-140", false, "to do")]);
        assert_eq!(
            (b.planning.done, b.next.as_str()),
            (false, "Check the architecture")
        );
    }

    // Closed in Jira, fixed under other tickets' PRs: no branch or PR of its own (ABC-7775 showed 0/6)
    const FIXED_ELSEWHERE: &str = r#"# ABC-130 — Totals round the wrong way

Bug · fixed by acme-invoices #150 (ABC-98)

| Subtask | Title | Where |
|---|---|---|
| ABC-130 | Totals round the wrong way | invoices |

## Build order

1. **ABC-130**: nothing to build.

## Done

- [x] QA retest passed.

## Todo

- none

## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | totals round half up | QA retest on dev passed | ABC-130 |
"#;

    #[test]
    fn a_ticket_closed_in_jira_with_no_pr_of_its_own_open_is_done_every_step_and_its_acs_met() {
        let fake = Fake::new().with(
            Value::Null,
            json!({format!("{TICKETS}/acme-invoices/ABC-130/WORK.md"): FIXED_ELSEWHERE}),
        );
        let b = board(&fake, "ABC-130");
        let rows: Vec<_> = b
            .subtasks
            .iter()
            .map(|s| {
                (
                    s.key.as_str(),
                    s.state.as_str(),
                    s.group.as_str(),
                    s.done,
                    s.active,
                    s.steps[0].fact.as_str(),
                    s.steps[5].fact.as_str(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [(
                "ABC-130",
                "closed in Jira",
                "merged",
                6,
                false,
                "no branch",
                "closed in Jira"
            )]
        );
        assert_eq!(
            (b.status.as_str(), b.planning.done, b.next.as_str()),
            ("ABC-130 · 6/6", true, "")
        );
        let groups: Vec<_> = b
            .acceptance
            .groups
            .iter()
            .map(|g| (g.state.as_str(), g.acs.as_str(), g.what.as_str()))
            .collect();
        assert_eq!(groups, [("met", "AC 1", "met in ABC-130, not a test")]);
        assert_eq!(board(&Fake::new(), "ABC-130").subtasks[0].done, 6); // no WORK.md: the same
    }

    #[test]
    fn closed_in_jira_with_its_pr_still_open_the_pr_says_where_it_stands() {
        let closed = on_it().edit(&format!("{FOLDER}/ABC-140.xml"), |t| {
            t.replace("<status>To Do</status>", "<status>Closed</status>")
        });
        let rows: Vec<_> = board(&closed, "")
            .subtasks
            .iter()
            .map(|s| (s.state.clone(), s.done))
            .collect();
        assert_eq!(rows, [("in review · PR #400".to_string(), 5)]);
    }

    #[test]
    fn a_tag_a_code_and_a_name_are_cut_from_titles_and_summaries() {
        assert_eq!(without_tag("[BE/Infra] Display"), "Display");
        assert_eq!(
            (without_tag("[] x"), without_tag("[no end")),
            ("[] x", "[no end")
        );
        assert_eq!(summary_code("INV-7: Reports"), "INV-7");
        assert_eq!(summary_code("A1B-22: y"), "A1B-22");
        for none in ["inv-7: x", "INV-: x", "ABC-12 x", "plain"] {
            assert_eq!(summary_code(none), "", "{none}");
        }
        assert_eq!(without_code("INV-7: Reports it"), "Reports it");
        assert_eq!(
            (without_code("Plain"), without_code("A1-2: x")),
            ("Plain", "A1-2: x")
        );
        assert!(says("### ABC-102 (platform), branch", "platform"));
        assert!(
            !says("### ABC-102 (platform-x)", "platform")
                && !says("### ABC-102 xplatform", "platform")
        );
    }
}
