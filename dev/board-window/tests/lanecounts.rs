use crate::common;
use common::{by, picture, running, saved, settle, WIDE};

use prw_dev::lanehead::LaneHead;
use prw_dev::reader::items::Priority;
use prw_dev::snapshot::{Lane, Snapshot};
use serde_json::json;

fn later_items(n: usize) -> serde_json::Value {
    let rows: Vec<_> = (0..n).map(|i| json!({"title": format!("Later {i}"), "day": "10-22 23:24", "valuable": "kept", "id": format!("later-{i}")})).collect();
    json!({ "rows": rows })
}

#[test]
fn a_lane_header_counts_its_later_items_after_parked_in_teal_while_any() {
    let mut read = saved();
    read["later"] = json!({"queue": later_items(2), "bugs": later_items(0)});
    let snap = Snapshot::of(&read);
    let all = &snap.lanes;
    let head = LaneHead::of(&all[0], &snap);
    let words: Vec<_> = head
        .facts
        .iter()
        .map(|f| f.what.as_str())
        .filter(|w| *w != "Claude week")
        .collect();
    assert_eq!(words, ["waiting", "done", "parked", "blocked", "later"]);
    let later = by(&head, "later");
    assert_eq!(later.value, "2");
    assert!(later.lit, "the words of the later count are teal too");
    assert_eq!(format!("{:?}", later.tone), "Teal");
    let none = LaneHead::of(&all[1], &snap);
    let none = by(&none, "later");
    assert_eq!(none.value, "0");
    assert_eq!(
        format!("{:?}", none.tone),
        "Plain",
        "a lane with no later item is plain (and so dim)"
    );
}

#[test]
fn the_lanes_title_adds_up_the_five_lanes_counts() {
    let mut read = saved();
    read["later"] =
        json!({"queue": later_items(2), "bugs": later_items(1), "tools": later_items(4)});
    let snap = Snapshot::of(&read);
    let all = &snap.lanes;
    assert_eq!(all.len(), 5);
    let sum = |what: &str| {
        all.iter()
            .map(|l| {
                by(&LaneHead::of(l, &snap), what)
                    .value
                    .parse::<usize>()
                    .unwrap()
            })
            .sum::<usize>()
            .to_string()
    };
    let total = LaneHead::totals(all, &Snapshot::empty());
    let said: Vec<(String, String)> = total
        .iter()
        .map(|f| (f.value.clone(), f.what.clone()))
        .collect();
    assert_eq!(
        said,
        [
            (sum("waiting"), "waiting".to_string()),
            (sum("done"), "done".to_string()),
            (sum("parked"), "parked".to_string()),
            (sum("blocked"), "blocked".to_string()),
            ("7".to_string(), "later".to_string())
        ]
    );
    assert_eq!(
        format!("{:?}", total[2].tone),
        if sum("parked") == "0" {
            "Plain"
        } else {
            "Amber"
        }
    );
    assert!(
        sum("waiting") != "0" || sum("done") != "0" || sum("parked") != "0",
        "the saved read has some counts to add"
    );
}

#[test]
fn a_lane_whose_done_could_not_be_read_makes_the_title_s_done_a_red_question_mark() {
    let mut read = saved();
    read["done"]["bugs"] = json!({"Err": "not read"});
    let total = LaneHead::totals(&Snapshot::lanes_of(&read), &Snapshot::empty());
    assert_eq!(
        (total[1].value.as_str(), format!("{:?}", total[1].tone)),
        ("?", "Red".to_string())
    );
}

#[test]
fn the_title_shows_its_counts_on_the_board() {
    let mut read = saved();
    read["later"] = json!({"queue": later_items(2), "bugs": later_items(1)});
    let mut h = running(read, &prw_dev::Recorder::new(), WIDE);
    settle(&mut h);
    let title = common::card(&h, "QUEUES");
    assert!(title.frame.height() > 0.0);
    picture(&mut h, "lanes-title-counts", Some(title.frame));
}

fn costed(read: &serde_json::Value, costs: &[f64]) -> Vec<Lane> {
    let mut all = Snapshot::lanes_of(read);
    for (l, cost) in all.iter_mut().zip(costs) {
        l.queue.rows = vec![prw_dev::reader::queue::QueueRow {
            cost: Some(*cost),
            ..Default::default()
        }];
    }
    for l in all.iter_mut().skip(costs.len()) {
        l.queue.rows.clear();
    }
    all
}

fn words(total: &[prw_dev::parts::Fact]) -> Vec<&str> {
    total.iter().map(|f| f.what.as_str()).collect()
}

