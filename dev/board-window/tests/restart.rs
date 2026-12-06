use eframe::egui::{pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use prw_dev::restart::{can_update, due, handed, let_go, rebuild, Newer, Restart};
use prw_dev::stamp::Stamp;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit(dir: &Path, file: &str, text: &str) -> String {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", file]);
    git(dir, &["rev-parse", "HEAD"])
}

#[test]
fn the_built_commit_is_older_only_when_main_has_newer_program_code() {
    let dir = std::env::temp_dir().join(format!("restart-stamp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    let a = commit(&dir, "src/a.rs", "a");
    assert!(
        !Stamp::older(&dir, Some(&a)),
        "main's newest is the built one"
    );
    let b = commit(&dir, "src/a.rs", "b");
    assert!(Stamp::older(&dir, Some(&a)), "main has newer program code");
    assert!(!Stamp::older(&dir, Some(&b)));
    commit(&dir, "tests/x.rs", "x");
    assert!(
        !Stamp::older(&dir, Some(&b)),
        "a commit that only changes tests offers no restart"
    );
    assert!(Stamp::older(&dir, Some(&a)));
    git(&dir, &["checkout", "-q", "-b", "side", &b]);
    let d = commit(&dir, "src/a.rs", "d");
    git(&dir, &["checkout", "-q", "main"]);
    assert!(
        !Stamp::older(&dir, Some(&d)),
        "a commit off main is not older"
    );
    assert!(!Stamp::older(&dir, None), "no stamp, no button");
    assert!(
        !Stamp::older(&dir, Some(&"0".repeat(40))),
        "a commit git cannot place, no button"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_built_commit_rebased_off_main_is_older() {
    let dir = std::env::temp_dir().join(format!("restart-rebased-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    let a = commit(&dir, "src/a.rs", "a");
    let built = commit(&dir, "src/b.rs", "b");
    git(&dir, &["checkout", "-q", "-B", "main", &a]);
    commit(&dir, "src/c.rs", "c");
    git(&dir, &["cherry-pick", &built]);
    assert!(
        Stamp::older(&dir, Some(&built)),
        "a rebased-away build offered no restart"
    );
    commit(&dir, "src/a.rs", "again");
    assert!(Stamp::older(&dir, Some(&built)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn let_go_keeps_another_windows_pid() {
    let dir = std::env::temp_dir().join(format!("restart-pid-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("prw-dev.pid");
    std::fs::write(&file, "222").unwrap();
    let_go(&file, 111);
    assert!(file.exists(), "another window's pid was removed");
    let_go(&file, 222);
    assert!(!file.exists(), "its own pid stayed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn handed_reads_size_and_place() {
    assert_eq!(
        handed(Some("10,20,1100,900")),
        Some((pos2(10.0, 20.0), vec2(1100.0, 900.0)))
    );
    assert_eq!(handed(Some("x")), None);
    assert_eq!(handed(None), None);
}

#[test]
fn the_restart_starts_only_on_newer_code_with_no_popup_open() {
    let fresh = Restart::default();
    assert!(due(true, true, &fresh, None, false));
    assert!(!due(true, true, &fresh, None, true), "a popup is open");
    assert!(
        !due(false, true, &fresh, None, false),
        "the code is not newer"
    );
    assert!(!due(true, false, &fresh, None, false), "Auto-update is off");
    assert!(!due(
        true,
        true,
        &Restart {
            building: true,
            ..Default::default()
        },
        None,
        false
    ));
    assert!(!due(
        true,
        true,
        &Restart {
            closed: true,
            ..Default::default()
        },
        None,
        false
    ));
    assert!(
        !due(
            true,
            true,
            &Restart {
                tried: Some("x".into()),
                ..Default::default()
            },
            Some("x"),
            false
        ),
        "once per main sha"
    );
    let tried = Restart {
        tried: Some("x".into()),
        ..Default::default()
    };
    assert!(!due(true, true, &tried, None, false), "main not read yet");
    assert!(due(true, true, &tried, Some("y"), false), "main moved");
}

fn repo(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    dir
}

fn commit_all(dir: &Path, files: &[&str]) -> String {
    for f in files {
        let path = dir.join(f.trim_start_matches('/'));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        std::fs::write(&path, format!("{old}x")).unwrap();
    }
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", &files.join(" ")]);
    git(dir, &["rev-parse", "HEAD"])
}

const CRATE: &str = "dev/board-window";

#[test]
fn a_commit_of_only_dev_commands_offers_no_restart() {
    let dir = repo("restart-quiet");
    let krate = dir.join(CRATE);
    let built = commit_all(
        &dir,
        &[
            "dev/board-window/src/lib.rs",
            "dev/board-window/src/notes.rs",
        ],
    );
    commit_all(
        &dir,
        &[
            "DECISIONS.md",
            "dev/board-window/src/topics.rs",
            "dev/board-window/tests/topics.rs",
            "dev/runner/ts/tests/setup.test.mjs",
            "dev/setup.sh",
        ],
    );
    assert!(
        !Stamp::older(&krate, Some(&built)),
        "a topics-only commit offered a restart"
    );
    for file in [
        "src/guard.rs",
        "src/away.rs",
        "src/held.rs",
        "src/settle.rs",
        "src/bin/dev-guard.rs",
        "src/cmds/endsession.rs",
        "src/cmds/gateset.rs",
        "src/cmds/lanemark.rs",
        "src/cmds/overlap.rs",
        "src/cmds/setsetting.rs",
        "src/cmds/switches.rs",
        "src/cmds/groomcheck/checks.rs",
        "src/cmds/devsetup/mod.rs",
    ] {
        commit_all(&dir, &[&format!("{CRATE}/{file}")]);
        assert!(
            !Stamp::older(&krate, Some(&built)),
            "{file} offered a restart"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_commit_of_window_code_still_offers_a_restart() {
    let dir = repo("restart-window");
    let krate = dir.join(CRATE);
    let mut built = commit_all(&dir, &["dev/board-window/src/lib.rs"]);
    for file in [
        "src/notes.rs",
        "src/reader/usage.rs",
        "src/cmds/mod.rs",
        "src/cmds/files.rs",
        "src/cmds/usage/figures.rs",
        "src/cmds/restart.rs",
        "src/stamp.rs",
        "src/main.rs",
        "assets/a.png",
        "fixtures/a.json",
        "Cargo.toml",
        "Cargo.lock",
    ] {
        commit_all(&dir, &[&format!("{CRATE}/{file}")]);
        assert!(
            Stamp::older(&krate, Some(&built)),
            "{file} offered no restart"
        );
        built = git(&dir, &["rev-parse", "HEAD"]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_command_only_commit_builds_quietly_once_and_a_window_one_leaves_the_build_to_the_restart() {
    let dir = repo("restart-rebuild");
    let krate = dir.join(CRATE);
    let built = commit_all(&dir, &["dev/board-window/src/lib.rs"]);
    let mut last = None;
    let mut builds = 0;
    let mut go = |last: &mut Option<String>, newer: bool| {
        rebuild(&krate, newer, last, || {
            builds += 1;
            Ok(())
        })
    };
    assert_eq!(go(&mut last, false), None);
    assert_eq!(
        last.as_deref(),
        Some(built.as_str()),
        "the first check builds, as a window start finds the program stale"
    );
    assert_eq!(go(&mut last, false), None);
    let topics = commit_all(&dir, &["dev/board-window/src/topics.rs"]);
    go(&mut last, false);
    assert_eq!(last.as_deref(), Some(topics.as_str()));
    go(&mut last, false);
    commit_all(&dir, &["dev/board-window/src/notes.rs"]);
    go(&mut last, true);
    assert_eq!(
        last.as_deref(),
        Some(topics.as_str()),
        "a window with newer code built; the restart builds"
    );
    assert_eq!(
        builds, 2,
        "one build for the first check, one for the topics commit"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_quiet_build_is_told_once_and_not_repeated_for_the_same_commit() {
    let dir = repo("restart-rebuild-fail");
    let krate = dir.join(CRATE);
    let built = commit_all(&dir, &["dev/board-window/src/lib.rs"]);
    let mut last = None;
    let said = rebuild(&krate, false, &mut last, || {
        Err(prw_dev::Error::Failed("error: no".into()))
    });
    assert_eq!(said.as_deref(), Some("error: no"));
    assert_eq!(last.as_deref(), Some(built.as_str()));
    assert_eq!(
        rebuild(&krate, false, &mut last, || panic!(
            "built the same commit again"
        )),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_update_button_works_only_when_it_should() {
    let fresh = Restart::default();
    let failed = Restart {
        failed: true,
        ..Default::default()
    };
    assert!(
        can_update(true, &fresh),
        "newer code, Auto-update ticked or not"
    );
    assert!(can_update(false, &failed), "after a failed build");
    assert!(!can_update(false, &fresh), "nothing waiting");
    assert!(
        !can_update(
            true,
            &Restart {
                building: true,
                ..Default::default()
            }
        ),
        "it builds"
    );
}

use crate::common;
use common::{click, running, settle, wait_for, WIDE};
use prw_dev::Recorder;

fn window() -> (common::H, Recorder) {
    let rec = Recorder::new();
    let h = running(common::saved(), &rec, WIDE);
    (h, rec)
}

fn restarts(rec: &Recorder) -> usize {
    rec.calls()
        .iter()
        .filter(|c| c.starts_with("dev-edition --restart"))
        .count()
}

#[test]
fn newer_code_restarts_the_window_after_its_popup_was_opened_and_closed_by_a_click_outside() {
    let (mut h, rec) = window();
    click(&mut h, "Update", 0);
    let outside = eframe::egui::pos2(5.0, 400.0);
    h.hover_at(outside);
    for pressed in [true, false] {
        h.event(eframe::egui::Event::PointerButton {
            pos: outside,
            button: eframe::egui::PointerButton::Primary,
            pressed,
            modifiers: eframe::egui::Modifiers::default(),
        });
        h.run_steps(1);
    }
    settle(&mut h);
    h.state().restart.newer.set(true);
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(restarts(&rec), 1, "calls: {:?}", rec.calls());
}

#[test]
fn newer_code_restarts_an_idle_window_without_any_other_wake() {
    let (mut h, rec) = window();
    h.state().restart.newer.set(true);
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(restarts(&rec), 1, "calls: {:?}", rec.calls());
}

#[test]
fn a_window_a_restart_opened_restarts_again_when_main_is_newer_once_more() {
    let (mut h, rec) = window();
    h.state_mut().restart.tried = Some("x".into());
    h.state().restart.newer.set(false);
    settle(&mut h);
    h.state().restart.newer.set(true);
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(restarts(&rec), 1, "calls: {:?}", rec.calls());
}

#[test]
fn a_window_a_restart_opened_restarts_once_when_main_moves_to_a_new_sha() {
    let (mut h, rec) = window();
    h.state_mut().restart.tried = Some("A".into());
    h.state().restart.newer.set_main(Some("A"));
    h.state().restart.newer.set(true);
    settle(&mut h);
    std::thread::sleep(std::time::Duration::from_millis(200));
    settle(&mut h);
    assert_eq!(restarts(&rec), 0, "calls: {:?}", rec.calls());
    h.state().restart.newer.set_main(Some("B"));
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(restarts(&rec), 1, "calls: {:?}", rec.calls());
    assert_eq!(h.state().restart.tried.as_deref(), Some("B"));
    std::thread::sleep(std::time::Duration::from_millis(200));
    settle(&mut h);
    assert_eq!(restarts(&rec), 1, "calls: {:?}", rec.calls());
}

#[test]
fn newer_is_unknown_until_a_fetch_says() {
    let n = Newer::default();
    assert_eq!(n.get(), None);
    n.set(false);
    assert_eq!(n.get(), Some(false));
    n.set(true);
    assert_eq!(n.get(), Some(true));
}

#[test]
fn a_window_a_restart_opened_does_not_restart_again_while_main_stays_ahead_of_it() {
    let (mut h, rec) = window();
    h.state_mut().restart.tried = Some("x".into());
    h.state().restart.newer.set(true);
    settle(&mut h);
    std::thread::sleep(std::time::Duration::from_millis(200));
    settle(&mut h);
    assert_eq!(restarts(&rec), 0, "calls: {:?}", rec.calls());
}

#[test]
fn the_update_button_is_enabled_with_newer_code_while_auto_update_is_ticked() {
    let (mut h, _rec) = window();
    h.state().restart.newer.set(true);
    settle(&mut h);
    h.state_mut().restart.tried = Some("x".into());
    click(&mut h, "Update", 0);
    let button = h
        .query_all(
            egui_kittest::kittest::By::new()
                .label("Update")
                .role(eframe::egui::accesskit::Role::Button),
        )
        .last()
        .unwrap();
    assert!(
        !button.accesskit_node().is_disabled(),
        "the popup's Update button is greyed"
    );
}

#[test]
fn a_fetch_that_changes_newer_wakes_the_idle_window() {
    let ctx = eframe::egui::Context::default();
    let wakes = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = Arc::clone(&wakes);
    ctx.set_request_repaint_callback(move |_| {
        counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    });
    let newer = Newer::waking(std::sync::Arc::new(std::sync::Mutex::new(Some(
        ctx.clone(),
    ))));
    newer.set(true);
    assert_eq!(
        wakes.load(std::sync::atomic::Ordering::Relaxed),
        1,
        "the flip to newer drew no frame"
    );
    newer.set(true);
    assert_eq!(
        wakes.load(std::sync::atomic::Ordering::Relaxed),
        1,
        "the same answer woke the window again"
    );
    ctx.run_ui(eframe::egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    newer.set(false);
    assert_eq!(wakes.load(std::sync::atomic::Ordering::Relaxed), 2);
}

#[test]
fn a_newer_with_no_window_yet_wakes_nobody() {
    let newer = Newer::waking(std::sync::Arc::default());
    newer.set(true);
    assert_eq!(newer.get(), Some(true));
}

fn wait_calls(rec: &Recorder, n: usize) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while rec.calls().len() < n && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn logic_starts_auto_update_without_drawing_a_frame() {
    let rec = Recorder::new();
    let mut b = prw_dev::Board::running(common::saved(), Arc::new(rec.clone()));
    b.restart.newer.set(true);
    let ctx = eframe::egui::Context::default();
    b.logic(&ctx);
    wait_calls(&rec, 1);
    assert!(b.restart.building, "logic did not start building");
    assert_eq!(restarts(&rec), 1, "calls: {:?}", rec.calls());
}

#[test]
fn logic_starts_nothing_when_auto_update_is_off() {
    let rec = Recorder::new();
    let mut b = prw_dev::Board::running(common::saved(), Arc::new(rec.clone()));
    b.switches.insert(prw_dev::restart::AUTO.into(), false);
    b.restart.newer.set(true);
    let ctx = eframe::egui::Context::default();
    b.logic(&ctx);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(!b.restart.building);
    assert_eq!(restarts(&rec), 0, "calls: {:?}", rec.calls());
}

#[test]
fn button_after_logic_shows_building_and_starts_no_second_build() {
    let rec = Recorder::new();
    let mut b = prw_dev::Board::running(common::saved(), Arc::new(rec.clone()));
    b.restart.newer.set(true);
    let ctx = eframe::egui::Context::default();
    b.logic(&ctx);
    wait_calls(&rec, 1);
    assert_eq!(restarts(&rec), 1, "calls: {:?}", rec.calls());
    let mut h = egui_kittest::Harness::builder()
        .allow_missing_glyphs()
        .with_size(eframe::egui::vec2(200.0, 40.0))
        .build_ui_state(
            |ui, b: &mut prw_dev::Board| prw_dev::restart::button(ui, b),
            b,
        );
    h.run_steps(1);
    assert!(h.query_by_label("Building…").is_some());
    assert_eq!(restarts(&rec), 1, "calls: {:?}", rec.calls());
}
