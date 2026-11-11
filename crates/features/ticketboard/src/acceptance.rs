//! Where each acceptance criterion stands, grouped by state: from WORK.md's Acceptance table (which test proves it, in
//! which subtask, read against that subtask's PR, its CI and the code), or on older files from the AC items in Todo and
//! the build order's lines. And the planning steps 1–6 from the story folder.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use prw_core::clock;

use crate::facts::Facts;
use crate::model::{Step, StepState, Tone};
use crate::subtask::Subtask;
use crate::words::{first_clause, has_word};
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
    pub fn from_table(facts: &dyn Facts, rows: &[AcRow], subs: &[Subtask]) -> Acceptance {
        let by_key = home_rows(subs);
        let mut groups = Groups::default();
        let mut met: BTreeSet<u32> = BTreeSet::new();
        let mut nfrs: Vec<(Group, &str)> = Vec::new();
        for r in rows {
            let s = by_key.get(r.story.as_str()).copied();
            let main = s.and_then(|s| s.prs.iter().find(|p| !p.follow));
            let merged =
                s.is_some_and(|s| s.group == "merged" || main.is_some_and(|p| p.state == "MERGED"));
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
    pub fn from_items(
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
                let text = first_clause(&rest);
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
    if s.group == "merged" {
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
        let surveyed = lower.contains("already in the repo") || has_word(&lower, "survey", true);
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
mod tests {
    use serde_json::{json, Value};

    use super::{split_ac, synced_in};
    use crate::board::{board, planned_board};
    use crate::fake::{Fake, STORY, WORK};

    fn groups(fake: &Fake, key: &str) -> Vec<(String, String, String)> {
        board(fake, key)
            .acceptance
            .groups
            .into_iter()
            .map(|g| (g.mark, g.acs, g.what))
            .collect()
    }

    #[test]
    fn the_build_order_may_sit_under_another_heading_a_started_subtask_puts_planning_behind_it() {
        let moved = Fake::new_ticket().edit(WORK, |t| {
            t.replace("## Build order", "## Subtasks (build order top to bottom)")
        });
        let order = &board(&moved, "ABC-100").planning.steps[4];
        assert_eq!((order.name.as_str(), order.state.word()), ("Order", "done"));
        let b = board(&Fake::edited(&[("## Build order", "## Order of work")]), "");
        assert!(b.planning.done);
        assert_eq!(
            b.next,
            "Wait for CI on PR #152, then for its review (ABC-102)"
        );
    }

    #[test]
    fn one_item_may_cover_several_acs_the_acs_with_no_item_follow_the_build_order_line_that_covers_them(
    ) {
        let a = board(
            &Fake::edited(&[("- [ ] AC 2: first issue", "- [x] AC 2 and AC 3 first issue")]),
            "",
        )
        .acceptance;
        assert_eq!((a.met, a.groups[0].acs.as_str()), (2, "AC 2–3"));
        let no_items = Fake::new().edit(WORK, |t| {
            let kept: Vec<&str> = t
                .split('\n')
                .filter(|l| !l.starts_with("- [ ] AC "))
                .collect();
            kept.join("\n").replace(
                "3. **ABC-103** last: tests on the ACs;",
                "3. **ABC-103** last: tests for AC 1–6;",
            )
        });
        let a = board(&no_items, "").acceptance;
        let what: Vec<_> = a
            .groups
            .iter()
            .map(|g| (g.acs.as_str(), g.what.as_str()))
            .collect();
        assert_eq!(
            (a.met, what),
            (0, vec![("AC 1–6", "tests drafted in ABC-103")])
        );
        let mut prs: Value = Fake::new().fact("prs");
        prs["feature/ABC-103"] = json!({"number": 153, "state": "OPEN", "baseRefName": "feature/ABC-102", "headRefOid": "x",
            "title": "[ABC-103] Tests", "url": "https://github.example/acme/acme-invoices/pull/153"});
        let open = no_items.with(json!({"prs": prs.clone()}), Value::Null);
        let shown: Vec<_> = groups(&open, "");
        assert_eq!(
            shown,
            [(
                "◐".to_string(),
                "AC 1–6".to_string(),
                "in review in ABC-103 (#153)".to_string()
            )]
        );
        prs["feature/ABC-103"]["state"] = json!("MERGED");
        let a = board(&no_items.with(json!({"prs": prs}), Value::Null), "").acceptance;
        assert_eq!((a.met, a.groups[0].what.as_str()), (6, "met in ABC-103"));
    }

    const TABLE: &str = "## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | schema declares the field | `RevisionSchemaTest#declaresOptionalRevision` | ABC-103 |
| 2 | first issue carries 0 | `InvoiceIssuedIT#firstIssueCarriesZero` | ABC-102 |
| 3 | correction republishes with 1 | `InvoiceIssuedIT#correctionCarriesOne`, `IssuedInvoiceTest#keepsRevision` | ABC-102 |
| 4 | replay publishes nothing | — | ABC-103 |
| 5 | sequence is the version | `InvoiceIssuedIT#sequenceIsVersion` | ABC-102 |
| 6 | unsettle consumes a revision | ignored: Phase 2 | — |

## Decisions";

    const TESTS: [&str; 4] = [
        "RevisionSchemaTest#declaresOptionalRevision",
        "InvoiceIssuedIT#firstIssueCarriesZero",
        "InvoiceIssuedIT#correctionCarriesOne",
        "IssuedInvoiceTest#keepsRevision",
    ];

    type Seen = (usize, u32, Vec<(String, String, String)>);

    fn acc(story: &Fake, more: Value) -> Seen {
        let fake = story
            .with(json!({"tests": TESTS}), Value::Null)
            .with(more, Value::Null);
        let a = board(&fake, "").acceptance;
        let seen = a
            .groups
            .into_iter()
            .map(|g| (g.state, g.acs, g.what))
            .collect();
        (a.met, a.total, seen)
    }

    fn row(state: &str, acs: &str, what: &str) -> (String, String, String) {
        (state.into(), acs.into(), what.into())
    }

    #[test]
    fn the_acceptance_table_gives_each_ac_its_state() {
        let story = Fake::edited(&[("## Decisions", TABLE)]);
        let (met, total, seen) = acc(&story, json!({}));
        assert_eq!((met, total), (0, 5));
        assert_eq!(
            seen,
            [
                row("running", "AC 2–3", "in ABC-102 (#152), CI running"),
                row(
                    "missing",
                    "AC 5",
                    "test not found: InvoiceIssuedIT#sequenceIsVersion"
                ),
                row("drafted", "AC 1", "tests drafted in ABC-103"),
                row("untested", "AC 4", "no test named yet (ABC-103)"),
                row("ignored", "AC 6", "ignored: Phase 2")
            ]
        );
        assert_eq!(
            acc(&story, json!({"runs": {}})).2[0],
            row("tested", "AC 2–3", "tested in ABC-102 (#152), CI passed")
        );
        let failed = json!({"feature/ABC-102": [{"databaseId": 1, "status": "completed", "conclusion": "failure",
            "workflowName": "ci", "headSha": "637f1c83", "event": "workflow_dispatch"}]});
        assert_eq!(
            acc(&story, json!({"runs": failed})).2[0],
            row("failing", "AC 2–3", "CI failed in ABC-102 (#152)")
        );
        let mut prs: Value = Fake::new().fact("prs");
        prs["feature/ABC-102"]["state"] = json!("MERGED");
        let (met, total, seen) = acc(&story, json!({"prs": prs}));
        assert_eq!(
            (met, total, seen[0].clone()),
            (2, 5, row("met", "AC 2–3", "met in ABC-102 (#152)"))
        );
    }

    #[test]
    fn an_nfr_row_is_listed_under_the_acs() {
        let table = "## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | schema declares the field | `RevisionSchemaTest#declaresOptionalRevision` | ABC-103 |
| NFR latency | one sweep under a second | `InvoiceIssuedIT#firstIssueCarriesZero` | ABC-102 |

## Decisions";
        let (_, total, seen) = acc(&Fake::edited(&[("## Decisions", table)]), json!({}));
        assert_eq!(
            (total, seen),
            (
                1,
                vec![
                    row("drafted", "AC 1", "tests drafted in ABC-103"),
                    row("running", "NFR latency", "in ABC-102 (#152), CI running")
                ]
            )
        );
    }

    fn fresh() -> Fake {
        Fake::new_ticket().with(
            Value::Null,
            json!({format!("{STORY}/WORK.md"): null, format!("{STORY}/BRIEFING.md"): null}),
        )
    }

    #[test]
    fn nested_folders_are_found_before_work_md_the_board_shows_planning() {
        let b = board(&fresh(), "ABC-100");
        let states: Vec<_> = b.planning.steps.iter().map(|s| s.state.word()).collect();
        assert_eq!(states, ["done", "todo", "todo", "todo", "todo", "todo"]);
        // the brief is only for a ticket not obvious
        assert_eq!(
            (b.planning.done, b.story.title.as_str(), b.next.as_str()),
            (
                false,
                "InvoiceIssued Reports the Revision It Reflects",
                "Check the architecture"
            )
        );
        let titles: Vec<_> = b.subtasks.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Schema dry-run and optional revision in InvoiceIssued",
                "Publish revision from invoices.revision",
                "Tests: revision reporting and non-ordering"
            ]
        );
    }

    #[test]
    fn a_planning_step_a_session_was_seen_doing_is_done_before_work_md_says_so_a_brief_not_written_is_then_skipped(
    ) {
        let seen = |steps: &[&str]| {
            planned_board(
                &fresh(),
                "ABC-100",
                &steps.iter().map(ToString::to_string).collect::<Vec<_>>(),
            )
        };
        let b = seen(&["Architecture"]);
        let middle: Vec<_> = b.planning.steps[1..4]
            .iter()
            .map(|s| (s.name.as_str(), s.state.word(), s.fact.as_str()))
            .collect();
        assert_eq!(
            middle,
            [
                ("Brief", "done", "skipped"),
                ("Architecture", "done", "checked"),
                ("Survey", "todo", "")
            ]
        );
        assert_eq!(b.next, "Survey the repo");
        let briefing = seen(&["Brief"]); // the briefing skill loaded, BRIEFING.md not written yet
        assert_eq!(
            (
                briefing.planning.steps[1].fact.as_str(),
                briefing.next.as_str()
            ),
            ("briefing", "Check the architecture")
        );
    }

    #[test]
    fn an_ac_line_splits_into_its_note_and_its_words() {
        let split = split_ac;
        assert_eq!(
            split("AC 2 (needs release): wait for it"),
            (Some("needs release".into()), "wait for it".into())
        );
        assert_eq!(split("AC 12: first issue"), (None, "first issue".into()));
        assert_eq!(split("AC x"), (None, "AC x".into()));
        assert_eq!(split("AC 3 (open"), (None, "(open".into()));
    }

    #[test]
    fn a_synced_date_is_read_with_or_without_its_time() {
        assert_eq!(
            synced_in("synced 2026-11-05 09:30 by"),
            Some("2026-11-05 09:30".into())
        );
        assert_eq!(synced_in("synced 2026-11-05."), Some("2026-11-05".into()));
        assert_eq!(synced_in("synced 26-11-05"), None);
        assert_eq!(
            synced_in("unsynced x synced 2026-01-02"),
            Some("2026-01-02".into())
        );
    }

    #[test]
    fn on_a_tie_the_build_order_line_that_comes_first_covers_the_acs() {
        let reordered = Fake::new().edit(WORK, |t| {
            let kept: Vec<&str> = t.split('\n').filter(|l| !l.starts_with("- [ ] AC ")).collect();
            kept.join("\n")
                .replace("1. **ABC-101** first: channel out now, because the release gates the AC 1 test.", "1. **ABC-103** first: tests for AC 1–6.")
                .replace("2. **ABC-102**: the field on the event, filled from the row on both paths. No code blocker.", "2. **ABC-102**: covers AC 1–6.")
                .replace("3. **ABC-103** last: tests on the ACs; bumps `schemas` to the release for the schema test.", "3. **ABC-101** last: out.")
        });
        let shown = groups(&reordered, "");
        assert_eq!(
            shown,
            [(
                "◐".to_string(),
                "AC 1–6".to_string(),
                "tests drafted in ABC-103".to_string()
            )]
        );
    }
}
