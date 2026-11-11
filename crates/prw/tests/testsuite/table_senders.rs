//! Every row of the PR and ticket tables (`pr`, `item`, `step`, `question`) has a sender, and every sender names a
//! row. `TableDef::check` reads a table against itself; this test reads it against the code that sends its moves. It
//! reports what it finds and fixes nothing: a word with no sender waits for one that never comes (two PRs sat in
//! Fixing over an hour), and a sender with no row is a parked key at run time.
//!
//! How a sender is found (a future sender is found by the same rule):
//! - A sender file is a source file under `crates/` outside its tests that calls the door: `call.send(`,
//!   `move_as(`, `.press(`, `.advance(` (a machine's `advance(event, who)`, the ticket's or an item's) or `.enter(`
//!   (a PR into a state). A file that defines a table (`pub fn table()`) is not one. A typed event (`PrEvent::Word`,
//!   `StepEvent::Word`, `ItemEvent::Word`, `QuestionEvent::Word`) stands in its text for the quoted word it keeps.
//! - A row has a sender when its event is a quoted word in a sender file (a `Call` with `event: "word"`, a step
//!   word, a move by name), or, for the `pr` table, when the lookup of `PullRequest::enter` picks it: for each `who`
//!   of the row that some `.enter(` file sends as (a `Who::You`, `Who::App`, `Who::Check` or `Who::Session(` in a file
//!   that calls `.enter(`), `flow::event(from, to, who)` or else `PrEvent::entering(to)` is the row's event.
//! - A sender names a word when it is the quoted event of a `Call { tbl, event: "word" }` or the first quoted word
//!   of a ticket's `.advance((conn, reg), (`, `.move_as((conn, reg), (`, `.press((conn, reg), ` or its own
//!   `self.machine.advance(` (spaces ignored), or a typed event among the arguments of an `.advance(`, up to its
//!   first `)`; the table is the `tbl` of the Call, the table of the function or the table of the event's type.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::state::{Event, State};
use prw_core::table::{Registry, TableDef, Who};
use prw_pr::event::PrEvent;
use prw_pr::flow;
use prw_pr::item::ItemEvent;
use prw_pr::pr::Pr;
use prw_tickets::event::StepEvent;
use prw_tickets::question::QuestionEvent;

const TABLES: [&str; 4] = ["pr", "item", "step", "question"];

/// The calls that move a PR through `PullRequest::enter`: it, and the methods that name where it goes.
const ENTERS: [&str; 4] = [".enter(", ".fall_behind(", ".fix_again(", ".start_review("];

