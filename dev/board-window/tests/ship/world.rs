use jiff::Timestamp;
use prw_dev::progress::lines::Lines;
use prw_dev::queue::Queue;
use prw_dev::ship::cargo::Cargo;
use prw_dev::ship::ciworld::RealCi;
use prw_dev::ship::flight::Flight;
use prw_dev::ship::git::Git;
use prw_dev::ship::held::{CutLock, LandingTurn, RunsSince};
use prw_dev::ship::lane::Lane;
use prw_dev::ship::release::ShipRelease;
use prw_dev::ship::world::{Real, LANDING, LOCK};
use prw_dev::ship::ShipWorld;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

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
    use prw_dev::reader::procs::{sessions_in, ship_run, Proc};
    use prw_dev::reader::shipping::ShipRun;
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
    let life = prw_dev::watchdog::look::Look::life_files(&table, &pids);
    assert!(
        life.contains(&"/t/dev/sessions/tests-abc1234.log".to_string()),
        "{life:?}"
    );
    let doctor = regex::Regex::new(&prw_dev::control::restart::Restarts::doctor_pattern(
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

#[test]
fn hold_past_stop_emits_one_ship_lock_wait_span() {
    let dir = std::env::temp_dir().join(format!("prw-past-stop-span-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let tools = dir.join("dev");
    fs::create_dir_all(tools.join("state")).unwrap();
    let trace_path = dir.join("trace.log");
    let w = Real::on(Queue::at(&tools), Lane::of("", "", "", ""));
    tracing::subscriber::with_default(prw_core::trace::subscriber(&trace_path), || {
        w.hold_past_stop("hand done in bugs", "raises the release size");
        w.let_go();
    });
    let fors: Vec<String> = fs::read_to_string(&trace_path)
        .unwrap_or_default()
        .lines()
        .filter_map(prw_core::trace::Line::parse)
        .filter(|line| line.name == "wait")
        .filter_map(|line| line.fields.get("for")?.as_str().map(String::from))
        .collect();
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(fors, ["ship-lock"]);
}

#[test]
fn a_cut_finds_the_cut_lock_taken_says_since_when_and_takes_over_a_dead_ones() {
    let dir = std::env::temp_dir().join(format!("prw-cut-lock-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let lock = dir.join("dev/state/.release.lock");
    let w = Real::on(Queue::at(&dir.join("dev")), Lane::of("", "", "", ""));
    assert_eq!(w.take_cut(), Ok(()));
    let RunsSince(since) = w.take_cut().unwrap_err();
    assert!(regex::Regex::new(r"^\d\d:\d\d$").unwrap().is_match(&since));
    w.free_cut();
    assert!(!lock.exists());

    fs::create_dir_all(&lock).unwrap();
    fs::write(lock.join("pid"), "99999999\n").unwrap();
    assert_eq!(w.take_cut(), Ok(()));
    assert_eq!(
        fs::read_to_string(lock.join("pid")).unwrap().trim(),
        std::process::id().to_string()
    );
    w.free_cut();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_cut_taken_over_from_an_hour_old_dead_holder_runs_since_now() {
    let dir = std::env::temp_dir().join(format!("prw-cut-since-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let lock = dir.join("dev/state/.release.lock");
    fs::create_dir_all(&lock).unwrap();
    fs::write(lock.join("pid"), "99999999\n").unwrap();
    let hour_ago = std::time::SystemTime::now() - Duration::from_secs(3600);
    for old in [lock.join("pid"), lock.clone()] {
        fs::File::open(&old)
            .unwrap()
            .set_modified(hour_ago)
            .unwrap();
    }
    let w = Real::on(Queue::at(&dir.join("dev")), Lane::of("", "", "", ""));
    let before = Lines::hm(Timestamp::now());
    assert_eq!(w.take_cut(), Ok(()));
    let RunsSince(since) = w.take_cut().unwrap_err();
    let after = Lines::hm(Timestamp::now());
    assert!(since == before || since == after, "runs since {since}");
    w.free_cut();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_release_cut_waits_for_its_slot_before_it_checks_out_its_commit() {
    let dir = std::env::temp_dir().join(format!("prw-cut-order-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let rel = dir.join("work/release");
    fs::create_dir_all(&rel).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(&rel)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "first"]);
    let first = git(&["rev-parse", "HEAD"]);
    git(&["commit", "-q", "--allow-empty", "-m", "second"]);
    let second = git(&["rev-parse", "HEAD"]);
    git(&["checkout", "-q", "--detach", &first]);

    fs::create_dir_all(dir.join("dev/state")).unwrap();
    let holder = Command::new("sleep").arg("600").spawn().unwrap();
    for slot in ["prw-test.lock", "prw-test.lock.2"] {
        let held = dir.join("cargo").join(slot);
        fs::create_dir_all(&held).unwrap();
        fs::write(held.join("pid"), holder.id().to_string()).unwrap();
    }
    let mut w = Real::on(Queue::at(&dir.join("dev")), Lane::of("", "", "", ""));
    w.work = dir.join("work");
    w.home = dir.join("home");
    w.cargo = dir.join("cargo");
    w.loud = false;
    let queue_log = dir.join("dev/state/queue.log");
    let cutting = std::thread::spawn(move || w.cut("v9.9.9", &second, false));
    let waiting = || fs::read_to_string(&queue_log).is_ok_and(|log| log.contains(" waits"));
    while !waiting() && !cutting.is_finished() {
        std::thread::sleep(Duration::from_millis(50));
    }
    let ended = cutting.is_finished();
    let at = git(&["rev-parse", "HEAD"]);
    let mut holder = holder;
    let _ = holder.kill();
    let _ = holder.wait();
    let _ = fs::remove_dir_all(&dir);
    assert!(!ended, "the cut ended instead of waiting for its slot");
    assert_eq!(
        at, first,
        "the cut moved the release folder while it waited for its slot"
    );
}

fn flight_world(name: &str) -> (PathBuf, Real) {
    let dir = std::env::temp_dir().join(format!("prw-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("dev/state")).unwrap();
    let w = Real::on(Queue::at(&dir.join("dev")), Lane::of("", "", "", ""));
    (dir, w)
}

fn flight_of(sha: &str) -> Flight {
    Flight {
        titles: vec![format!("Ship {sha}")],
        sha: sha.into(),
        subject: format!("The subject of {sha}"),
        ..Flight::default()
    }
}

#[test]
fn a_lanes_flight_file_is_never_read_half_written() {
    let (dir, w) = flight_world("flight-whole");
    let file = dir.join("dev/state/shipping-app.json");
    let records = [flight_of("aaaa111"), flight_of("bbbb222")];
    let writer = std::thread::spawn(move || {
        for turn in 0..2_000 {
            w.set_flight("app", Some(&records[turn % 2]));
        }
    });
    let (mut reads, mut torn) = (0, Vec::new());
    while !writer.is_finished() {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        reads += 1;
        if serde_json::from_str::<Flight>(&text).is_err() {
            torn.push(text);
        }
    }
    writer.join().unwrap();
    let _ = fs::remove_dir_all(&dir);
    assert!(reads > 0, "the reader never found the file");
    assert!(
        torn.is_empty(),
        "{} of {reads} reads found no flight: {:?}",
        torn.len(),
        torn.first()
    );
}

#[test]
fn a_flight_is_written_as_one_line_with_no_temp_file_left_and_none_removes_it() {
    let (dir, w) = flight_world("flight-gone");
    let state = dir.join("dev/state");
    let file = state.join("shipping-app.json");
    let record = flight_of("cccc333");
    w.set_flight("app", Some(&flight_of("dddd444")));
    w.set_flight("app", Some(&record));
    let names: Vec<String> = fs::read_dir(&state)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(names, ["shipping-app.json"]);
    assert_eq!(
        text,
        format!("{}\n", serde_json::to_string(&record).unwrap())
    );
    assert_eq!(w.flight("app"), Some(record));
    w.set_flight("app", None);
    let gone = !file.exists() && w.flight("app").is_none();
    let _ = fs::remove_dir_all(&dir);
    assert!(gone, "the flight file stays after it is cleared");
}

#[test]
fn the_release_kind_is_replaced_whole_and_an_empty_kind_removes_it() {
    let (dir, w) = flight_world("kind-whole");
    let file = dir.join("dev/state/.release-kind");
    w.keep_kind("patch");
    let old = crate::common::second_name(&file);
    w.keep_kind("minor");
    let texts = (
        fs::read_to_string(&old).unwrap(),
        fs::read_to_string(&file).unwrap(),
    );
    w.keep_kind("");
    let gone = !file.exists();
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(texts, ("patch\n".to_string(), "minor\n".to_string()));
    assert!(gone, "an empty kind leaves the file");
}

#[test]
fn the_ci_unavailable_record_is_replaced_whole() {
    use prw_dev::ship::cicheck::{CiUnavailable, CiWorld as _};
    let (dir, w) = flight_world("ci-unavailable-whole");
    let file = dir.join("dev/state/ci-unavailable.json");
    let ci = RealCi::from(&w, "abc1234");
    ci.record_unavailable(1, "first");
    let old = crate::common::second_name(&file);
    ci.record_unavailable(2, "second");
    let streak = |path: &Path| {
        serde_json::from_str::<CiUnavailable>(&fs::read_to_string(path).unwrap())
            .map(|u| (u.streak, u.why))
            .unwrap()
    };
    let streaks = (streak(&old), streak(&file));
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        streaks,
        ((1, "first".to_string()), (2, "second".to_string()))
    );
}

#[test]
fn a_new_ship_takes_the_cargo_folder_every_other_check_takes() {
    let w = Real::on(Queue::at(Path::new("/t/dev")), Lane::of("", "", "", ""));
    assert_eq!(w.cargo, Cargo::home());
}

#[test]
fn the_files_a_build_changed_are_none_when_git_cannot_list_them() {
    let dir = std::env::temp_dir().join(format!("prw-changed-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let repo = dir.join("repo");
    fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "first"]);
    let main = git(&["rev-parse", "HEAD"]);
    git(&["update-ref", "refs/remotes/origin/main", &main]);
    fs::write(repo.join("one.rs"), "fn one() {}\n").unwrap();
    git(&["add", "one.rs"]);
    git(&["commit", "-q", "-m", "one"]);
    let one = git(&["rev-parse", "HEAD"]);
    let w = Real::on(
        Queue::new(
            &dir.join("dev"),
            repo.clone(),
            PathBuf::from("/usr/bin/git"),
            Duration::from_secs(60),
        ),
        Lane::of("", "", "", ""),
    );
    assert_eq!(w.changed("0123456789abcdef0123456789abcdef01234567"), None);
    assert_eq!(w.changed(&one), Some(vec!["one.rs".to_string()]));
    assert_eq!(w.changed(&main), Some(vec![]));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_files_of_a_range_are_none_and_said_once_when_git_cannot_list_them() {
    let dir = std::env::temp_dir().join(format!("prw-changed-in-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let repo = dir.join("repo");
    fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "first"]);
    let main = git(&["rev-parse", "HEAD"]);
    fs::write(repo.join("one.rs"), "fn one() {}\n").unwrap();
    git(&["add", "one.rs"]);
    git(&["commit", "-q", "-m", "one"]);
    let one = git(&["rev-parse", "HEAD"]);
    let mut w = Real::on(
        Queue::new(
            &dir.join("dev"),
            repo.clone(),
            PathBuf::from("/usr/bin/git"),
            Duration::from_secs(60),
        ),
        Lane::of("", "", "", ""),
    );
    w.loud = false;
    let missing = format!("{main}..0123456789abcdef0123456789abcdef01234567");
    assert_eq!(w.changed_in(&missing), None);
    assert_eq!(
        w.changed_in(&format!("{main}..{one}")),
        Some(vec!["one.rs".to_string()])
    );
    assert_eq!(w.changed_in(&format!("{one}..{one}")), Some(vec![]));
    let said = w.said.borrow().clone();
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        said,
        [format!(
            "  git could not list the files of {missing}: read as every file changed"
        )]
    );
}

#[test]
fn github_builds_release_requires_matching_repo_and_on_switch() {
    use prw_dev::actionsapi::HOST;
    use prw_dev::githubrun::COPY;
    use prw_dev::Error;

    let dir = std::env::temp_dir().join(format!("prw-gh-release-switch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let repo = dir.join("repo");
    fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
    };
    git(&["init", "-q"]);
    git(&[
        "remote",
        "add",
        "origin",
        &format!("https://{HOST}/{COPY}.git"),
    ]);

    let w = Real::on(
        Queue::new(
            &dir.join("dev"),
            repo.clone(),
            PathBuf::from("/usr/bin/git"),
            Duration::from_secs(60),
        ),
        Lane::of("", "", "", ""),
    );
    let expected_on = std::env::var("PR_WATCH_LOCAL_REMOTES_ONLY").ok().as_deref() != Some("1");
    assert_eq!(
        w.github_builds_release_with(|| Ok(Some("on".into()))),
        expected_on
    );
    assert!(!w.github_builds_release_with(|| Ok(Some("off".into()))));
    assert!(!w.github_builds_release_with(|| Ok(None)));
    assert!(!w.github_builds_release_with(|| Err(Error::Failed("unreadable".into()))));

    git(&[
        "remote",
        "set-url",
        "origin",
        "https://example.com/other/repo.git",
    ]);
    assert!(!w.github_builds_release_with(|| Ok(Some("on".into()))));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn release_cut_skips_cargo_slot_when_built_on_github_and_holds_it_otherwise() {
    use prw_dev::ship::git::CutEnd;
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("prw-release-slot-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let repo = dir.join("repo");
    let work = dir.join("work");
    let cargo = dir.join("cargo");
    let tools = dir.join("dev");
    fs::create_dir_all(repo.join("bin")).unwrap();
    fs::create_dir_all(&work).unwrap();
    fs::create_dir_all(&cargo).unwrap();
    fs::create_dir_all(&tools).unwrap();

    let slot = Cargo::slots_in(&cargo)[0].clone();
    let seen = dir.join("seen.txt");
    let script = repo.join("bin/release.sh");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             if [ -d \"{}\" ]; then locked=yes; else locked=no; fi\n\
             printf '%s:%s\\n' \"$locked\" \"${{PRW_CARGO_SLOT_HELD-unset}}\" > \"{}\"\n",
            slot.display(),
            seen.display(),
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-q"]);
    git(&["add", "bin/release.sh"]);
    git(&["commit", "-q", "-m", "release script"]);
    let sha = git(&["rev-parse", "HEAD"]);

    let mut w = Real::on(
        Queue::new(
            &tools,
            repo.clone(),
            PathBuf::from("/usr/bin/git"),
            Duration::from_secs(60),
        ),
        Lane::of("", "", "", ""),
    );
    w.work = work;
    w.cargo = cargo;
    w.loud = false;

    w.release_on_github = |_| true;
    assert_eq!(w.cut("v1.0.0", &sha, false), CutEnd::Released);
    assert_eq!(fs::read_to_string(&seen).unwrap().trim(), "no:unset");
    assert!(!slot.exists());

    w.release_on_github = |_| false;
    assert_eq!(w.cut("v1.0.0", &sha, false), CutEnd::Released);
    assert_eq!(fs::read_to_string(&seen).unwrap().trim(), "yes:1");
    assert!(!slot.exists());

    let _ = fs::remove_dir_all(&dir);
}
