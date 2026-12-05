use super::*;
use std::fmt::Write as _;

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn the_flags_are_read_and_the_project_defaults_to_pr_watch() {
    assert_eq!(
        flags(&[]),
        Flags {
            project: "pr-watch".into(),
            ..Flags::default()
        }
    );
    let f = flags(&words(&[
        "--quiet",
        "--project",
        "k",
        "--dir",
        "/d",
        "--only",
        "a.ts,b.ts",
    ]));
    assert_eq!(
        (f.quiet, f.project.as_str(), f.dir.as_deref(), f.only),
        (true, "k", Some("/d"), words(&["a.ts", "b.ts"]))
    );
}

#[test]
fn the_cli_answer_is_read_from_its_first_brace() {
    let v = json_from("logged in as x\n{\"token\":\"abc\"} trailing").unwrap();
    assert_eq!(v["token"], "abc");
    assert!(json_from("no json").is_none());
}

#[test]
fn a_failed_scan_prints_its_first_error_and_the_last_five_else_the_last_twenty() {
    let with_error = "a\nERROR first\nc\nd\ne\nf\ng\nh";
    assert_eq!(
        failure_lines(with_error),
        words(&["ERROR first", "d", "e", "f", "g", "h"])
    );
    let long: String = (1..=30).fold(String::new(), |mut out, n| {
        let _ = writeln!(out, "line {n}");
        out
    });
    let tail = failure_lines(&long);
    assert_eq!(
        (tail.len(), tail[0].as_str(), tail[19].as_str()),
        (20, "line 11", "line 30")
    );
}