#[test]
fn the_lanes_title_adds_the_lanes_sums_before_it_rounds() {
    let read = json!({"usage": {"week_unit": 10.0}});
    let snap = Snapshot::of(&read);
    let all = costed(&read, &[3.4, 3.4]);
    let one = |l: &Lane| by(&LaneHead::of(l, &snap), "Claude week").value.clone();
    assert_eq!(one(&all[0]), "≈ 0.3\u{a0}%");
    assert_eq!(one(&all[1]), "≈ 0.3\u{a0}%");
    let total = LaneHead::totals(&all, &snap);
    assert_eq!(
        words(&total),
        [
            "waiting",
            "Claude week",
            "done",
            "parked",
            "blocked",
            "later"
        ]
    );
    assert_eq!(total[1].value, "≈ 0.7\u{a0}%");
}

#[test]
fn the_lanes_title_has_no_sum_without_a_week_unit() {
    for read in [json!({}), json!({"usage": {"week_unit": 0}})] {
        let total = LaneHead::totals(&costed(&read, &[3.4]), &Snapshot::of(&read));
        assert_eq!(
            words(&total),
            ["waiting", "done", "parked", "blocked", "later"]
        );
    }
}

#[test]
fn the_lanes_title_says_under_a_tenth_for_a_small_sum() {
    let read = json!({"usage": {"week_unit": 10.0}});
    let total = LaneHead::totals(&costed(&read, &[0.2, 0.3]), &Snapshot::of(&read));
    assert_eq!(total[1].value, "under 0.1\u{a0}%");
}

fn with_priorities(read: &serde_json::Value, rows: &[&[Priority]]) -> Vec<Lane> {
    let mut all = Snapshot::lanes_of(read);
    for (l, priorities) in all.iter_mut().zip(rows) {
        l.queue.rows = priorities
            .iter()
            .map(|p| prw_dev::reader::queue::QueueRow {
                priority: *p,
                ..Default::default()
            })
            .collect();
    }
    for l in all.iter_mut().skip(rows.len()) {
        l.queue.rows.clear();
    }
    all
}

#[test]
fn a_lane_header_and_the_lanes_title_count_urgent_waiting_items_after_waiting() {
    let all = with_priorities(
        &json!({}),
        &[&[Priority::Urgent, Priority::High], &[Priority::Medium]],
    );
    let head = LaneHead::of(&all[0], &Snapshot::empty());
    assert_eq!(
        words(&head.facts),
        ["waiting", "urgent", "done", "parked", "blocked", "later"]
    );
    let urgent = by(&head, "urgent");
    assert_eq!(urgent.value, "1");
    assert!(urgent.lit);
    assert_eq!(format!("{:?}", urgent.tone), "Red");
    let total = LaneHead::totals(&all, &Snapshot::empty());
    assert_eq!(
        words(&total),
        ["waiting", "urgent", "done", "parked", "blocked", "later"]
    );
    assert_eq!(total[1].value, "1");
    assert_eq!(format!("{:?}", total[1].tone), "Red");
    assert_eq!(
        words(&LaneHead::of(&all[1], &Snapshot::empty()).facts),
        ["waiting", "done", "parked", "blocked", "later"]
    );
}

#[test]
fn the_urgent_count_sits_after_the_week_and_skips_a_building_item() {
    let read = json!({"usage": {"week_unit": 10.0}});
    let mut all = with_priorities(&read, &[&[Priority::Urgent, Priority::Urgent]]);
    all[0].queue.rows[1].building = true;
    all[0].queue.rows[0].cost = Some(3.0);
    let head = LaneHead::of(&all[0], &Snapshot::of(&read));
    assert_eq!(
        words(&head.facts),
        [
            "waiting",
            "Claude week",
            "urgent",
            "done",
            "parked",
            "blocked",
            "later"
        ]
    );
    assert_eq!(by(&head, "urgent").value, "1");
}

mod drawn_counts {
    use super::common::{self, card, drawn_from, saved, texts_and_dots, Text, H, WIDE};
    use prw_dev::reader::flight::{Flight, InFlight};
    use prw_dev::reader::items::Priority;
    use prw_dev::reader::queue::QueueRow;
    use prw_dev::reader::shipping::StageState;
    use prw_dev::reader::stages::{Stage, StageName};
    use prw_dev::Board;
    use prw_ui::theme::SPRING_NIGHT;

    fn clear_lanes(r: &mut serde_json::Value) {
        for key in ["queue", "bugs", "testfix", "tools", "refactor"] {
            common::queue(r, key, |q| q.rows.clear());
            common::flight(r, key, |f| *f = InFlight::Nothing);
        }
    }

    fn header_texts(h: &H, key: &str) -> Vec<Text> {
        let frame = card(h, key).frame;
        let top = frame.min.y;
        let mut out: Vec<Text> = texts_and_dots(h)
            .0
            .into_iter()
            .filter(|t| {
                t.rect.center().y >= top
                    && t.rect.center().y <= top + 26.0
                    && t.rect.left() >= frame.left()
                    && t.rect.right() <= frame.right()
            })
            .collect();
        out.sort_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
        out
    }

