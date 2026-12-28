use prw_errors::{ErrorLog, Occurrence, Record, Report};
use prw_store::keep::Keep;
use prw_store::store;
use prw_types::clock;
use serde_json::{json, Value};

use crate::error::Fault;
use crate::refused::Refused;
use crate::weekstats::{Example, Refusal, WeekStats};
use crate::world::{bash, limits, refused, week_records, world, World};
use crate::Error;

const WEDNESDAY: &str = "2026-12-16T12:00:00Z";
const NEXT_MONDAY: &str = "2026-12-21T12:00:00Z";

fn open_rows(s: &World) -> Vec<Record> {
    let conn = store::open(&s.state_dir.db()).unwrap();
    Record::list(&conn, false).unwrap()
}

fn only_open(s: &World) -> Record {
    let mut open = open_rows(s);
    assert_eq!(open.len(), 1, "{open:?}");
    open.remove(0)
}

fn refuse(s: &World, step: &str, line: &Error) {
    Refused {
        kind: "fix",
        call: &json!({"tool_name": "Bash", "tool_input": {"command": step}}),
        line,
        state_dir: Some(&s.state_dir),
    }
    .told(&ErrorLog);
}

fn kept_off(step: usize) -> Error {
    Error::KeptOff(format!("answer {step}"))
}

fn folder_name(step: usize) -> String {
    let letter = |at: usize| char::from(b'a' + u8::try_from(at % 26).unwrap());
    [letter(step / 26), letter(step)].iter().collect()
}

fn count_refusal(stats: &mut WeekStats, step: &str, line: &Error) {
    let Fault::Refusal(reason) = line.fault() else {
        panic!("expected refusal, got {line}");
    };
    let answer = line.to_string();
    let missing = line.missing();
    let refusal = Refusal {
        kind: "fix",
        step,
        answer: &answer,
        reason,
        missing: missing.as_deref(),
    };
    stats.count(&refusal, Example::of(&refusal));
}

fn unknown(program: &str) -> Error {
    Error::UnknownProgram {
        program: program.into(),
        message: format!("{program} is not known"),
    }
}

#[test]
fn three_refused_steps_are_one_row_with_each_step_and_its_answer() {
    let (s, folder) = world();
    clock::fix(WEDNESDAY);
    let fix = limits("fix", &folder, &[]);
    for command in ["git stash", "yq x", "cd sub"] {
        let said = bash(&s, &fix, &folder, command);
        assert!(refused(&said), "{command}: {}", said.err);
        let answer = said
            .err
            .trim()
            .trim_start_matches("PR Watch's guard: ")
            .trim_end_matches('.')
            .to_string();
        let detail = only_open(&s).detail.unwrap();
        assert!(
            detail.contains(&format!("fix session: {command}\n")),
            "{detail}"
        );
        assert!(detail.contains(&answer), "{answer}: {detail}");
    }
    let row = only_open(&s);
    assert_eq!(row.count, 3);
    assert_eq!(row.severity, "info");
    assert_eq!(row.notice, None, "the week's row is quiet");
    assert_eq!(row.message, "Steps the guard refused, week of 2026-12-14");
    let detail = row.detail.unwrap();
    assert!(detail.contains("Total: 3."), "{detail}");
    for command in ["git stash", "yq x", "cd sub"] {
        assert!(
            detail.contains(&format!("fix session: {command}\n")),
            "{detail}"
        );
    }
}

#[test]
fn the_same_step_five_times_is_one_example() {
    let (s, _) = world();
    clock::fix(WEDNESDAY);
    for _ in 0..5 {
        refuse(&s, "cd sub", &kept_off(1));
    }
    let row = only_open(&s);
    assert_eq!(row.count, 5);
    let detail = row.detail.unwrap();
    assert!(detail.contains("kept off 5"), "{detail}");
    assert_eq!(detail.matches("fix session: cd sub").count(), 1, "{detail}");
    assert!(!detail.contains("more"), "{detail}");
}

