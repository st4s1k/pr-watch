// The Tools In flight card of an item built in parts: its Parts row under Size, and under Build the build session's last
// step, which counts the quiet once no step came for 5 minutes. An item with no parts has no row. A made-up item; the
// pictures of both states go to BOARD_PICTURES.
mod common;
use common::*;

use egui_kittest::kittest::Queryable;
use prw_dev::reader::laststep::LastStep;
use prw_dev::reader::partsrow::PartsRow;
use prw_dev::reader::runner::State;
use prw_dev::reader::shipping::StageState;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::Recorder;

/// Part 4 of 8, 5 pushes today
fn parts() -> PartsRow {
    PartsRow {
        part: 4,
        total: Some(8),
        pushes: 5,
        last_push: Some(("15:48".into(), "d4b4406".into())),
        ..Default::default()
    }
}

/// The board with the Tools lane open, building an item for 26 minutes, its session's last step `age` seconds old
fn building(age: u64, parts: Option<PartsRow>) -> H {
    let mut r = saved();
    common::item(&mut r, "tools", |f| {
        f.item = "The oak table is sanded before the elm chairs".into();
        f.since = "15:54".into();
        f.stages = vec![
            Stage::new(
                StageName::Build,
                StageState::Running,
                "26",
                "min",
                "building",
                6.0,
            )
            .fraction(0.5),
            Stage::waits(StageName::Check, "tests and the type check", 2.0),
            Stage::waits(StageName::Merge, "onto main, pushed", 1.0),
            Stage::waits(StageName::Live, "after the runners' restart", 1.0),
        ];
        f.parts = parts;
        f.step = Some(LastStep {
            words: "read items.rs".into(),
            age,
        });
    });
    common::runner(&mut r, "tools", |x| {
        x.running = true;
        x.state = State::Building;
        x.paused = None;
    });
    let mut h = running(r, &Recorder::new(), WIDE);
    h.state_mut().web = "https://example.test/oak".into(); // the commit is a link only when the clone's address is known
    fold(&mut h, "Tools");
    h
}

fn says(h: &H, words: &str) -> bool {
    h.query_all_by_label(words).next().is_some()
}

#[test]
fn the_card_says_the_part_in_hand_and_the_last_step_under_build() {
    let mut h = building(20, Some(parts()));
    for words in [
        "Parts",
        "Part 4 of 8",
        "· last push 15:48",
        "d4b4406",
        "· 5 pushes today",
        "read items.rs · 20 s ago",
    ] {
        assert!(says(&h, words), "the card does not say \"{words}\"");
    }
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "in-flight-stuck-alive", Some(frame));
}

#[test]
fn a_build_with_no_step_for_five_minutes_counts_the_quiet() {
    let mut h = building(7 * 60, Some(parts()));
    assert!(says(&h, "quiet 7 min · read items.rs") && !says(&h, "building"));
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "in-flight-stuck-quiet", Some(frame));
}

#[test]
fn an_item_with_no_parts_has_no_parts_row() {
    let h = building(20, None);
    assert!(!says(&h, "Parts") && says(&h, "read items.rs · 20 s ago"));
}
