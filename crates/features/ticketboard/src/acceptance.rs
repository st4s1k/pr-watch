//! Where each acceptance criterion stands, grouped by state: from WORK.md's Acceptance table (which test proves it, in
//! which subtask, read against that subtask's PR, its CI and the code), or on older files from the AC items in Todo and
//! the build order's lines. And the planning steps 1–6 from the story folder.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use prw_core::clock;

use crate::facts::Facts;
use crate::model::{Step, StepState, Tone};
use crate::subtask::Subtask;
use crate::words::Words;
use crate::work::{AcRow, Work};

/// A state, the words about it, and what it needs.
type Group = (String, String, String);

const TABLE_ORDER: [&str; 10] = [
    "met", "tested", "review", "running", "failing", "missing", "drafted", "open", "untested",
    "ignored",
];
const ITEMS_ORDER: [&str; 6] = ["met", "review", "drafted", "open", "waits", "loose"];

/// The mark and tone of a state.
fn mark(state: &str) -> (&'static str, Tone) {
    match state {
        "met" => ("✓", Tone::Green),
        "tested" => ("◐", Tone::Green),
        "review" | "running" | "drafted" => ("◐", Tone::Blue),
        "failing" => ("✗", Tone::Red),
        "missing" => ("!", Tone::Amber),
        "open" => ("○", Tone::Dim),
        "untested" | "waits" => ("○", Tone::Amber),
        _ => ("·", Tone::Dim), // ignored, loose
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccGroup {
    pub state: String,
    pub mark: String,
    pub tone: Tone,
    pub acs: String,
    pub what: String,
    pub need: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Acceptance {
    pub total: u32,
    pub met: usize,
    pub groups: Vec<AccGroup>,
    /// Read from the Acceptance table.
    pub table: bool,
}

fn group_of(state: &str, what: &str, need: &str) -> Group {
    (state.into(), what.into(), need.into())
}

/// The groups built so far, in the order they were first named, each with its AC numbers.
#[derive(Default)]
struct Groups(Vec<(String, Group, Vec<u32>)>);

impl Groups {
    fn add(&mut self, group: Group, n: u32) {
        let id = format!("{}\n{}\n{}", group.0, group.1, group.2);
        match self.0.iter_mut().find(|(have, _, _)| *have == id) {
            Some((_, _, ns)) => ns.push(n),
            None => self.0.push((id, group, vec![n])),
        }
    }

    /// In order of their state, then of their first AC.
    fn grouped(self, order: &[&str]) -> Vec<AccGroup> {
        let place = |state: &str| {
            order
                .iter()
                .position(|s| *s == state)
                .map_or(-1, |i| i as i64)
        };
        let mut all = self.0;
        all.sort_by_key(|(_, (state, ..), ns)| (place(state), ns.iter().min().copied()));
        all.into_iter()
            .map(|(_, (state, what, need), ns)| {
                let (glyph, tone) = mark(&state);
                AccGroup {
                    mark: glyph.into(),
                    tone,
                    acs: Work::ranges(&ns),
                    state,
                    what,
                    need,
                }
            })
            .collect()
    }
}

/// A key's home row, when it has several repos.
fn home_rows(subs: &[Subtask]) -> BTreeMap<&str, &Subtask> {
    let mut by_key = BTreeMap::new();
    for s in subs {
        by_key.entry(s.key.as_str()).or_insert(s);
    }
    by_key
}

impl Acceptance {
    pub fn of(facts: &dyn Facts, work: Option<&Work>, subs: &[Subtask]) -> Acceptance {
        match work {
            Some(w) if !w.acceptance.is_empty() => Self::from_table(facts, &w.acceptance, subs),
            Some(w) => Self::from_items(subs, w.ac_total, &w.covers, &w.order),
            None => Self::from_items(subs, 0, &Default::default(), &[]),
        }
    }

    fn from_table(facts: &dyn Facts, rows: &[AcRow], subs: &[Subtask]) -> Acceptance {
        let by_key = home_rows(subs);
        let mut groups = Groups::default();
        let mut met: BTreeSet<u32> = BTreeSet::new();
        let mut nfrs: Vec<(Group, &str)> = Vec::new();
        for r in rows {
            let s = by_key.get(r.story.as_str()).copied();
            let main = s.and_then(|s| s.prs.iter().find(|p| !p.follow));
            let merged = s.is_some_and(|s| {
                s.group == crate::model::Group::Merged || main.is_some_and(|p| p.state == "MERGED")
            });
            let pr = main.map_or(String::new(), |p| format!(" (#{})", p.number));
            let g = if !r.ignored.is_empty() {
                group_of("ignored", &r.ignored, "")
            } else if let (true, false, Some(s)) = (r.tests.is_empty(), r.other.is_empty(), s) {
                // proven another way (a one-time check, a code reading): it follows its subtask's PR, marked not a test
                if merged {
                    group_of("met", &format!("met in {}{pr}, not a test", s.key), "")
                } else if main.is_some() {
                    group_of(
                        "review",
                        &format!("in review in {}{pr}, not a test", s.key),
                        "",
                    )
                } else {
                    group_of("open", &format!("to do in {}, not a test", s.key), "")
                }
            } else if r.tests.is_empty() {
                let whose = if r.story.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", r.story)
                };
                group_of("untested", &format!("no test named yet{whose}"), "")
            } else if let Some(s) = s {
                let at = if merged {
                    "origin/main".to_string()
                } else {
                    main.map_or(String::new(), |p| format!("origin/{}", p.branch))
                };
                let repo = s.repo.as_deref().unwrap_or(Path::new(""));
                let missing: Vec<String> = r
                    .tests
                    .iter()
                    .filter(|t| {
                        !at.is_empty()
                            && facts.test_present(repo, &at, &t.class, &t.method) == Some(false)
                    })
                    .map(|t| format!("{}#{}", t.class, t.method))
                    .collect();
                let ci = main.map_or("", |p| p.ci_state.as_str());
                if !missing.is_empty() {
                    group_of(
                        "missing",
                        &format!("test not found: {}", missing.join(", ")),
                        "",
                    )
                } else if merged {
                    group_of("met", &format!("met in {}{pr}", s.key), "")
                } else if ci == "failed" {
                    group_of("failing", &format!("CI failed in {}{pr}", s.key), "")
                } else if ci == "running" {
                    group_of("running", &format!("in {}{pr}, CI running", s.key), "")
                } else if main.is_some() {
                    let passed = if ci == "passed" { ", CI passed" } else { "" };
                    group_of("tested", &format!("tested in {}{pr}{passed}", s.key), "")
                } else if s.drafted {
                    group_of("drafted", &format!("tests drafted in {}", s.key), "")
                } else {
                    group_of("open", &format!("to do in {}", s.key), "")
                }
            } else {
                group_of("open", "its subtask is not in this story", "")
            };
            if !r.nfr.is_empty() {
                // an NFR: a line of its own, under the ACs
                nfrs.push((g, &r.nfr));
                continue;
            }
            if g.0 == "met" {
                met.insert(r.n);
            }
            groups.add(g, r.n);
        }
        let mut out = groups.grouped(&TABLE_ORDER);
        for ((state, what, need), name) in nfrs {
            let (glyph, tone) = mark(&state);
            out.push(AccGroup {
                mark: glyph.into(),
                tone,
                acs: format!("NFR {name}"),
                state,
                what,
                need,
            });
        }
        let total = rows
            .iter()
            .filter(|r| r.ignored.is_empty() && r.nfr.is_empty())
            .count();
        Acceptance {
            total: u32::try_from(total).unwrap_or(u32::MAX),
            met: met.len(),
            groups: out,
            table: true,
        }
    }

    /// Older WORK.md files, with no Acceptance table: the AC items in Todo, and the build order's lines (`covers`, in
    /// `order`) for the rest.
    fn from_items(
        subs: &[Subtask],
        total: u32,
        covers: &BTreeMap<String, Vec<u32>>,
        order: &[String],
    ) -> Acceptance {
        let mut groups = Groups::default();
        let mut met: BTreeSet<u32> = BTreeSet::new();
        for s in subs {
            for (n, boxed, line) in &s.acs {
                let (note, rest) = split_ac(line);
                let text = Words::first_clause(&rest);
                let g = if *boxed == Some(true) {
                    met.insert(*n);
                    group_of("met", &format!("met in {}", s.key), "")
                } else if let Some(note) = note.filter(|note| note.contains("need")) {
                    let mut need = note.trim().to_string();
                    if need.contains("release") && !s.version.is_empty() {
                        need = format!("needs {}", s.version);
                    }
                    group_of("waits", &text, &need)
                } else if s.drafted {
                    group_of("drafted", &format!("tests drafted in {}", s.key), "")
                } else {
                    group_of("open", &format!("to do in {}", s.key), "")
                };
                groups.add(g, *n);
            }
        }
        let listed: BTreeSet<u32> = subs
            .iter()
            .flat_map(|s| s.acs.iter().map(|a| a.0))
            .collect();
        let all = total.max(listed.iter().copied().max().unwrap_or(0));
        // An AC with no item of its own follows the subtask whose build-order line covers it
        let by_key = home_rows(subs);
        let mut loose = Vec::new();
        for n in 1..=all {
            if listed.contains(&n) {
                continue;
            }
            // several lines may name it ("gates the AC 1 test"): the one that names the most ACs is the tests' subtask
            let mut lines: Vec<(&String, &Vec<u32>)> = covers
                .iter()
                .filter(|(k, ns)| ns.contains(&n) && by_key.contains_key(k.as_str()))
                .collect();
            // on a tie the line that comes first in the build order wins
            let first = |key: &str| order.iter().position(|k| k == key);
            lines.sort_by_key(|(k, ns)| (std::cmp::Reverse(ns.len()), first(k)));
            match lines.first().and_then(|(k, _)| by_key.get(k.as_str())) {
                Some(cover) => {
                    let (state, what) = covered(cover);
                    if state == "met" {
                        met.insert(n);
                    }
                    groups.add(group_of(state, &what, ""), n);
                }
                None => loose.push(n),
            }
        }
        if !loose.is_empty() {
            groups.0.push((
                "loose".into(),
                group_of("loose", "in no Todo item", ""),
                loose,
            ));
        }
        Acceptance {
            total: all,
            met: met.len(),
            groups: groups.grouped(&ITEMS_ORDER),
            table: false,
        }
    }
}

/// Where the ACs a subtask covers stand, from where the subtask stands.
fn covered(s: &Subtask) -> (&'static str, String) {
    if s.group == crate::model::Group::Merged {
        return ("met", format!("met in {}", s.key));
    }
    if let Some(main) = s.prs.iter().find(|p| !p.follow && p.state == "OPEN") {
        return (
            "review",
            format!("in review in {} (#{})", s.key, main.number),
        );
    }
    if s.drafted {
        ("drafted", format!("tests drafted in {}", s.key))
    } else {
        ("open", format!("to do in {}", s.key))
    }
}

/// An AC line split into its note and its words: `^AC \d+\s*\(([^)]*)\)` gives the note; the words are the line
/// without `^AC \d+\s*(\([^)]*\))?\s*:?\s*`.
fn split_ac(line: &str) -> (Option<String>, String) {
    let Some(rest) = line.strip_prefix("AC ") else {
        return (None, line.to_string());
    };
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return (None, line.to_string());
    }
    let after = rest[digits..].trim_start();
    let (note, after) = match after
        .strip_prefix('(')
        .and_then(|inner| inner.split_once(')'))
    {
        Some((note, tail)) => (Some(note.to_string()), tail),
        None => (None, after),
    };
    let after = after.trim_start();
    let after = after.strip_prefix(':').unwrap_or(after).trim_start();
    (note, after.to_string())
}

/// Steps 1–6 of planning, from the story folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Planning {
    pub done: bool,
    pub steps: Vec<Step>,
}

