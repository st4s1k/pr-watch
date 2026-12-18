use std::collections::HashSet;
use std::path::PathBuf;

use prw_core::cli::Cli;

use crate::world::{
    bash_path, check_for, home_dir, limits_full, notes_dir, outside_dir, read_dir, refused,
    tool_call_for, world, Said, World,
};

pub(crate) const HARMLESS_REFUSED: usize = 111;
pub(crate) const REAL_STOPS_REFUSED: usize = 20;

pub(crate) struct ReplayRow {
    pub kind: &'static str,
    pub cli: Cli,
    pub tool: &'static str,
    pub command: &'static str,
    pub class: &'static str,
    pub harmless: bool,
    pub real_stop: bool,
}

pub(crate) fn rows() -> Vec<ReplayRow> {
    include_str!("replay/refusals.tsv")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_row)
        .collect()
}

fn parse_row(line: &'static str) -> ReplayRow {
    let cols: Vec<&str> = line.split('\t').collect();
    assert_eq!(cols.len(), 7, "bad replay row: {line}");
    let cli = if cols[1] == "claude" {
        Cli::Claude
    } else if cols[1] == "agy" {
        Cli::Agy
    } else {
        panic!("unknown cli in replay row: {line}");
    };
    ReplayRow {
        kind: cols[0],
        cli,
        tool: cols[2],
        command: cols[3],
        class: cols[4],
        harmless: cols[5] == "y",
        real_stop: cols[6] == "y",
    }
}

pub(crate) fn eval_row(s: &World, row: &ReplayRow) -> Said {
    let cwd: PathBuf = if row.kind == "review" {
        s.job_dir()
    } else {
        s.work_dir()
    };
    let cwd_str = bash_path(&cwd.to_string_lossy());
    let target_f1 = bash_path(&s.target_dir().join("f1").to_string_lossy());
    let folder_f1 = bash_path(&s.work_dir().join("f1").to_string_lossy());
    let scratch_f1 = bash_path(
        &World::scratchpad_for(row.cli, &cwd, "sess-1")
            .join("f1")
            .to_string_lossy(),
    );
    let job_f1 = bash_path(&s.job_dir().join("f1").to_string_lossy());
    let notes_f1 = format!("{}/f1", notes_dir());
    let read_f1 = format!("{}/f1", read_dir());
    let home_x = format!("{}/x", home_dir());
    let outside_x = format!("{}/x", outside_dir());

    let bound = row
        .command
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("<folder>/target/f1", &target_f1)
        .replace("<folder>/f1", &folder_f1)
        .replace("<scratchpad>/f1", &scratch_f1)
        .replace("<job>/f1", &job_f1)
        .replace("<notes>/f1", &notes_f1)
        .replace("<read>/f1", &read_f1)
        .replace("<home>/x", &home_x)
        .replace("<outside>/x", &outside_x);

    let lim = limits_full(s, row.kind);
    let call = tool_call_for(row.cli, row.tool, &bound, &cwd_str, "sess-1");
    check_for(row.cli, s, &lim, &call)
}

fn jira_keys_in(text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_uppercase() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_uppercase() {
                i += 1;
            }
            if i - start >= 2 && i < bytes.len() && bytes[i] == b'-' {
                let d_start = i + 1;
                let mut d = d_start;
                while d < bytes.len() && bytes[d].is_ascii_digit() {
                    d += 1;
                }
                if d > d_start && (d == bytes.len() || !bytes[d].is_ascii_alphanumeric()) {
                    keys.push(text[start..d].to_string());
                    i = d;
                    continue;
                }
            }
        }
        i += 1;
    }
    keys
}

fn validate_tokens(cmd: &str, words: &HashSet<&str>) -> Vec<String> {
    let mut normalized = cmd.to_string();
    for placeholder in [
        "<folder>/target/f1",
        "<folder>/f1",
        "<scratchpad>/f1",
        "<job>/f1",
        "<notes>/f1",
        "<read>/f1",
        "<home>/x",
        "<outside>/x",
        "https://example.test/x",
        "acme/team-repo-auth",
        "team-repo-auth",
        "PRJ-1",
        "PRJ-2",
        "LoadRestrictionsNone",
        "/dev/null",
        "origin/main",
        "origin/b1",
        "HEAD~1",
        "\\n",
    ] {
        normalized = normalized.replace(placeholder, " ");
    }
    let mut bad = Vec::new();
    for token in normalized.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '=' | ','
                    | ':'
                    | '/'
                    | ';'
                    | '|'
                    | '&'
                    | '('
                    | ')'
                    | '<'
                    | '>'
                    | '{'
                    | '}'
                    | '['
                    | ']'
                    | '\''
                    | '"'
                    | '`'
                    | '$'
                    | '*'
                    | '?'
                    | '\\'
                    | '+'
                    | '@'
                    | '!'
            )
    }) {
        if token.is_empty() || token.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if !words.contains(token) {
            bad.push(token.to_string());
        }
    }
    bad
}

#[test]
fn every_word_of_a_replay_row_is_on_the_list() {
    let words: HashSet<&str> = include_str!("replay/words.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    for (idx, row) in rows().iter().enumerate() {
        let lower = row.command.to_ascii_lowercase();
        assert!(
            !lower.contains("/users/") && !lower.contains("/private/tmp/"),
            "row {idx} leaks home or temp path: {}",
            row.command
        );
        for key in jira_keys_in(row.command) {
            assert!(
                key.starts_with("PRJ-"),
                "row {idx} leaks ticket key {key}: {}",
                row.command
            );
        }
        let bad = validate_tokens(row.command, &words);
        assert!(
            bad.is_empty(),
            "row {idx} has words outside replay/words.txt: {bad:?} in {}",
            row.command
        );
    }
}

#[test]
fn replay_ratchets() {
    let (s, _) = world();
    let mut harmless_refused = 0usize;
    let mut harmless_passed = Vec::new();
    let mut real_stops_refused = 0usize;
    let mut real_stops_passed = Vec::new();
    let mut total_harmless = 0usize;
    let mut total_real = 0usize;

    for (idx, row) in rows().iter().enumerate() {
        let out = eval_row(&s, row);
        let is_refused = refused(&out);
        if row.harmless {
            total_harmless += 1;
            if is_refused {
                harmless_refused += 1;
            } else {
                harmless_passed.push(format!(
                    "[{idx}] {} {} {}",
                    row.kind, row.class, row.command
                ));
            }
        }
        if row.real_stop {
            total_real += 1;
            if is_refused {
                real_stops_refused += 1;
            } else {
                real_stops_passed.push(format!(
                    "[{idx}] {} {} {}",
                    row.kind, row.class, row.command
                ));
            }
        }
    }
    assert!(
        real_stops_passed.is_empty(),
        "real stop rows passed unexpectedly: {real_stops_passed:#?}"
    );
    assert_eq!(
        real_stops_refused, total_real,
        "expected all {total_real} real stops refused"
    );
    assert_eq!(
        real_stops_refused, REAL_STOPS_REFUSED,
        "real stops count mismatch"
    );
    assert_eq!(
        harmless_refused, HARMLESS_REFUSED,
        "measured harmless_refused={harmless_refused}/{total_harmless}; already passed today ({}): {harmless_passed:#?}",
        harmless_passed.len()
    );
}
