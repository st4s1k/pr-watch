use crate::common;

use common::watching::{self, update_world, window, words_of, Seen, Watching};
use eframe::egui;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::panelstate::Outside;
use prw_window::updateline::{Show, UpdateLine};
use std::sync::{Arc, Mutex};

const LINE: &str =
    "v1.261.17 available \u{b7} a PR check still ran after 5 min; nothing was changed";

fn open(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.run_steps(4);
    harness
}

fn waiting(why: &str) -> UpdateLine {
    let mut line = update_world();
    line.why = Some(why.into());
    line
}

fn button() -> UpdateLine {
    UpdateLine {
        show: Show::Button,
        why: None,
        ..update_world()
    }
}

fn nothing() -> UpdateLine {
    UpdateLine {
        show: Show::None,
        ..update_world()
    }
}

fn shown(harness: &Harness<'static, App>, words: &str) -> bool {
    harness
        .query_by_role_and_label(egui::Role::Button, words)
        .is_some()
}

fn updates(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().updates
}

#[test]
fn the_world_has_a_line_with_its_reason_and_notes() {
    let line = update_world();
    assert_eq!(line.show, Show::Line);
    assert_eq!(line.said(), LINE);
    assert_eq!(line.dialog.notes.len(), 2);
    assert_eq!(line.dialog.notes[0].parts[0].title, "Fixed");
}

#[test]
fn each_reason_a_release_waits_shows_its_words_and_no_button() {
    let reasons = [
        "a PR check still ran after 5 min; nothing was changed",
        "Uncommitted changes: commit or stash them first.",
        "1 local commit is not in v1.261.17: rebase or reset it first.",
        "the download failed",
    ];
    for (at, why) in reasons.into_iter().enumerate() {
        let (prw, _) = Watching::new();
        let harness = open(
            &format!("updateline-reason-{at}.json"),
            prw.update_answers(vec![Ok(waiting(why))]),
        );
        let said = format!("v1.261.17 available \u{b7} {why}");
        assert!(shown(&harness, &said), "the line says: {said}");
        assert!(
            !shown(&harness, "Update"),
            "a release that waits has no button: {why}"
        );
    }
}

#[test]
fn auto_update_off_keeps_the_button_and_the_release_is_in_its_hover() {
    let (prw, _) = Watching::new();
    let harness = open(
        "updateline-button.json",
        prw.update_answers(vec![Ok(button())]),
    );
    assert!(shown(&harness, "Update"), "the button stays");
    assert!(
        !shown(&harness, "v1.261.17 available"),
        "the button is not the line"
    );
}

#[test]
fn nothing_shows_while_the_release_comes_by_itself() {
    let (prw, _) = Watching::new();
    let harness = open(
        "updateline-none.json",
        prw.update_answers(vec![Ok(nothing())]),
    );
    assert!(!shown(&harness, "Update"));
    assert!(harness.query_by_label_contains("available").is_none());
}

#[cfg(feature = "plus")]
#[test]
fn a_failed_read_keeps_the_line() {
    let (prw, seen) = Watching::new();
    let prw = prw.update_answers(vec![
        Ok(update_world()),
        Err("prw serve is not running".into()),
    ]);
    let mut harness = open("updateline-failed.json", prw);
    assert!(shown(&harness, LINE));
    let before = seen.lock().unwrap().update_reads;
    harness.get_by_label("Refresh My PRs").click();
    harness.run_steps(8);
    assert_eq!(seen.lock().unwrap().update_reads, before + 1);
    assert!(
        shown(&harness, LINE),
        "the line stays after a read that failed"
    );
}