    fn find_pair<'a>(texts: &'a [Text], word: &str) -> Option<(&'a Text, &'a Text)> {
        let idx = texts.iter().position(|t| t.words == word)?;
        Some((texts.get(idx.checked_sub(1)?)?, &texts[idx]))
    }

    fn urgent_flight() -> Flight {
        Flight {
            item: "Urgent fix".into(),
            commit: String::new(),
            pushed: None,
            size: None,
            kind: None,
            units: None,
            usual: None,
            stages: vec![Stage::new(
                StageName::Build,
                StageState::Running,
                "–",
                "",
                "",
                1.0,
            )],
            since: "01:41".into(),
            by: None,
            release_eta: String::new(),
            check_logs: vec![],
            parts: None,
            step: None,
            priority: Priority::Urgent,
            earlier: String::new(),
            source: None,
            estimate: None,
        }
    }

    #[test]
    fn held_items_count_lit_when_above_zero_dim_at_zero_and_sum_on_lanes() {
        let mut r = saved();
        clear_lanes(&mut r);
        common::queue(&mut r, "bugs", |q| {
            q.rows = vec![
                QueueRow {
                    id: "a".into(),
                    title: "A".into(),
                    waits: "waits for B".into(),
                    ..QueueRow::default()
                },
                QueueRow {
                    id: "b".into(),
                    title: "B".into(),
                    ..QueueRow::default()
                },
            ];
        });
        let h = drawn_from(Board::new(r), WIDE);
        let bugs = header_texts(&h, "BUGS");
        let (n, word) = find_pair(&bugs, "blocked").expect("BUGS blocked count");
        assert_eq!(n.words, "1");
        assert_eq!(word.colour, SPRING_NIGHT.amber);
        let tools = header_texts(&h, "TOOLS");
        let (n, word) = find_pair(&tools, "blocked").expect("TOOLS blocked count");
        assert_eq!(n.words, "0");
        assert_eq!(word.colour, SPRING_NIGHT.faint);
        let lanes_head = header_texts(&h, "QUEUES");
        let (n, word) = find_pair(&lanes_head, "blocked").expect("QUEUES blocked count");
        assert_eq!(n.words, "1");
        assert_eq!(word.colour, SPRING_NIGHT.amber);
    }

    #[test]
    fn lanes_counts_urgent_items_in_flight_and_waiting_in_red_and_hides_at_zero() {
        let mut r = saved();
        clear_lanes(&mut r);
        common::flight(&mut r, "bugs", |f| {
            *f = InFlight::Item(Box::new(urgent_flight()));
        });
        common::queue(&mut r, "tools", |q| {
            q.rows = vec![QueueRow {
                id: "u".into(),
                title: "U".into(),
                priority: Priority::Urgent,
                ..QueueRow::default()
            }];
        });
        let h = drawn_from(Board::new(r), WIDE);
        let lanes_head = header_texts(&h, "QUEUES");
        let (n, word) = find_pair(&lanes_head, "urgent").expect("QUEUES urgent count");
        assert_eq!(n.words, "2");
        assert_eq!(n.colour, SPRING_NIGHT.red);
        assert_eq!(word.colour, SPRING_NIGHT.red);

        let mut empty = saved();
        clear_lanes(&mut empty);
        let h_empty = drawn_from(Board::new(empty), WIDE);
        let lanes_empty = header_texts(&h_empty, "QUEUES");
        assert!(
            find_pair(&lanes_empty, "urgent").is_none(),
            "no urgent word when count is 0"
        );
    }

    #[test]
    fn held_keeps_its_place_from_zero_to_one_and_no_other_priority_counts_draw() {
        let mut r0 = saved();
        clear_lanes(&mut r0);
        common::queue(&mut r0, "bugs", |q| {
            q.rows = vec![
                QueueRow {
                    id: "h".into(),
                    title: "H".into(),
                    priority: Priority::High,
                    ..QueueRow::default()
                },
                QueueRow {
                    id: "m".into(),
                    title: "M".into(),
                    priority: Priority::Medium,
                    ..QueueRow::default()
                },
                QueueRow {
                    id: "l".into(),
                    title: "L".into(),
                    priority: Priority::Low,
                    ..QueueRow::default()
                },
            ];
        });
        let mut r1 = r0.clone();
        common::queue(&mut r1, "bugs", |q| {
            q.rows[0].waits = "waits for X".into();
        });
        for r in [r0, r1] {
            let h = drawn_from(Board::new(r), WIDE);
            let bugs = header_texts(&h, "BUGS");
            let parked_x = find_pair(&bugs, "parked").unwrap().1.rect.left();
            let blocked_x = find_pair(&bugs, "blocked").unwrap().1.rect.left();
            let later_x = find_pair(&bugs, "later").unwrap().1.rect.left();
            assert!(
                parked_x < blocked_x && blocked_x < later_x,
                "blocked sits between parked and later"
            );
            for word in ["high", "medium", "low"] {
                assert!(
                    bugs.iter().all(|t| t.words != word),
                    "no {word} count on lane line"
                );
            }
        }
    }
}
