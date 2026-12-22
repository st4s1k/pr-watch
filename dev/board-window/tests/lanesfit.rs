use crate::common;
use crate::tableslot::{all_shown, lanes, queued, with_queue, Shown};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_dev::reader::estimate::{CostUnit, Estimate};
use prw_dev::reader::flight::InFlight;
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::sources::Step;
use prw_dev::reader::testsjob::Outcome;
use prw_dev::Board;

fn left_of(h: &Harness<'static, Board>, words: &str) -> f32 {
    all_shown(h)
        .into_iter()
        .find(|s| s.words == words)
        .unwrap_or_else(|| panic!("{words} is not drawn"))
        .seen
        .left()
}

fn named<'a>(all: &'a [Shown], words: &str) -> Vec<&'a Shown> {
    all.iter().filter(|s| s.words == words).collect()
}

#[test]
fn a_lane_head_shows_its_urgent_pill_whole_or_not_at_all() {
    let wide = all_shown(&lanes(1100.0, |_| {}));
    let whole = named(&wide, "Urgent").len();
    for width in (320..=700).step_by(20) {
        let width = f32::from(u16::try_from(width).unwrap());
        let all = all_shown(&lanes(width, |_| {}));
        let here = named(&all, "Urgent");
        assert!(here.len() <= whole);
        for s in here {
            assert!(!s.cut, "Urgent is cut at {width}: {:?}", s.seen);
        }
    }
}

#[test]
fn the_names_of_the_steps_stand_at_one_place_in_their_columns() {
    let h = lanes(1600.0, |_| {});
    let at = ["Plan", "Build", "Check", "Push"].map(|w| left_of(&h, w));
    let step = at[1] - at[0];
    for pair in at.windows(2) {
        assert!((pair[1] - pair[0] - step).abs() < 1.0, "{at:?}");
    }
}

fn building(estimate: Option<Estimate>) -> impl FnOnce(&mut serde_json::Value) {
    move |read| {
        common::flight(read, "queue", |f| {
            if let InFlight::Item(f) = f {
                f.item = "The one that builds".into();
                f.commit = String::new();
                f.units = None;
                f.usual = None;
            }
        });
        let row = QueueRow {
            title: "The one that builds".into(),
            building: true,
            estimate,
            ..QueueRow::default()
        };
        common::queue(read, "queue", |q| q.rows = vec![row]);
    }
}

#[test]
fn a_build_without_a_commit_or_an_estimate_says_so_once() {
    let none = Estimate {
        source: Step::Subscription,
        unit: CostUnit::ClaudeWeekPct,
        value: None,
        has_fallback: false,
    };
    let all = all_shown(&lanes(1100.0, building(Some(none))));
    let before = all_shown(&lanes(1100.0, |_| {}));
    for words in ["none yet", "not known yet"] {
        assert_eq!(
            named(&all, words).len(),
            named(&before, words).len() + 1,
            "{words}"
        );
    }
    let again: Vec<_> = all
        .iter()
        .filter(|s| s.words.to_lowercase().contains("no estimate on"))
        .map(|s| &s.words)
        .collect();
    assert!(again.is_empty(), "{again:?}");
}

#[test]
fn a_note_beside_a_title_is_read_or_left_out() {
    for width in [480.0, 700.0, 900.0, 1100.0, 1600.0] {
        let h = lanes(width, |read| {
            with_queue(&[queued("with-picture-item", true)])(read);
        });
        for s in all_shown(&h)
            .iter()
            .filter(|s| s.words.starts_with("picture"))
        {
            assert!(
                !s.cut || s.seen.width() >= 40.0,
                "a piece of the note at {width}: {:?}",
                s.seen
            );
        }
    }
}

#[test]
fn the_last_button_of_every_part_ends_at_one_edge() {
    let h = lanes(1100.0, |read| {
        read["done"]["testfix"] = read["done"]["queue"].clone();
        common::tests_job(read, |job| job.result = Some(Outcome::Failed));
    });
    let ends = |words: &str| {
        h.query_all_by_role_and_label(Role::Button, words)
            .map(|n| n.rect().right())
            .next_back()
            .unwrap()
    };
    let (log, seen) = (ends("Log"), ends("Mark all seen"));
    assert!((log - seen).abs() < 2.0, "Log ends at {log}, not {seen}");
}

#[test]
fn a_reason_that_is_red_starts_where_its_table_starts() {
    let why = "the item two.json is not read";
    let h = lanes(1100.0, |read| {
        with_queue(&[queued("with-picture-item", true)])(read);
        common::queue(read, "queue", |q| q.bad = vec![why.into()]);
    });
    let empty = lanes(1100.0, |_| {});
    let words = left_of(&h, why);
    assert!((words - left_of(&empty, "Nothing queued.")).abs() < 0.5);
    let when = left_of(&h, "When");
    assert!((words - when).abs() <= 1.0, "{words} is not under {when}");
}

#[test]
fn an_opened_row_says_what_its_columns_had_no_room_for() {
    let title = queued("with-picture-item", true).title;
    let opened = |width: f32| {
        let mut h = lanes(width, |read| {
            with_queue(&[queued("with-picture-item", true)])(read);
        });
        let key = "FEATURES QUEUE".to_string();
        h.state_mut().opened = Some((key, title.clone()));
        h.run_steps(3);
        all_shown(&h)
            .into_iter()
            .any(|s| s.words.contains("Kind: behaviour"))
    };
    assert!(opened(480.0));
    assert!(!opened(1600.0));
}