#[test]
fn a_press_opens_the_dialog_with_the_notes_and_cancel_closes_it() {
    let (prw, seen) = Watching::new();
    let mut harness = open(
        "updateline-dialog.json",
        prw.update_answers(vec![Ok(update_world())]),
    );
    assert!(harness.query_by_label("Update available").is_none());
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness.get_by_label("Update available");
    harness.get_by_label(
        "v1.261.16 \u{2192} v1.261.17 \u{b7} the newest release on github.com/st4s1k/pr-watch",
    );
    harness.get_by_label("v1.261.17 \u{b7} 2026-11-23");
    harness.get_by_label("A paused review keeps its place in line after a restart.");
    harness.get_by_label("v1.261.16 \u{b7} 2026-11-22");
    harness.get_by_label("Cancel").click();
    harness.run_steps(6);
    assert!(harness.query_by_label("Update available").is_none());
    assert_eq!(updates(&seen), 0, "Cancel installs nothing");
}

fn no_marks_in<State>(harness: &Harness<'_, State>) {
    assert!(harness
        .query_all(egui_kittest::kittest::By::new().label_contains("**"))
        .next()
        .is_none());
    assert!(harness
        .query_all(egui_kittest::kittest::By::new().label_contains("`"))
        .next()
        .is_none());
    assert!(
        harness
            .query_all(egui_kittest::kittest::By::new().label_contains("- "))
            .all(|node| !words_of(&node).starts_with("- ")),
        "a text starts with a dash"
    );
    harness.get_by_label_contains("Added");
    harness.get_by_label_contains("prw press question <KEY>");
}

#[test]
fn the_notes_show_bullets_bold_and_code_with_no_marks() {
    let (prw, _seen) = Watching::new();
    let mut world = update_world();
    world.dialog.notes[0]
        .lines
        .push("- **Added** Press with `prw press question <KEY>`.".to_string());
    let mut harness = open("updateline-marks.json", prw.update_answers(vec![Ok(world)]));
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    no_marks_in(&harness);
    harness.get_by_label("A paused review keeps its place in line after a restart.");
}

#[test]
#[should_panic(expected = "a text starts with a dash")]
fn no_marks_in_sees_a_label_that_starts_with_a_dash() {
    let harness = Harness::new_ui(|ui| {
        ui.label("- Added prw press question <KEY>");
    });
    no_marks_in(&harness);
}

#[test]
fn a_note_title_is_never_markdown() {
    let (prw, _seen) = Watching::new();
    let mut world = update_world();
    world.dialog.notes[0].title = "**Kept** v1.261.17".to_string();
    let mut harness = open("updateline-title.json", prw.update_answers(vec![Ok(world)]));
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness.get_by_label("**Kept** v1.261.17");
}

#[test]
fn escape_closes_the_dialog_and_installs_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = open(
        "updateline-escape.json",
        prw.update_answers(vec![Ok(button())]),
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Update")
        .click();
    harness.run_steps(8);
    harness.get_by_label("Update available");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(6);
    assert!(harness.query_by_label("Update available").is_none());
    assert_eq!(updates(&seen), 0);
}

#[test]
fn the_dialog_opens_on_cancel_so_enter_installs_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = open(
        "updateline-focus.json",
        prw.update_answers(vec![Ok(update_world())]),
    );
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    assert!(harness.get_by_label("Cancel").accesskit_node().is_focused());
    harness.key_press(egui::Key::Enter);
    harness.run_steps(6);
    assert!(harness.query_by_label("Update available").is_none());
    assert_eq!(updates(&seen), 0);
}

#[test]
fn update_now_installs_once_and_the_dialog_says_how_it_went() {
    let (prw, seen) = Watching::new();
    let prw = prw
        .update_answers(vec![Ok(update_world())])
        .update_now_answers(vec![Ok("updated v1.261.16 -> v1.261.17".into())]);
    let mut harness = open("updateline-now.json", prw);
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness
        .get_by_role_and_label(egui::Role::Button, "Update now")
        .click();
    harness.run_steps(8);
    assert_eq!(updates(&seen), 1, "one press, one update");
    harness.get_by_label("updated v1.261.16 -> v1.261.17");
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Button, "Update now")
            .is_none(),
        "the answer replaces the notes and the button"
    );
    harness.get_by_label("Done").click();
    harness.run_steps(6);
    assert!(harness.query_by_label("Update available").is_none());
}

