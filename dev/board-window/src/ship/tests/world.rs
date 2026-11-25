use super::*;

/// A part's command line, as ps shows it
fn line_of(part: &Command) -> String {
    let words: Vec<String> = part
        .get_args()
        .map(|word| word.to_string_lossy().to_string())
        .collect();
    format!(
        "{} {}",
        part.get_program().to_string_lossy(),
        words.join(" ")
    )
}

#[test]
fn the_readers_find_the_parts_this_program_starts_of_its_own() {
    use crate::reader::procs::{sessions_in, ship_run, Proc};
    let w = Real::on(Queue::at(Path::new("/t/dev")), Lane::of("", "", "", "")); // a made-up folder: nothing is read there
    let proc = |pid: &str, words: &[&str]| Proc {
        pid: pid.into(),
        ppid: "1".into(),
        secs: 60,
        command: line_of(&w.own_part(words)),
    };
    let table = vec![
        proc("7", &["ship", "abc1234def", "/x/answer", "A title"]),
        proc("8", &["live", "/t/dev/sessions/1-doctor.txt", "doctor"]),
    ];
    let pids = table.iter().map(|p| p.pid.clone()).collect();
    assert_eq!(
        ship_run(&table, &pids),
        Some(("abc1234def".to_string(), 60, "7".to_string())),
        "the board's ship"
    );
    assert_eq!(
        sessions_in(&table, &pids),
        [(
            "/t/dev/sessions/1-doctor.txt".to_string(),
            "doctor".to_string()
        )],
        "the session's live"
    );
    let life = crate::watchdog::look::Look::life_files(&table, &pids); // the watchdog's ship, in this tools folder
    assert!(
        life.contains(&"/t/dev/sessions/tests-abc1234.log".to_string()),
        "{life:?}"
    );
    let doctor = regex::Regex::new(&crate::control::restart::Restarts::doctor_pattern(
        Path::new("/t/dev"),
    ))
    .unwrap(); // the restart's look for a doctor
    assert!(doctor.is_match(&table[1].command), "{}", table[1].command);
}

#[test]
fn a_clash_under_the_ship_lock_names_that_lock_to_its_session() {
    let w = Real::on(Queue::at(Path::new("/t/dev")), Lane::of("", "", "", "")); // a made-up folder: nothing is read there
    assert_eq!(
        w.clash_flags(true).held.as_deref(),
        Some("/t/dev/state/.ship.lock")
    );
    assert_eq!(w.clash_flags(false).held, None); // the build loop's replay: the lock its own caller holds, if any (HELD)
}

#[test]
fn the_mockup_part_reads_the_lanes_settings() {
    let w = Real::on(Queue::at(Path::new("/t/dev")), Lane::of("", "", "", ""));
    let cmd = line_of(&w.mockup_part("id-1", "Draw it."));
    assert!(
        !cmd.contains("--model") && !cmd.contains("--effort"),
        "the lane's settings decide, not fixed flags: {cmd}"
    );
    assert!(cmd.contains("session mockup"), "{cmd}");
}
