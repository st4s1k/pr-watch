use super::*;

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
    use crate::reader::shipping::ShipRun;
    let w = Real::on(Queue::at(Path::new("/t/dev")), Lane::of("", "", "", ""));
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
        Some(ShipRun {
            sha: "abc1234def".to_string(),
            secs: 60,
            pid: "7".to_string()
        }),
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
    let life = crate::watchdog::look::Look::life_files(&table, &pids);
    assert!(
        life.contains(&"/t/dev/sessions/tests-abc1234.log".to_string()),
        "{life:?}"
    );
    let doctor = regex::Regex::new(&crate::control::restart::Restarts::doctor_pattern(
        Path::new("/t/dev"),
    ))
    .unwrap();
    assert!(doctor.is_match(&table[1].command), "{}", table[1].command);
}

#[test]
fn a_clash_under_the_ship_lock_names_that_lock_to_its_session() {
    let w = Real::on(Queue::at(Path::new("/t/dev")), Lane::of("", "", "", ""));
    assert_eq!(
        w.clash_flags(true).held.as_deref(),
        Some("/t/dev/state/.ship.lock")
    );
    assert_eq!(w.clash_flags(false).held, None);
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

#[test]
fn a_landing_takes_the_landing_lock_of_a_dead_one_and_leaves_the_ship_lock_free() {
    let dir = std::env::temp_dir().join(format!("prw-landing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let state = dir.join("dev/state");
    let lock = state.join(LANDING);
    fs::create_dir_all(&lock).unwrap();
    fs::write(lock.join("pid"), "99999999\n").unwrap();
    let w = Real::on(Queue::at(&dir.join("dev")), Lane::of("", "", "", ""));
    w.enter("landing of abc1234", "lands abc1234");
    assert_eq!(
        fs::read_to_string(lock.join("pid")).unwrap().trim(),
        std::process::id().to_string()
    );
    assert!(!state.join(LOCK).exists());
    w.leave();
    assert!(!lock.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn take_lock_and_take_slot_emit_specific_lock_wait_spans() {
    let dir = std::env::temp_dir().join(format!("prw-lock-span-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let tools = dir.join("dev");
    let state = tools.join("state");
    fs::create_dir_all(&state).unwrap();
    let trace_path = dir.join("trace.log");
    let w = Real::on(Queue::at(&tools), Lane::of("", "", "", ""));
    tracing::subscriber::with_default(prw_core::trace::subscriber(&trace_path), || {
        {
            let _slot = w.take_slot(&state.join(".cargo.lock"), "cargo", "next", None);
        }
        let ship_lock = state.join(".ship.lock");
        w.take_lock(&ship_lock, "ship", "next", None);
        let _ = fs::remove_dir_all(&ship_lock);
        let tools_lock = state.join(".tools-land.lock");
        w.take_lock(&tools_lock, "tools", "next", None);
        let _ = fs::remove_dir_all(&tools_lock);
    });
    let fors: Vec<String> = fs::read_to_string(&trace_path)
        .unwrap()
        .lines()
        .filter_map(prw_core::trace::Line::parse)
        .filter(|line| line.name == "wait")
        .filter_map(|line| line.fields.get("for")?.as_str().map(String::from))
        .collect();
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(fors, ["cargo-lock", "ship-lock", "tools-land-lock"]);
}
