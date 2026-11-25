// What a runner ships, read from its own lines and a temp git repo: a check that failed, a push that failed, a ship that
// runs and wrote no line yet, and a commit git cannot find (an error with its reason, never a guess). The release side (a tag,
// BUILDING.md only) is in runnerstate.rs.
mod common;
use common::{at, tagged_repo, Tools};
use prw_dev::reader::shipping::{self, Ship, StageState};

/// The ship of these lines (the stamps are all minutes of 2026-10-30), `run` the ship that runs now; read at 10:30
fn read(
    t: &Tools,
    lines: &[String],
    run: Option<&(String, u64, String)>,
) -> Result<Option<Ship>, String> {
    shipping::read(
        t.path().parent().unwrap(),
        lines,
        None,
        run,
        true,
        at("2026-10-30 10:30"),
    )
    .map_err(|why| why.to_string())
}

fn lines(sha: &str, said: &[&str]) -> Vec<String> {
    said.iter()
        .enumerate()
        .map(|(i, s)| format!("2026-10-30 10:{:02}   {} {s}", 10 + i, &sha[..7]))
        .collect()
}

#[test]
fn a_failed_check_and_a_failed_push_read_failed() {
    let t = Tools::new("failed");
    let sha = tagged_repo(&t, ("a.txt", "The item. More words"), &[]).remove(0);
    let ship = |said: &[&str]| read(&t, &lines(&sha, said), None).unwrap().unwrap();
    let states = |s: &Ship| (s.check, s.push, s.release);
    assert_eq!(
        states(&ship(&["parses"])),
        (StageState::Done, StageState::Waits, StageState::Waits)
    );
    assert_eq!(
        states(&ship(&["does not parse"])),
        (StageState::Failed, StageState::Waits, StageState::Waits)
    );
    assert_eq!(
        ship(&["parses", "fails cargo"]).check,
        StageState::Failed,
        "a later failure beats a pass"
    );
    assert_eq!(
        ship(&["parses", "passes its changed files' tests"]).check,
        StageState::Done
    );
    let mut moved = lines(&sha, &["parses"]);
    moved.push("2026-10-30 10:12   main moved under the push, trying again".into());
    assert_eq!(
        read(&t, &moved, None).unwrap().unwrap().push,
        StageState::Failed
    );
    let mut parked = lines(&sha, &["parses"]);
    parked.push("2026-10-30 10:13   parked \"The item\": it would not go".into());
    assert!(read(&t, &parked, None).unwrap().unwrap().parked);
    assert!(
        read(&t, &[], None).unwrap().is_none(),
        "no item reached its check: nothing to say"
    );
}

#[test]
fn a_ship_that_runs_and_wrote_no_line_yet_is_checking() {
    let t = Tools::new("checking");
    let sha = tagged_repo(&t, ("a.txt", "The item. More words"), &[]).remove(0);
    let run = (sha.clone(), 120, "9".to_string()); // began at 10:28
    let none = read(&t, &[], Some(&run)).unwrap().unwrap();
    assert_eq!(
        (
            none.check,
            none.push,
            none.release,
            none.commit.as_str(),
            none.title.as_str()
        ),
        (
            StageState::Running,
            StageState::Waits,
            StageState::Waits,
            &sha[..7],
            "The item"
        )
    );
    let old = vec![format!("2026-10-30 10:00   {} parses", &sha[..7])]; // an older check's line, before the ship began
    assert_eq!(
        read(&t, &old, Some(&run)).unwrap().unwrap().check,
        StageState::Running
    );
    let fresh = vec![format!("2026-10-30 10:29   {} passes test_docs", &sha[..7])];
    assert_eq!(
        read(&t, &fresh, Some(&run)).unwrap().unwrap().check,
        StageState::Running,
        "its own line while it runs: still running"
    );
    assert_eq!(
        read(&t, &fresh, None).unwrap().unwrap().check,
        StageState::Done,
        "no ship runs: it stopped short of a push, passed"
    );
}

#[test]
fn a_commit_git_cannot_find_is_an_error_not_a_guess() {
    let t = Tools::new("nosha");
    tagged_repo(&t, ("a.txt", "The item. More words"), &[]);
    let said = read(&t, &lines("deadbeef", &["parses"]), None);
    assert!(
        said.as_ref()
            .is_err_and(|why| why.contains("git log of the shipped commit failed")),
        "{said:?}"
    );
    let run = ("deadbeef".to_string(), 30, "9".to_string());
    assert!(
        read(&t, &[], Some(&run)).is_err(),
        "a ship that runs on a commit git does not have"
    );
}