/// The local time of `ms`, as `2026-11-11 09:30`.
fn stamp(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let local = clock::stamp(secs + clock::local_offset(secs));
    format!("{} {}", &local[..10], &local[11..16])
}

/// `synced (\d{4}-\d\d-\d\d(?: \d\d:\d\d)?)`: the date WORK.md says it synced.
fn synced_in(text: &str) -> Option<String> {
    let shape = |s: &str, pattern: &str| {
        s.len() >= pattern.len()
            && s.bytes().zip(pattern.bytes()).all(|(b, p)| match p {
                b'9' => b.is_ascii_digit(),
                _ => b == p,
            })
    };
    text.match_indices("synced ").find_map(|(at, word)| {
        let rest = &text[at + word.len()..];
        shape(rest, "9999-99-99").then(|| {
            let with_time = shape(&rest[10..], " 99:99");
            rest[..if with_time { 16 } else { 10 }].to_string()
        })
    })
}

impl Planning {
    /// Steps 1–6 from the story folder: the exports, a briefing, WORK.md and its sections; and the steps a session was
    /// seen doing (`seen`). A brief not written is skipped once a later step is done.
    pub fn read(
        facts: &dyn Facts,
        folder: &Path,
        story_key: &str,
        work_text: &str,
        work: Option<&Work>,
        started: bool,
        seen: &[String],
    ) -> Planning {
        let names: BTreeSet<String> = facts
            .list(folder)
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.name)
            .collect();
        let have = |f: &str| names.contains(f);
        let secs: Vec<String> = work.map_or_else(Vec::new, |w| {
            w.sections.iter().map(|s| s.to_lowercase()).collect()
        });
        let has = |p: &str| secs.iter().any(|s| s.starts_with(p));
        let xmls = names.iter().filter(|f| f.ends_with(".xml")).count();
        let story_xml = format!("{story_key}.xml");
        let mut synced = synced_in(work_text).unwrap_or_default();
        if synced.is_empty() && have(&story_xml) {
            if let Some(ms) = facts.mtime(&folder.join(&story_xml)).filter(|ms| *ms != 0) {
                synced = stamp(ms);
            }
        }
        let saw = |step: &str| seen.iter().any(|s| s == step);
        let briefed = have("BRIEFING.md");
        let lower = work_text.to_lowercase();
        let checked = lower.contains("architecture checked");
        let surveyed =
            lower.contains("already in the repo") || Words::has_word(&lower, "survey", true);
        let state = |done: bool| {
            if done {
                StepState::Done
            } else {
                StepState::Todo
            }
        };
        let step = |name: &str, state: StepState, fact: &str| Step {
            name: name.into(),
            state,
            fact: fact.into(),
        };
        let read_fact = if synced.is_empty() {
            "No export yet. Run the jira-ticket skill.".to_string()
        } else {
            format!("{xmls} XML exports, synced {synced}")
        };
        let brief_fact = if briefed {
            "BRIEFING.md"
        } else if started {
            "skipped"
        } else if saw("Brief") {
            "briefing"
        } else {
            "only when the ticket is not obvious"
        };
        let mut steps = vec![
            step("Read", state(have(&story_xml)), &read_fact),
            step(
                "Brief",
                state(briefed || started || saw("Brief")),
                brief_fact,
            ),
            step(
                "Architecture",
                state(checked || briefed || started || saw("Architecture")),
                if saw("Architecture") && !checked {
                    "checked"
                } else {
                    ""
                },
            ),
            step("Survey", state(surveyed || briefed || started), ""),
            step(
                "Order",
                state(secs.iter().any(|s| s.contains("build order")) || started),
                "WORK.md build order",
            ),
            step(
                "WORK.md",
                state(work.is_some() && ((has("done") && has("todo")) || started)),
                if work.is_some() {
                    "Done, In progress, Todo"
                } else {
                    "not written yet"
                },
            ),
        ];
        if steps[1].state == StepState::Todo
            && steps[2..].iter().any(|s| s.state == StepState::Done)
        {
            steps[1] = step("Brief", StepState::Done, "skipped");
        }
        Planning {
            done: steps.iter().all(|s| s.state == StepState::Done),
            steps,
        }
    }
}

#[cfg(test)]
#[path = "tests/acceptance.rs"]
mod tests;