/// Rows kept with no sender, and senders kept with no row. Each is (table, word, reason). The build of 2026-11-08
/// put here what the test found and did not fix (the maintainer: report them, one topic or item each). A word that
/// gets a sender, or a sender that gets its row, fails the test until its line is taken off.
const KEPT: &[(&str, &str, &str)] = &[
    (
        "pr",
        "fixes_staged_push",
        "Fixing to Pushing is the session's word only; the done of a fix goes by `next()` to Staged, and no advance is sent as a session",
    ),
    (
        "pr",
        "solved",
        "Conflicts with main to In review is the session's word only; the done of a conflict session goes by `next()`, sent as the app",
    ),
    (
        "pr",
        "new_head",
        "three picks (from Behind main, Check failing, Pushing) lose the lookup to the row before them in the same from and to (`rebased`, `fixed`, `pushed`)",
    ),
    (
        "pr",
        "push_held",
        "Pushing to Staged loses the lookup to `newer_fix`, the row before it in the same from and to",
    ),
    (
        "step",
        "changes",
        "Plan ready to Planning by a session: no code sends it; it only looked sent while door.rs, which quotes the word \"changes\" for its fold, counted as a sender file",
    ),
    (
        "step",
        "change_asked",
        "Pr to Build by a session: no step word and no code sends it (a PR change is asked on the PR table)",
    ),
    (
        "step",
        "late",
        "Finishing to Over by the check: nothing sends it, so a ticket never goes Over",
    ),
    (
        "step",
        "finished_late",
        "Over to Done by a session: needs `late` first, so it has no sender either",
    ),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// The typed events of the four tables: (the name in the code, its table, the word it keeps), as
/// (`ItemEvent::Carried`, `item`, `carried`).
fn typed() -> Vec<(String, &'static str, &'static str)> {
    fn of<E: Event>(table: &'static str, name: &str) -> Vec<(String, &'static str, &'static str)> {
        E::ALL
            .iter()
            .map(|event| (format!("{name}::{event:?}"), table, event.word()))
            .collect()
    }
    let mut events = [
        of::<PrEvent>("pr", "PrEvent"),
        of::<StepEvent>("step", "StepEvent"),
        of::<ItemEvent>("item", "ItemEvent"),
        of::<QuestionEvent>("question", "QuestionEvent"),
    ]
    .concat();
    // the longer names first: `PrEvent::FixesStagedPush` before `PrEvent::FixesStaged`
    events.sort_by_key(|(name, ..)| std::cmp::Reverse(name.len()));
    events
}

/// The text of a source file before its tests, comment lines out.
fn source_of(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap();
    let text = text.split("#[cfg(test)]").next().unwrap_or_default();
    let mut code = String::new();
    for line in text
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
    {
        code.push_str(line);
        code.push('\n');
    }
    code
}

/// The source of a file, each typed event as the quoted word it keeps.
fn code_of(path: &Path) -> String {
    let mut code = source_of(path);
    for (name, _, word) in typed() {
        code = code.replace(&name, &format!("\"{word}\""));
    }
    code
}

/// Every source file that sends a move: (its name, its code).
fn senders() -> Vec<(String, String)> {
    let mut files = Vec::new();
    rust_files(&root(), &mut files);
    files.sort();
    files
        .iter()
        .filter(|path| path.components().any(|part| part.as_os_str() == "src"))
        .map(|path| (path.strip_prefix(root()).unwrap(), code_of(path)))
        .filter(|(_, code)| {
            !code.contains("pub fn table() -> TableDef")
                && ["call.send(", ".press(", "move_as(", ".advance("]
                    .iter()
                    .chain(ENTERS.iter())
                    .any(|call| code.contains(call))
        })
        .map(|(path, code)| (path.display().to_string(), code))
        .collect()
}

/// The quoted words of a text.
fn quoted(text: &str) -> Vec<&str> {
    text.split('"').skip(1).step_by(2).collect()
}

/// The sender sites that name an event: (table, word, file).
fn named(files: &[(String, String)]) -> Vec<(&'static str, String, String)> {
    let by_function = [
        (".advance((conn, reg), (", "step"),
        (".move_as((conn, reg), (", "step"),
        (".press((conn, reg), ", "step"),
        ("self.machine.advance(", "step"),
    ];
    let typed = typed();
    let by_tbl = [
        ("PR", "pr"),
        ("ITEM", "item"),
        ("TABLE", "step"),
        ("\"step\"", "step"),
        ("\"question\"", "question"),
    ];
    let mut sites = Vec::new();
    for (file, code) in files {
        let flat: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        for (call, table) in by_function {
            let call: String = call.chars().filter(|c| !c.is_whitespace()).collect();
            for part in flat.split(call.as_str()).skip(1) {
                let tuple = part.split(')').next().unwrap_or_default();
                if let Some(word) = quoted(tuple).first() {
                    sites.push((table, word.to_string(), file.clone()));
                }
            }
        }
        let source: String = source_of(&root().join(file))
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        for part in source.split(".advance(").skip(1) {
            let args = part.split(')').next().unwrap_or_default();
            let event = typed.iter().find(|(name, ..)| args.contains(name.as_str()));
            if let Some((_, table, word)) = event {
                sites.push((table, word.to_string(), file.clone()));
            }
        }
        for part in code.split("Call {").skip(1) {
            let block = part.split('}').next().unwrap_or_default();
            let field = |name: &str| {
                block
                    .split(name)
                    .nth(1)
                    .map(|rest| rest.split(',').next().unwrap_or_default().trim())
            };
            let table = field("tbl:").and_then(|tbl| {
                by_tbl
                    .iter()
                    .find(|(name, _)| *name == tbl)
                    .map(|(_, table)| *table)
            });
            let word = field("event:").and_then(|event| quoted(event).first().copied());
            if let (Some(table), Some(word)) = (table, word) {
                sites.push((table, word.to_string(), file.clone()));
            }
        }
    }
    sites
}

/// The `who`s a file that calls `.enter(` names.
fn entered_as(files: &[(String, String)]) -> Vec<Who<'static>> {
    [
        (Who::You, "Who::You"),
        (Who::App, "Who::App"),
        (Who::Check, "Who::Check"),
        (Who::ANY_SESSION, "Who::Session("),
    ]
    .into_iter()
    .filter(|(_, name)| {
        files
            .iter()
            .any(|(_, code)| ENTERS.iter().any(|call| code.contains(call)) && code.contains(name))
    })
    .map(|(who, _)| who)
    .collect()
}

