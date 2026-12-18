use crate::common;
use common::{card, fold, picture, saved, settle, H};

use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use prw_dev::Board;
use std::fs;
use std::path::{Path, PathBuf};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("topicscard-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("topics")).unwrap();
        let w = World(dir);
        w.topic(
            "a",
            "Follow up on the first thing.",
            "open (multi-step investigation)",
        );
        w.topic("b", "The second thing needs a pick.", "asking");
        w.topic("c", "The third thing has an invalid state.", "waiting");
        w.topic("d", "The fourth thing has a stray state.", "done");
        w
    }
    fn topic(&self, name: &str, line: &str, state: &str) {
        fs::write(
            self.0.join(format!("topics/{name}.md")),
            format!("# {name}\n\n{line}\n\nState: {state}. Opened: 2026-11-01\n"),
        )
        .unwrap();
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn board(w: &World) -> H {
    let mut b = Board::new(saved());
    for k in [
        "RUNNERS", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS", "TOOLS", "REFACTOR",
    ] {
        b.folded.insert(k.to_string());
    }
    b.tools = Some(w.0.clone());
    b.topics = Some(prw_dev::topics::open(&w.0));
    let mut h = common::drawn_from(b, 700.0);
    settle(&mut h);
    h
}

fn row(h: &H, stem: &str) -> Option<eframe::egui::Rect> {
    h.query_by(|n| {
        n.label().as_deref() == Some(&format!("topic {stem}")) && n.role() == Role::Button
    })
    .map(|n| n.rect())
}

fn unfold(h: &mut H, title: &str) {
    fold(h, title);
    common::tall(h);
}

fn in_topics_heading(h: &H, word: &str) -> Option<eframe::egui::Rect> {
    let frame = card(h, "TOPICS").frame;
    h.query_all_by_label(word)
        .map(|n| n.rect())
        .find(|r| frame.contains(r.center()))
}

#[test]
fn state_folds_and_heading_counts_follow_fixed_two_buckets() {
    let w = World::new("order");
    w.topic("ask", "Needs a yes.", "asking (needs a yes)");
    w.topic("o", "In progress.", "open");
    w.topic("z", "Custom state.", "zebra");
    let mut h = board(&w);
    let expected = ["Needs you", "Open"];
    let count_xs: Vec<f32> = expected
        .iter()
        .map(|word| {
            in_topics_heading(&h, word)
                .unwrap_or_else(|| panic!("no {word} in Topics heading"))
                .min
                .x
        })
        .collect();
    assert!(
        count_xs.windows(2).all(|pair| pair[0] < pair[1]),
        "heading counts out of order: {count_xs:?}"
    );
    for stray in ["waiting", "done", "zebra", "no state"] {
        assert!(
            in_topics_heading(&h, stray).is_none(),
            "stray bucket {stray} should not appear in Topics heading"
        );
    }
    unfold(&mut h, "Topics");
    let fold_ys: Vec<f32> = expected
        .iter()
        .map(|word| h.get_by_label(&format!("fold {word}")).rect().min.y)
        .collect();
    assert!(
        fold_ys.windows(2).all(|pair| pair[0] < pair[1]),
        "state folds out of order: {fold_ys:?}"
    );
    assert!(
        card(&h, "TOPICS").frame.min.y > card(&h, "QUEUES").frame.max.y - 1.0,
        "Topics is not under Lanes"
    );
    let frame = card(&h, "TOPICS").frame;
    picture(&mut h, "topics-card", Some(frame));
}

#[test]
fn only_needs_you_starts_open_while_topics_and_open_bucket_start_folded() {
    let w = World::new("start-state");
    w.topic("ask", "Needs a yes.", "asking (needs a yes)");
    w.topic("o", "In progress.", "open");
    let mut h = board(&w);
    assert!(h.state().folded.contains("TOPICS"));
    assert!(h.query_by_label("fold Needs you").is_none());
    assert!(row(&h, "ask").is_none());
    unfold(&mut h, "Topics");
    assert!(row(&h, "ask").is_some(), "Needs you should start open");
    assert!(row(&h, "b").is_some(), "Needs you should start open");
    for stem in ["o", "a", "c", "d"] {
        assert!(
            row(&h, stem).is_none(),
            "{stem} should start folded or excluded"
        );
    }
}

#[test]
fn a_fold_opened_by_the_maintainer_stays_open_after_a_board_read() {
    let w = World::new("stays-open");
    let mut h = board(&w);
    unfold(&mut h, "Topics");
    unfold(&mut h, "Open");
    assert!(row(&h, "a").is_some());
    let mut next = saved();
    next["topics"] = serde_json::to_value(prw_dev::topics::open(&w.0)).unwrap();
    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &next,
        ))));
    settle(&mut h);
    assert!(
        !h.state().folded.contains("TOPICS"),
        "Topics folded back after a board read"
    );
    assert!(
        row(&h, "a").is_some(),
        "Open fold closed after a board read"
    );
}

