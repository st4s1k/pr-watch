// The Topics section under the lanes (src/topicscard.rs), and the Lanes title that folds the group. A temp tools
// folder with three topics, never the live dev/topics.
mod common;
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
            "follow-up (dug; next a picture, then a yes)",
        );
        w.topic("b", "The second thing waits for the maintainer.", "waiting");
        w.topic("c", "The third thing is done.", "closed 2026-11-04");
        w.topic(
            "d",
            "The fourth thing is picked and queued.",
            "settled, item queued",
        );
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

/// The board in a tall window with the top cards folded, so the lanes and the topics are what shows
fn board(w: &World) -> H {
    let mut b = Board::new(saved());
    for k in [
        "RUNNERS", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS", "TOOLS", "REFACTOR",
    ] {
        b.folded.insert(k.to_string());
    }
    b.tools = Some(w.0.clone());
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

#[test]
fn a_row_per_topic_waiting_first_and_the_closed_ones_in_a_closed_fold() {
    let w = World::new("rows");
    let mut h = board(&w);
    let (b, a) = (
        row(&h, "b").expect("no row b"),
        row(&h, "a").expect("no row a"),
    );
    assert!(b.min.y < a.min.y, "the waiting topic is not first");
    assert_eq!(b.height(), 22.0);
    // the heading counts each state word too ("1 follow-up"), so the word is looked for inside row a
    let in_row = h
        .query_all_by_label("follow-up")
        .any(|n| a.contains(n.rect().center()));
    assert!(in_row, "a row shows the state word, not its reason");
    assert_eq!(a.height(), 22.0);
    assert!(
        row(&h, "d").is_some(),
        "a settled topic (picked, queued) is not closed: its row stays in the list"
    );
    assert!(
        row(&h, "c").is_none(),
        "a closed topic shows with its fold closed"
    );
    assert!(
        card(&h, "TOPICS").frame.min.y > card(&h, "QUEUES").frame.max.y - 1.0,
        "Topics is not under Lanes"
    );
    fold(&mut h, "Closed");
    assert!(row(&h, "c").is_some(), "no closed row once its fold opens");
    let frame = card(&h, "TOPICS").frame;
    picture(&mut h, "topics-card", Some(frame));
}

#[test]
fn a_click_opens_a_row_to_its_whole_line_and_its_file_and_a_second_click_shuts_it() {
    let w = World::new("open");
    let mut h = board(&w);
    assert!(h.query_by_label("~/.pr-watch-dev/topics/a.md").is_none());
    h.get_by_role_and_label(Role::Button, "topic a").click();
    settle(&mut h);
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
    fs::remove_file(w.0.join("topics/a.md")).unwrap();
    settle(&mut h);
    assert!(
        row(&h, "a").is_some(),
        "the folder was read again without a board read"
    );
    h.state_mut().reading(Ok(saved()));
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
    let h = board(&w);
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
    let lane = |h: &H| h.query_by_label("fold Features").is_some();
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
    fold(&mut h, "Features"); // a lane's own fold still works inside the group
    assert!(
        !h.state().folded.contains("FEATURES"),
        "the lane's own fold does not open"
    );
    assert!(!h.state().folded.contains("QUEUES"));
}