#[test]
fn the_newest_three_steps_of_a_reason_stay() {
    let (s, _) = world();
    clock::fix(WEDNESDAY);
    for step in [1, 2, 3, 1, 4] {
        refuse(&s, &format!("cd sub{step}"), &kept_off(step));
    }
    let detail = only_open(&s).detail.unwrap();
    let shown: Vec<&str> = detail
        .lines()
        .filter_map(|line| line.strip_prefix("- fix session: cd "))
        .collect();
    assert_eq!(shown, ["sub4", "sub1", "sub3"], "{detail}");
    assert!(detail.contains("1 more"), "{detail}");
}

#[test]
fn two_hundred_steps_stay_under_the_details_limit_and_say_how_many_more() {
    let mut stats = WeekStats::default();
    for step in 0..200 {
        count_refusal(
            &mut stats,
            &format!("cd {}", folder_name(step)),
            &kept_off(step),
        );
    }
    let detail = stats.detail();
    assert!(detail.starts_with("Total: 200."), "{detail}");
    assert!(detail.contains("197 more"), "{detail}");
}

#[test]
fn many_unknown_programs_show_the_most_frequent_first_and_stop_in_time() {
    let mut stats = WeekStats::default();
    let long = "x".repeat(300);
    for step in 0..200 {
        count_refusal(
            &mut stats,
            &format!("tool{step:03} {long}"),
            &unknown(&format!("tool{step:03}")),
        );
    }
    count_refusal(&mut stats, "tool150 again", &unknown("tool150"));
    let detail = stats.detail();
    assert!(detail.chars().count() <= 4000, "{detail}");
    assert!(detail.starts_with("Total: 201."), "{detail}");
    assert!(detail.contains("Missing: tool150 2, tool000 1"), "{detail}");
    let examples: Vec<&str> = detail
        .lines()
        .filter(|line| line.starts_with("- fix session: "))
        .collect();
    assert_eq!(examples[0], "- fix session: tool150 again", "{detail}");
    assert!(
        examples
            .iter()
            .all(|line| line.chars().count() <= "- fix session: ".len() + 200),
        "{detail}"
    );
    assert!(
        detail.contains(&format!("{} more", 201 - examples.len())),
        "{detail}"
    );
}

#[test]
fn unknown_programs_rank_most_frequent_first_through_the_database() {
    let (s, _) = world();
    clock::fix(WEDNESDAY);
    refuse(&s, "tool_a first", &unknown("tool_a"));
    refuse(&s, "tool_b first", &unknown("tool_b"));
    refuse(&s, "tool_b again", &unknown("tool_b"));

    let row = only_open(&s);
    assert_eq!(row.count, 3);
    let detail = row.detail.unwrap();
    assert!(detail.starts_with("Total: 3."), "{detail}");
    assert!(detail.contains("Missing: tool_b 2, tool_a 1"), "{detail}");
    let examples: Vec<&str> = detail
        .lines()
        .filter(|line| line.starts_with("- fix session: "))
        .collect();
    assert_eq!(examples[0], "- fix session: tool_b again", "{detail}");
}

#[test]
fn a_new_week_closes_the_row_of_the_week_before() {
    let (s, _) = world();
    clock::fix(WEDNESDAY);
    refuse(&s, "cd sub", &kept_off(1));
    clock::fix(NEXT_MONDAY);
    refuse(&s, "cd sub", &kept_off(1));
    refuse(&s, "cd sub", &kept_off(1));

    let row = only_open(&s);
    assert_eq!(row.message, "Steps the guard refused, week of 2026-12-21");
    assert_eq!(row.count, 2);
    assert!(!row.back, "the week's own row never closes");
    assert_eq!(week_records(&s).len(), 2, "the old week is resolved, kept");
}