#[test]
fn heading_counts_show_while_topics_is_folded() {
    let w = World::new("folded-counts");
    let h = board(&w);
    assert!(h.state().folded.contains("TOPICS"));
    for word in ["Needs you", "Open"] {
        assert!(
            in_topics_heading(&h, word).is_some(),
            "missing heading count for {word} while Topics is folded"
        );
    }
}

#[test]
fn a_row_hides_its_state_word_and_clicks_open_its_line_and_path() {
    let w = World::new("open");
    let mut h = board(&w);
    unfold(&mut h, "Topics");
    unfold(&mut h, "Open");
    let a = row(&h, "a").expect("no row a");
    assert_eq!(a.height(), 22.0);
    let in_row = h
        .query_all_by_label("open")
        .any(|n| a.contains(n.rect().center()));
    assert!(!in_row, "a row should not show its state word");
    assert!(h.query_by_label("~/.pr-watch-dev/topics/a.md").is_none());
    h.get_by_role_and_label(Role::Button, "topic a").click();
    settle(&mut h);
    common::tall(&mut h);
    assert!(
        h.query_by_label("~/.pr-watch-dev/topics/a.md").is_some(),
        "no file path under the open row"
    );
    assert!(
        h.query_all_by_label("Follow up on the first thing.")
            .count()
            >= 1
    );
    h.get_by_role_and_label(Role::Button, "topic a").click();
    settle(&mut h);
    assert!(
        h.query_by_label("~/.pr-watch-dev/topics/a.md").is_none(),
        "the row stays open after a second click"
    );
}

#[test]
fn the_folder_is_read_at_the_board_read_and_not_at_each_frame() {
    let w = World::new("cache");
    let mut h = board(&w);
    unfold(&mut h, "Topics");
    unfold(&mut h, "Open");
    fs::remove_file(w.0.join("topics/a.md")).unwrap();
    settle(&mut h);
    assert!(
        row(&h, "a").is_some(),
        "the folder was read again without a board read"
    );
    let mut next = saved();
    next["topics"] = serde_json::to_value(prw_dev::topics::open(&w.0)).unwrap();
    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &next,
        ))));
    settle(&mut h);
    assert!(
        row(&h, "a").is_none(),
        "the board read did not read the folder again"
    );
}

#[test]
fn no_topics_says_so_and_no_tools_folder_draws_nothing() {
    let w = World::new("none");
    for n in ["a", "b", "c", "d"] {
        fs::remove_file(w.0.join(format!("topics/{n}.md"))).unwrap();
    }
    let mut h = board(&w);
    unfold(&mut h, "Topics");
    assert!(h.query_by_label("No open topics.").is_some());
    let mut b = Board::new(saved());
    b.tools = None;
    let h = common::drawn_from(b, 700.0);
    assert!(h.query_by_label("fold Topics").is_none());
}

#[test]
fn the_queues_title_folds_the_group_and_each_lane_keeps_its_own_fold() {
    let w = World::new("queues");
    let mut h = board(&w);
    let lane = |h: &H| h.query_by_label("fold App features").is_some();
    assert!(lane(&h), "the lanes are not under an open Lanes");
    fold(&mut h, "Lanes");
    assert!(!lane(&h), "the lanes stay after Lanes folds");
    assert!(
        h.query_by_label("fold Topics").is_some(),
        "Topics folded with Lanes"
    );
    assert!(h.get_by_label("Lanes").rect().min.y < card(&h, "TOPICS").frame.min.y);
    fold(&mut h, "Lanes");
    assert!(lane(&h), "the lanes do not come back");
    fold(&mut h, "App features");
    assert!(
        !h.state().folded.contains("FEATURES"),
        "the lane's own fold does not open"
    );
    assert!(!h.state().folded.contains("QUEUES"));
}

#[test]
fn a_board_read_with_the_same_topics_does_not_parse_them_again() {
    let w = World::new("same-topics");
    let mut h = board(&w);
    let mut next = saved();
    next["topics"] = serde_json::to_value(prw_dev::topics::open(&w.0)).unwrap();
    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &next,
        ))));
    h.state_mut().topics = Some(Vec::new());
    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &next,
        ))));
    assert_eq!(h.state().topics, Some(Vec::new()));
}