/// True when `PullRequest::enter` picks the row's event for one of its `who`s.
fn picked_by_lookup(
    table: &TableDef,
    (from, event, to): (&str, &str, &str),
    by: &[Who],
    sent_as: &[Who],
) -> bool {
    let Some(entering) = Pr::parse(to).map(PrEvent::entering) else {
        return false;
    };
    by.iter().filter(|who| sent_as.contains(who)).any(|&who| {
        flow::event(table, from, to, who)
            .unwrap_or(entering)
            .as_str()
            == event
    })
}

fn registry() -> Registry {
    let mut registry = Registry::default();
    prw_pr::register(&mut registry);
    prw_tickets::register(&mut registry);
    registry
}

/// What the test finds, one line each: `<table> · <word> · no sender` or `<table> · <word> · no row, sent in <file>`.
fn found() -> BTreeSet<(String, String, String)> {
    let registry = registry();
    let files = senders();
    let sent_as = entered_as(&files);
    let mut found = BTreeSet::new();
    for name in TABLES {
        let table = registry.table(name).unwrap();
        for row in &table.rows {
            let by_lookup = name == "pr"
                && row.from.is_some_and(|from| {
                    picked_by_lookup(table, (from, row.event, row.to), row.by, &sent_as)
                });
            let word = format!("\"{}\"", row.event);
            let by_name = files.iter().any(|(_, code)| code.contains(&word));
            if !by_lookup && !by_name {
                let from = row
                    .from
                    .map_or("first".into(), |from| format!("from {from}"));
                found.insert((
                    name.to_string(),
                    row.event.to_string(),
                    format!("no sender ({from})"),
                ));
            }
        }
    }
    for (name, word, file) in named(&files) {
        let table = registry.table(name).unwrap();
        if !table.rows.iter().any(|row| row.event == word) {
            found.insert((name.to_string(), word, format!("no row, sent in {file}")));
        }
    }
    found
}

#[test]
fn every_row_has_a_sender_and_every_sender_has_a_row() {
    let found = found();
    let kept: BTreeMap<(String, String), &str> = KEPT
        .iter()
        .map(|(table, word, why)| ((table.to_string(), word.to_string()), *why))
        .collect();
    let new: Vec<String> = found
        .iter()
        .filter(|(table, word, _)| !kept.contains_key(&(table.clone(), word.clone())))
        .map(|(table, word, what)| format!("{table} · {word} · {what}"))
        .collect();
    assert!(
        new.is_empty(),
        "rows and senders that do not meet (fix them, or list them in KEPT with a reason):\n{}",
        new.join("\n")
    );
    let stale: Vec<String> = kept
        .keys()
        .filter(|(table, word)| !found.iter().any(|(t, w, _)| t == table && w == word))
        .map(|(table, word)| format!("{table} · {word}"))
        .collect();
    assert!(
        stale.is_empty(),
        "KEPT lists a word that now has a sender or a row (take it off):\n{}",
        stale.join("\n")
    );
}

#[test]
fn the_rule_finds_the_senders_it_should() {
    let files = senders();
    let paths: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).collect();
    assert!(
        paths.iter().any(|p| p.ends_with("pr/src/pictures.rs")),
        "{paths:?}"
    );
    assert!(
        paths.iter().any(|p| p.ends_with("tickets/src/words.rs")),
        "{paths:?}"
    );
    assert!(
        !paths.iter().any(|p| p.ends_with("pr/src/pr.rs")),
        "a table file is no sender"
    );
    let sites = named(&files);
    assert!(sites.iter().any(|(t, w, _)| *t == "item" && w == "carried"));
    assert!(sites
        .iter()
        .any(|(t, w, _)| *t == "step" && w == "build_it"));
    assert!(sites.iter().any(|(t, w, _)| *t == "item" && w == "found"));
}
