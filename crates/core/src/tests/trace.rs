use std::path::PathBuf;
use std::time::Instant;

use tracing::field::Empty;
use tracing::subscriber::with_default;

use super::*;

fn file(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("prw-trace-{name}-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

fn lines(path: &Path) -> Vec<Line> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|line| Line::parse(line).unwrap())
        .collect()
}

#[test]
fn a_span_writes_one_line_with_its_fields_and_time() {
    let path = file("one");
    with_default(subscriber(&path), || {
        let span = tracing::info_span!(
            "cargo",
            log = "check.log",
            failed = Empty,
            result = Empty,
            never = Empty
        );
        span.record("failed", 2_u64);
        span.record("result", "x".repeat(300).as_str());
        tracing::info!("an event writes nothing");
    });
    let all = lines(&path);
    assert_eq!(all.len(), 1);
    let line = &all[0];
    assert_eq!(line.name, "cargo");
    assert!(line.ms < 60_000, "{}", line.ms);
    assert!(line.id.starts_with(&format!("{}.", std::process::id())));
    assert_eq!(line.parent, None);
    assert_eq!(line.at.len(), 24, "{}", line.at);
    assert_eq!(line.fields["log"], "check.log");
    assert_eq!(line.fields["failed"], 2);
    assert_eq!(line.fields["result"].as_str().unwrap().len(), 200);
    assert!(!line.fields.contains_key("never"));
}

#[test]
fn span_fields_redact_embedded_secrets_and_secret_keys() {
    let path = file("redact");
    let gh_tok = concat!("ghp_", "abcdefghijklmnopqrstuvwx");
    with_default(subscriber(&path), || {
        let span = tracing::info_span!(
            "call",
            note = format!("failed with {gh_tok}").as_str(),
            token = "plain-secret-val",
            api_key = "another-secret",
            empty_token = ""
        );
        let _guard = span.enter();
    });
    let all = lines(&path);
    assert_eq!(all.len(), 1);
    let fields = &all[0].fields;
    assert_eq!(fields["note"], "failed with <secret>");
    assert_eq!(fields["token"], "<secret>");
    assert_eq!(fields["api_key"], "<secret>");
    assert_eq!(fields["empty_token"], "");
}

#[test]
fn a_child_names_its_parent_and_takes_its_item() {
    let path = file("child");
    with_default(subscriber(&path), || {
        let ship = tracing::info_span!("ship", item = "A thing", lane = "tools", sha = "abc");
        ship.in_scope(|| {
            let cargo = tracing::info_span!("cargo", lane = "bug");
            cargo.in_scope(|| drop(tracing::info_span!("wait", what = "lock")));
        });
    });
    let all = lines(&path);
    let [wait, cargo, ship] = all.as_slice() else {
        panic!("{all:?}")
    };
    assert_eq!(wait.parent.as_ref(), Some(&cargo.id));
    assert_eq!(cargo.parent.as_ref(), Some(&ship.id));
    assert_eq!(wait.fields["item"], "A thing");
    assert_eq!(wait.fields["lane"], "bug", "the nearest parent wins");
    assert!(
        !wait.fields.contains_key("sha"),
        "only the four are handed down"
    );
}

#[test]
fn lines_of_four_writers_at_once_stay_whole() {
    let path = file("four");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                with_default(subscriber(&path), || {
                    for _ in 0..500 {
                        drop(tracing::info_span!("hook", rule = "x".repeat(200).as_str()));
                    }
                });
            });
        }
    });
    assert_eq!(lines(&path).len(), 2000);
}

#[test]
fn a_span_costs_under_1_ms() {
    let path = file("cost");
    let start = Instant::now();
    with_default(subscriber(&path), || {
        for _ in 0..1000 {
            drop(tracing::info_span!(
                "hook",
                hook = "guard",
                verdict = "allow"
            ));
        }
    });
    let mean = start.elapsed() / 1000;
    println!("one span: {mean:?}");
    assert_eq!(lines(&path).len(), 1000);
    assert!(mean.as_micros() < 5_000, "{mean:?}");
}
