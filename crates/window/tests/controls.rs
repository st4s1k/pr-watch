#![allow(clippy::disallowed_methods)]
mod common;
#[path = "controls/list.rs"]
mod list;
#[path = "controls/scene.rs"]
mod scene;
#[path = "controls/scenes.rs"]
mod scenes;
#[path = "controls/scenes_bars.rs"]
mod scenes_bars;
#[path = "controls/scenes_chat.rs"]
mod scenes_chat;
#[path = "controls/scenes_mine.rs"]
mod scenes_mine;
#[path = "controls/scenes_panel.rs"]
mod scenes_panel;
#[path = "controls/scenes_panes.rs"]
mod scenes_panes;
#[path = "controls/scenes_prs.rs"]
mod scenes_prs;
#[path = "controls/scenes_reviews.rs"]
mod scenes_reviews;
#[path = "controls/scenes_settings.rs"]
mod scenes_settings;
#[path = "controls/scenes_tickets.rs"]
mod scenes_tickets;
#[path = "controls/scenes_tools.rs"]
mod scenes_tools;
#[path = "controls/shown.rs"]
mod shown;
#[path = "controls/stage.rs"]
mod stage;
#[path = "controls/worlds.rs"]
mod worlds;
#[path = "controls/worlds_mine.rs"]
mod worlds_mine;

use list::{Control, Listed};
use scenes::Scenes;
use stage::Stage;

#[test]
fn every_line_of_the_list_says_what_the_window_does_with_it() {
    let lines = Listed::read();
    let bad: Vec<String> = lines.iter().filter_map(Listed::unsaid).collect();
    assert!(
        bad.is_empty(),
        "these lines have no window segment (`· window: <pane> › <label>`, `· window: dropped · DECISIONS \"...\"` or \
         `· window: missing`):\n{}",
        bad.join("\n")
    );
}