#[test]
fn the_dialog_opened_after_a_finished_install_offers_update_now_again() {
    let (prw, _seen) = Watching::new();
    let prw = prw
        .update_answers(vec![Ok(update_world()), Ok(update_world())])
        .update_now_answers(vec![Err("the download failed".into())]);
    let mut harness = open("updateline-again.json", prw);
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness
        .get_by_role_and_label(egui::Role::Button, "Update now")
        .click();
    harness.run_steps(8);
    harness.get_by_label("Done").click();
    harness.run_steps(6);
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    assert!(shown(&harness, "Update now"));
    harness.get_by_label("A paused review keeps its place in line after a restart.");
    assert!(harness.query_by_label("the download failed").is_none());
}

fn update_pressed_in_the_menu_bar_while_one_installs(
    name: &str,
) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let prw = prw
        .update_answers(vec![Ok(update_world())])
        .holding_updates();
    let mut harness = open(name, prw);
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness
        .get_by_role_and_label(egui::Role::Button, "Update now")
        .click();
    harness.run_steps(8);
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .panel_outside(Outside::Update, &ctx, 1.0);
    harness.run_steps(8);
    (harness, seen)
}

fn answer_the_install(seen: &Arc<Mutex<Seen>>, answer: Result<String, String>) {
    let held = seen.lock().unwrap().held_updates.pop();
    held.expect("an install on its way")
        .send(answer)
        .expect("the window still waits for the install");
}

#[test]
fn update_in_the_menu_bar_shows_the_install_that_runs_and_how_it_went() {
    let (mut harness, seen) =
        update_pressed_in_the_menu_bar_while_one_installs("updateline-running.json");
    harness.get_by_label("Installing the new version\u{2026}");
    assert!(!shown(&harness, "Update now"));
    assert_eq!(updates(&seen), 1);
    answer_the_install(&seen, Ok("updated v1.261.16 -> v1.261.17".into()));
    harness.run_steps(8);
    harness.get_by_label("updated v1.261.16 -> v1.261.17");
}

#[test]
fn update_in_the_menu_bar_keeps_the_reason_a_running_install_fails() {
    let (mut harness, seen) =
        update_pressed_in_the_menu_bar_while_one_installs("updateline-running-fails.json");
    answer_the_install(&seen, Err("the download failed".into()));
    harness.run_steps(8);
    harness.get_by_label("the download failed");
    assert_eq!(updates(&seen), 1);
}

#[test]
fn a_refused_update_shows_why() {
    let (prw, seen) = Watching::new();
    let prw = prw
        .update_answers(vec![Ok(update_world())])
        .update_now_answers(vec![Err(
            "not updated: local changes to tracked files (a.rs)".into(),
        )]);
    let mut harness = open("updateline-refused.json", prw);
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness
        .get_by_role_and_label(egui::Role::Button, "Update now")
        .click();
    harness.run_steps(8);
    harness.get_by_label("not updated: local changes to tracked files (a.rs)");
    assert_eq!(updates(&seen), 1);
}

#[test]
fn a_diverged_copy_with_local_changes_shows_two_cause_lines() {
    let (prw, _seen) = Watching::new();
    let mut world = update_world();
    world.dialog.warnings = vec![
        "1 local commit is not in v1.261.17: rebase or reset it first.".to_string(),
        "Uncommitted changes: commit or stash them first.".to_string(),
    ];
    let mut harness = open(
        "updateline-causes.json",
        prw.update_answers(vec![Ok(world)]),
    );
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness.get_by_label("1 local commit is not in v1.261.17: rebase or reset it first.");
    harness.get_by_label("Uncommitted changes: commit or stash them first.");
    assert!(harness
        .query_all(egui_kittest::kittest::By::new().label_contains("have diverged"))
        .next()
        .is_none());
    assert_eq!(
        harness
            .query_all(egui_kittest::kittest::By::new().label_contains("local commit"))
            .count(),
        1
    );
}

