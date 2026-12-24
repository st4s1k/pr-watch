mod unit;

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

#[test]
fn needs_you_long_title_never_overlaps_discuss_and_shows_one_tooltip() {
    let w = World::new("long-needs-you");
    let long_title = "All builds on one real volume, not in an image file, across runners";
    fs::write(
        w.0.join("topics/long-title.md"),
        format!("# {long_title}\n\nMuted line that only fits with room.\n\nState: asking.\nOpened: 2026-12-18\n"),
    )
    .unwrap();
    for width in [320.0, 377.0, 700.0] {
        let mut b = Board::new(saved());
        b.folded.clear();
        for k in [
            "RUNNERS", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS", "TOOLS", "REFACTOR",
            "QUEUES",
        ] {
            b.folded.insert(k.to_string());
        }
        b.tools = Some(w.0.clone());
        b.topics = Some(prw_dev::topics::open(&w.0));
        let mut h = common::card_alone(prw_dev::panes::DevCard::Topics, width, 900.0, b);
        prw_ui::collision::assert_no_collisions(
            &h.ctx,
            &h.output().shapes,
            eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(width, 900.0),
            ),
        );
        let row_rect = row(&h, "long-title").expect("long-title row");
        let discuss = h
            .query_all(
                egui_kittest::kittest::By::new()
                    .label("Discuss")
                    .role(Role::Button),
            )
            .map(|n| n.rect())
            .find(|r| row_rect.contains(r.center()))
            .expect("Discuss button");
        let (texts, _) = common::texts_and_dots(&h);
        let title_rect = texts
            .iter()
            .filter(|t| {
                row_rect.contains(t.rect.center())
                    && (t.words.starts_with("All builds on one real volume")
                        || long_title.starts_with(t.words.trim_end_matches('…')))
            })
            .map(|t| t.rect)
            .fold(None::<eframe::egui::Rect>, |acc, r| {
                Some(acc.map_or(r, |a| a.union(r)))
            })
            .expect("title text");
        assert!(
            title_rect.right() <= discuss.left() + 0.5,
            "width {width}: title {title_rect:?} overlaps Discuss {discuss:?}",
        );
        if (width - 320.0).abs() < 0.5 {
            h.hover_at(title_rect.center());
            h.run_steps(8);
            let matches = h
                .query_all_by_label_contains(long_title)
                .filter(|n| {
                    let r = n.rect();
                    !row_rect.contains(r.center()) && r.width() > 1.0 && r.height() > 1.0
                })
                .count();
            assert_eq!(
                matches, 1,
                "expected 1 tooltip on truncated title, got {matches}"
            );
        }
    }
}

#[test]
fn topics_pane_draws_no_inner_topics_head_and_keeps_facts_and_digs() {
    let w = World::new("pane-head");
    w.topic("urg", "Needs attention.", "asking (urgent)");
    let mut b = Board::new(saved());
    b.tools = Some(w.0.clone());
    b.topics = Some(prw_dev::topics::open(&w.0));
    let h = common::card_alone(prw_dev::panes::DevCard::Topics, 500.0, 900.0, b);
    assert_eq!(
        h.query_all_by_label("Topics").count(),
        0,
        "Topics pane body must not repeat Topics section head"
    );
    assert!(
        h.query_by_label("fold Topics").is_none(),
        "Topics pane body must not draw fold Topics"
    );
    assert!(
        h.query_by_label("Digs").is_some(),
        "Digs section head stays in Topics pane"
    );
    assert!(
        h.query_all_by_label("Needs you").next().is_some(),
        "Topics facts stay above the rows"
    );
    let fold_digs = h.get_by_label("fold Digs").rect();
    let digs_title = h.get_by_label("Digs").rect();
    assert!(
        digs_title.left() - fold_digs.right() < 10.0,
        "Digs pane head must have no icon between chevron ({fold_digs:?}) and title ({digs_title:?})"
    );
}

#[test]
fn topics_and_digs_cards_have_no_head_icon() {
    let w = World::new("no-head-icon");
    let h = board(&w);
    for (fold_name, title_name) in [("fold Topics", "Topics"), ("fold Digs", "Digs")] {
        let chev = h.get_by_label(fold_name).rect();
        let title = h.get_by_label(title_name).rect();
        assert!(
            title.left() - chev.right() < 10.0,
            "{title_name} card head must have no icon between chevron ({chev:?}) and title ({title:?})"
        );
    }
}