#[test]
fn a_dropped_line_names_a_decision_that_exists() {
    let titles = Listed::decision_titles();
    let bad: Vec<String> = Listed::read()
        .iter()
        .flat_map(Listed::dropped)
        .filter(|(_, title)| {
            title.is_empty() || !titles.iter().any(|known| known.starts_with(title.as_str()))
        })
        .map(|(line, title)| format!("{line}\n  no DECISIONS entry starts with \"{title}\""))
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

const WALKERS: usize = 4;

#[test]
fn a_control_the_window_has_presses_and_sends_what_its_line_names() {
    let mut found: Vec<(usize, String)> = std::thread::scope(|scope| {
        let walkers: Vec<_> = (0..WALKERS)
            .map(|walker| {
                std::thread::Builder::new()
                    .name(format!("walk{walker}"))
                    .spawn_scoped(scope, move || walk_share(walker))
                    .unwrap()
            })
            .collect();
        walkers
            .into_iter()
            .flat_map(|walker| walker.join().unwrap())
            .collect()
    });
    found.sort();
    let bad: Vec<String> = found.into_iter().map(|(_, why)| why).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn walk_share(walker: usize) -> Vec<(usize, String)> {
    let scenes = Scenes::all();
    let lines = Listed::read();
    lines
        .iter()
        .flat_map(|listed| {
            listed
                .controls()
                .into_iter()
                .map(move |control| (listed, control))
        })
        .enumerate()
        .skip(walker)
        .step_by(WALKERS)
        .filter_map(|(at, (listed, control))| {
            let why = match scenes.of(listed, &control) {
                None => format!(
                    "{}\n  no pane has `{}`: the window has no scene for it",
                    listed.text,
                    control.key()
                ),
                Some(scene) => {
                    let why = Stage::walk(scene, listed, &control).err()?;
                    format!("{}\n  {}: {why}", listed.text, control.key())
                }
            };
            Some((at, why))
        })
        .collect()
}

#[test]
fn a_scene_belongs_to_a_line_of_the_list() {
    let lines = Listed::read();
    let known: Vec<String> = lines
        .iter()
        .flat_map(Listed::controls)
        .map(|control: Control| control.key())
        .collect();
    let scenes = Scenes::all();
    let stale: Vec<&str> = scenes
        .keys()
        .filter(|key| !known.iter().any(|one| one == key))
        .collect();
    assert!(
        stale.is_empty(),
        "a scene no line of the list names (a control that moved or was renamed edits its line in the same commit): {stale:?}"
    );
}

#[test]
fn a_control_marked_missing_is_still_missing() {
    let scenes = Scenes::all();
    let found: Vec<String> = Listed::read()
        .iter()
        .flat_map(Listed::missing)
        .filter(|(_, key)| scenes.has(key))
        .map(|(line, key)| {
            format!("{line}\n  the window has `{key}` now: give the line its segment")
        })
        .collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
#[ignore = "part 36 deletes the page: run it with --run-ignored to list what the window still lacks"]
fn no_listed_control_is_missing_from_the_window() {
    let missing: Vec<String> = Listed::read()
        .iter()
        .filter(|listed| listed.is_missing())
        .map(|listed| listed.text.clone())
        .collect();
    assert!(
        missing.is_empty(),
        "{} lines the window does not have yet:\n{}",
        missing.len(),
        missing.join("\n")
    );
}

mod walk {
    use super::*;
    use crate::scene::{Scene, Target};
    use crate::worlds::Worlds;
    use prw_window::pane::Pane;

    fn walked(line: &str, scene: &Scene) -> Result<(), String> {
        let listed = Listed::of(line);
        let control = listed.controls().remove(0);
        Stage::walk(scene, &listed, &control)
    }

    #[test]
    fn a_line_whose_pane_has_no_control_of_its_label_fails_with_the_line() {
        let why = walked(
            "- A button the pane lost (button) · `POST /api/action run` · window: My PRs › A button the pane lost",
            &Scene::of("My PRs › A button the pane lost", Pane::List, Worlds::prs)
                .sends("POST /api/action run"),
        )
        .expect_err("the pane has no such button");
        assert!(
            why.starts_with("no control labelled \"A button the pane lost\""),
            "{why}"
        );
    }

    #[test]
    fn a_line_with_no_window_segment_fails_with_its_line() {
        let line =
            "- Export (button) · `POST /api/terminal/export` · rust-sessions · test: session_page";
        assert_eq!(
            Listed::of(line).unsaid().as_deref(),
            Some(&line[2..]),
            "the line itself is what is said"
        );
        assert!(
            Listed::of(&format!("{line} · window: missing Sessions › Export"))
                .unsaid()
                .is_none()
        );
    }

    #[test]
    fn a_line_marked_asks_first_whose_button_sends_at_once_fails() {
        let why = walked(
            "- Check now (button) · `POST /api/action run` · window: Top bar › Check now · asks first",
            &Scene::of("Top bar › Check now", Pane::List, Worlds::prs)
                .sends("POST /api/action run")
                .asks(Target::last("Check now")),
        )
        .expect_err("Check now sends at once");
        assert!(why.contains("before its question was answered"), "{why}");
    }

    #[test]
    fn a_line_that_does_not_say_asks_first_fails_when_the_window_asks() {
        let why = walked(
            "- Stop (button) · `POST /api/action review-stop` · window: My PRs › Stop",
            &Scene::of("My PRs › Stop", Pane::List, Worlds::running_prs)
                .after(&[Target::row("Cache the ledger totals")])
                .sends("POST /api/action review-stop")
                .asks(Target::last("Stop")),
        )
        .expect_err("Stop asks first");
        assert!(why.contains("does not say `asks first`"), "{why}");
    }

    #[test]
    fn a_line_marked_asks_first_shows_its_question_and_sends_only_after_its_yes() {
        walked(
            "- Stop (button) · `POST /api/action review-stop` · window: My PRs › Stop · asks first",
            &Scene::of("My PRs › Stop", Pane::List, Worlds::running_prs)
                .after(&[Target::row("Cache the ledger totals")])
                .sends("POST /api/action review-stop")
                .asks(Target::last("Stop")),
        )
        .expect("Stop asks, Cancel sends nothing and the red Stop sends");
    }

    #[test]
    fn a_press_sends_the_request_its_line_names_and_no_other() {
        let line = "- Check now (button) · `POST /api/action run` · window: Top bar › Check now";
        walked(
            line,
            &Scene::of("Top bar › Check now", Pane::List, Worlds::prs)
                .sends("POST /api/action run"),
        )
        .expect("it sends run");
        let why = walked(
            line,
            &Scene::of("Top bar › Check now", Pane::List, Worlds::prs)
                .sends("POST /api/action review-now"),
        )
        .expect_err("the line does not name review-now");
        assert!(why.contains("the line does not name"), "{why}");
        let why = Stage::run(
            &Scene::of("Top bar › Check now", Pane::List, Worlds::prs)
                .sends("POST /api/action review-now"),
        )
        .expect_err("Check now sends run, not review-now");
        assert!(why.contains("did not reach prw"), "{why}");
    }

    const NEWER: &str = "- Newer (button) · `GET /api/activity` · window: Activity › Newer";

    fn newer() -> Scene {
        Scene::of("Activity › Newer", Pane::Activity, Worlds::prs).sends("GET /api/activity")
    }

    #[test]
    fn a_listed_control_drawn_disabled_fails_and_is_named() {
        let why = walked(NEWER, &newer()).expect_err("page 1 has no newer page");
        assert!(
            why.contains("Newer") && why.contains("drawn disabled"),
            "{why}"
        );
    }

    #[test]
    fn a_disabled_control_whose_line_says_why_passes() {
        walked(
            &format!("{NEWER} · locked: page 1 has no newer page"),
            &newer(),
        )
        .expect("the line says why");
    }

    #[test]
    fn a_line_that_says_locked_fails_when_the_control_can_be_pressed() {
        let why = walked(
            "- Check now (button) · `POST /api/action run` · window: Top bar › Check now · locked: x",
            &Scene::of("Top bar › Check now", Pane::List, Worlds::prs).sends("POST /api/action run"),
        )
        .expect_err("Check now can be pressed");
        assert!(why.contains("draws it enabled"), "{why}");
    }

    #[test]
    fn a_press_whose_label_already_shows_fails() {
        let why = Stage::run(
            &Scene::of("Settings › Checking", Pane::Settings, Worlds::prs).shows("Credentials"),
        )
        .expect_err("Credentials shows before the press");
        assert!(why.contains("already shows before the press"), "{why}");
    }

    #[test]
    fn a_timed_read_is_not_the_press_s_read() {
        let why = Stage::run(
            &Scene::of("Logs › Show the file", Pane::Logs, Worlds::prs).sends("GET /api/logs"),
        )
        .expect_err("the press sends only a POST");
        assert!(why.contains("did not reach prw"), "{why}");
    }

    #[test]
    fn a_line_marked_at_once_reads_its_words() {
        let line = Listed::of(
            "- Chat, End chat session (button) · `POST /api/chat/close` · window: Chat › End chat session · at once: Ending…",
        );
        let control = line.controls().remove(0);
        assert_eq!(control.label, "End chat session");
        assert_eq!(control.at_once.as_deref(), Some("Ending…"));
    }

    #[test]
    fn a_line_marked_at_once_fails_when_the_next_frame_does_not_show_its_words() {
        let why = walked(
            "- Check now (button) · `POST /api/action run` · window: Top bar › Check now · at once: Checking\u{2026}",
            &Scene::of("Top bar › Check now", Pane::List, Worlds::prs).sends("POST /api/action run"),
        )
        .expect_err("Check now shows no pending words");
        assert!(why.contains("before any answer"), "{why}");
    }

    #[test]
    fn a_line_marked_at_once_passes_when_the_next_frame_shows_its_pending_words() {
        walked(
            "- Chat, End chat session (button) · `POST /api/chat/close` · window: Chat › End chat session · at once: Ending\u{2026}",
            &Scene::of("Chat › End chat session", Pane::Chat, Worlds::prs)
                .after(&[Target::label("New chat")])
                .sends("POST /api/chat/close"),
        )
        .expect("End chat session shows Ending… at once before any answer");
    }

    #[test]
    fn a_switch_marked_at_once_flipped_checks_flip_and_pending() {
        walked(
            "- Auto-fix of one PR (switch) · `POST /api/action thread-autofix` · window: My PRs › Auto-fix · at once: flipped",
            &Scene::of("My PRs › Auto-fix", Pane::List, Worlds::prs)
                .after(&[Target::row("Retry upload on timeout")])
                .sends("POST /api/action thread-autofix"),
        )
        .expect("Auto-fix flips and goes dim before any answer");
    }
}