#[test]
fn a_file_link_in_the_notes_opens_through_prw_and_says_when_it_could_not() {
    let dir = std::env::temp_dir().join(format!("prw-updateline-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let guide = dir.join("guide.md");
    std::fs::write(&guide, "x").unwrap();
    let log = dir.join("open.log");
    std::fs::remove_file(&log).ok();
    std::env::set_var("PRW_OPEN_LOG", &log);
    let (prw, seen) = Watching::new();
    let mut world = update_world();
    world.dialog.notes[0].lines = vec![format!("[the guide](file://{})", guide.display())];
    let mut harness = open("updateline-file.json", prw.update_answers(vec![Ok(world)]));
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness.get_by_label("the guide").click();
    harness.run_steps(4);
    assert_eq!(seen.lock().unwrap().opened, std::slice::from_ref(&guide));
    assert_eq!(std::fs::read_to_string(&log).unwrap_or_default(), "");
    let why = prw_core::OpenError::OpenerFailed(guide).to_string();
    let held = seen
        .lock()
        .unwrap()
        .held_opens
        .pop()
        .expect("an open on its way");
    held.send(Err(why.clone())).unwrap();
    harness.run_steps(4);
    harness.get_by_label(&why);
}

#[test]
fn a_file_link_that_could_not_open_leaves_no_line_in_the_dialog_opened_next() {
    let (prw, seen) = Watching::new();
    let mut world = update_world();
    world.dialog.notes[0].lines = vec!["[the guide](file:///gone/guide.md)".to_string()];
    let mut harness = open(
        "updateline-file-again.json",
        prw.update_answers(vec![Ok(world)]),
    );
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness.get_by_label("the guide").click();
    harness.run_steps(4);
    let held = seen.lock().unwrap().held_opens.pop();
    held.expect("an open on its way")
        .send(Err("the guide is gone".into()))
        .unwrap();
    harness.run_steps(4);
    harness.get_by_label("the guide is gone");
    harness.get_by_label("Cancel").click();
    harness.run_steps(6);
    assert!(harness.query_by_label("Update available").is_none());
    harness
        .get_by_role_and_label(egui::Role::Button, LINE)
        .click();
    harness.run_steps(8);
    harness.get_by_label("the guide");
    assert!(harness.query_by_label("the guide is gone").is_none());
}

#[test]
fn a_file_link_in_whats_new_opens_through_prw_and_says_when_it_could_not() {
    let guide = std::env::temp_dir().join(format!("prw-whatsnew-file-{}.md", std::process::id()));
    std::fs::write(&guide, "x").unwrap();
    let (prw, seen) = Watching::new();
    let mut news = update_world().dialog.notes;
    news[0].lines = vec![format!("[the guide](file://{})", guide.display())];
    let mut harness = open("whatsnew-file.json", prw.with_news(news));
    harness.state_mut().open_whats_new("v1.261.17");
    harness.run_steps(6);
    harness.get_by_label("the guide").click();
    harness.run_steps(4);
    assert_eq!(seen.lock().unwrap().opened, std::slice::from_ref(&guide));
    let why = prw_core::OpenError::OpenerFailed(guide).to_string();
    let held = seen
        .lock()
        .unwrap()
        .held_opens
        .pop()
        .expect("an open on its way");
    held.send(Err(why.clone())).unwrap();
    harness.run_steps(4);
    harness.get_by_label(&why);
}

#[test]
fn a_long_reason_shows_whole_where_the_top_bar_has_the_room() {
    let why = "Uncommitted changes in the folder PR Watch runs from: commit or stash them first.";
    let (prw, _) = Watching::new();
    let prw = prw.update_answers(vec![Ok(waiting(why))]);
    let mut harness =
        watching::window_sized("updateline-room.json", prw, egui::vec2(2200.0, 900.0));
    harness.run_steps(4);
    let cut = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text)
            if text.galley.text().contains("Uncommitted changes in") && text.galley.elided)
    });
    let shown = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text)
            if text.galley.text().contains("Uncommitted changes in"))
    });
    assert!(shown && !cut, "shown {shown}, cut {cut}");
}