#[test]
fn topics_pane_explains_topics_above_facts_and_when_empty() {
    let explainer = "Topics hold open discussions and unfinished decisions between dev chats. Nothing builds or deletes them on its own; they wait for you in Dev chat, or settle in Away mode. Digs run read-only research in the background before you decide.";
    let w = World::new("pane-explainer");
    w.topic("urg", "Needs attention.", "asking (urgent)");
    for width in [320.0, 500.0] {
        let mut b = Board::new(saved());
        b.tools = Some(w.0.clone());
        b.topics = Some(prw_dev::topics::open(&w.0));
        let h = common::card_alone(prw_dev::panes::DevCard::Topics, width, 900.0, b);
        prw_ui::collision::assert_no_collisions(
            &h.ctx,
            &h.output().shapes,
            eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(width, 900.0),
            ),
        );
        let explainer_rect = h
            .query_by_label(explainer)
            .unwrap_or_else(|| panic!("width {width}: missing Topics pane explainer"))
            .rect();
        let facts_rect = h
            .query_all_by_label("Needs you")
            .next()
            .expect("Needs you fact")
            .rect();
        assert!(
            explainer_rect.max.y <= facts_rect.min.y + 1.0,
            "width {width}: explainer ({explainer_rect:?}) must be above facts ({facts_rect:?})"
        );
    }
    let mut empty = Board::new(saved());
    empty.tools = Some(w.0.clone());
    empty.topics = Some(Vec::new());
    let h = common::card_alone(prw_dev::panes::DevCard::Topics, 320.0, 900.0, empty);
    prw_ui::collision::assert_no_collisions(
        &h.ctx,
        &h.output().shapes,
        eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(320.0, 900.0),
        ),
    );
    assert!(
        h.query_by_label(explainer).is_some(),
        "Topics pane explainer must show when topic list is empty"
    );
}

#[test]
fn open_topic_shows_discuss_when_expanded_and_needs_you_never_duplicates_it() {
    use prw_dev::discuss::{Discuss, LABEL, OPEN_PICTURE};
    let w = World::new("open-discuss");
    let pic = "~/.pr-watch-dev/mockups/open-pic/view.png";
    fs::write(
        w.0.join("topics/open-pic.md"),
        format!("# Open with picture\n\nNeeds review later.\n\nState: open. Opened: 2026-12-24\n\nMockup: {pic}\n"),
    )
    .unwrap();

    for width in [320.0, 700.0] {
        let mut b = Board::new(saved());
        b.tools = Some(w.0.clone());
        b.topics = Some(prw_dev::topics::open(&w.0));
        let mut h = common::card_alone(prw_dev::panes::DevCard::Topics, width, 900.0, b);
        unfold(&mut h, "Open");

        assert_eq!(
            h.query_all_by_role_and_label(Role::Button, LABEL).count(),
            1,
            "width {width}: only the Needs you row should show Discuss while Open rows are collapsed"
        );
        assert_eq!(
            h.query_all_by_role_and_label(Role::Button, OPEN_PICTURE)
                .count(),
            0,
            "width {width}: collapsed Open row must not show Open picture"
        );

        h.get_by_role_and_label(Role::Button, "topic a").click();
        settle(&mut h);
        prw_ui::collision::assert_no_collisions(
            &h.ctx,
            &h.output().shapes,
            eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(width, 900.0),
            ),
        );
        assert_eq!(
            h.query_all_by_role_and_label(Role::Button, LABEL).count(),
            2,
            "width {width}: expanded plain Open row must show Discuss"
        );
        assert_eq!(
            h.query_all_by_role_and_label(Role::Button, OPEN_PICTURE)
                .count(),
            0,
            "width {width}: expanded plain Open row must not show Open picture"
        );
        let row_a = row(&h, "a").expect("row a");
        let discuss_a = h
            .query_all_by_role_and_label(Role::Button, LABEL)
            .find(|n| n.rect().min.y > row_a.max.y)
            .expect("Discuss button below row a");
        discuss_a.click();
        h.step();
        assert_eq!(
            h.state_mut().take_discuss(),
            Some(Discuss::new("a", "a", None)),
            "width {width}: clicking expanded plain Open Discuss must prefill topic a"
        );

        h.get_by_role_and_label(Role::Button, "topic open-pic")
            .click();
        settle(&mut h);
        prw_ui::collision::assert_no_collisions(
            &h.ctx,
            &h.output().shapes,
            eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(width, 900.0),
            ),
        );
        assert_eq!(
            h.query_all_by_role_and_label(Role::Button, LABEL).count(),
            2,
            "width {width}: expanded pictured Open row must show Discuss"
        );
        assert_eq!(
            h.query_all_by_role_and_label(Role::Button, OPEN_PICTURE)
                .count(),
            1,
            "width {width}: expanded pictured Open row must show Open picture"
        );
        let row_pic = row(&h, "open-pic").expect("row open-pic");
        let discuss_pic = h
            .query_all_by_role_and_label(Role::Button, LABEL)
            .find(|n| n.rect().min.y > row_pic.max.y)
            .expect("Discuss button below row open-pic");
        discuss_pic.click();
        h.step();
        assert_eq!(
            h.state_mut().take_discuss(),
            Some(Discuss::new(
                "open-pic",
                "Open with picture",
                Some(pic.into())
            )),
            "width {width}: clicking expanded pictured Open Discuss must prefill topic open-pic"
        );

        h.get_by_role_and_label(Role::Button, "topic b").click();
        settle(&mut h);
        assert_eq!(
            h.query_all_by_role_and_label(Role::Button, LABEL).count(),
            1,
            "width {width}: expanding Needs you row must not duplicate Discuss"
        );
    }
}