#[test]
fn single_rows_from_before_close_and_the_sources_warnings_stay_open() {
    let (s, _) = world();
    clock::fix(WEDNESDAY);
    let report = |severity: &str, message: &str| {
        Report::new("background sessions", severity, message)
            .send(&s.state_dir)
            .unwrap();
    };
    for step in ["git stash", "cd sub", "[ -f a ]"] {
        report(
            "info",
            &format!("A review session: a step was refused: {step}"),
        );
    }
    let broke = "PR Watch's guard broke: it could not read this call";
    let by_session = "A fix session: a step was refused: and it should not be";
    let other_info = "The sessions started";
    report("warning", broke);
    report("warning", by_session);
    report("info", other_info);

    refuse(&s, "cd sub", &kept_off(1));

    let mut open: Vec<String> = open_rows(&s).into_iter().map(|row| row.message).collect();
    open.sort();
    let mut wanted = vec![
        broke,
        by_session,
        other_info,
        "Steps the guard refused, week of 2026-12-14",
    ];
    wanted.sort_unstable();
    assert_eq!(open, wanted);
}

#[test]
fn a_week_kept_before_it_had_examples_is_counted_on() {
    let (s, _) = world();
    clock::fix(WEDNESDAY);
    let kept = json!({"total": 40, "reasons": {"kept off": 30, "unknown program": 10}, "missing": {"yq": 10}});
    let conn = store::open(&s.state_dir.db()).unwrap();
    Keep::on(&conn)
        .serve_put("guard-week:2026-12-14", &kept.to_string())
        .unwrap();

    refuse(&s, "cd sub", &kept_off(1));

    let detail = only_open(&s).detail.unwrap();
    assert!(detail.starts_with("Total: 41."), "{detail}");
    assert!(detail.contains("kept off 31"), "{detail}");
    assert!(detail.contains("yq 10"), "{detail}");
    assert!(detail.contains("fix session: cd sub\n"), "{detail}");
    assert!(detail.contains("40 more"), "{detail}");
}

#[test]
fn the_history_keeps_every_step_with_its_answer() {
    let (s, _) = world();
    clock::fix(WEDNESDAY);
    for step in 0..20 {
        refuse(&s, &format!("cd sub{step}"), &kept_off(step));
    }
    let conn = store::open(&s.state_dir.db()).unwrap();
    let history = Occurrence::history(&conn, 0, 100).unwrap();
    assert_eq!(history.len(), 20);
    for (step, line) in history.iter().enumerate() {
        let detail = line.detail.as_deref().unwrap_or_default();
        assert!(
            detail.contains(&format!("fix session: cd sub{step}\n")),
            "{detail}"
        );
        assert!(detail.contains(&format!("answer {step}")), "{detail}");
    }
}

#[test]
fn a_secret_in_a_step_or_its_answer_is_blanked_before_it_is_kept() {
    let (s, _) = world();
    clock::fix(WEDNESDAY);
    let secret = format!("ghp_{}", "a1".repeat(12));
    let line = Error::UnknownOption {
        program: "tool".into(),
        option: format!("--with={secret}"),
        message: format!("tool {secret} is not known"),
    };
    refuse(&s, &format!("tool {} {secret}", "x".repeat(180)), &line);

    let conn = store::open(&s.state_dir.db()).unwrap();
    let kept = Keep::on(&conn)
        .serve_get("guard-week:2026-12-14")
        .unwrap()
        .unwrap();
    let stats: Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(stats["total"], 1);
    assert!(!kept.contains("ghp_"), "{kept}");
}

#[test]
fn two_refusals_at_once_lose_no_count() {
    let (s, _) = world();
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                clock::fix(WEDNESDAY);
                for _ in 0..10 {
                    refuse(&s, "yq x", &unknown("yq"));
                }
            });
        }
    });
    let row = only_open(&s);
    assert_eq!(row.count, 20);
    let detail = row.detail.unwrap();
    assert!(detail.contains("Total: 20."), "{detail}");
    assert!(detail.contains("yq 20"), "{detail}");
    assert!(detail.contains("heard 20 times"), "{detail}");
}
