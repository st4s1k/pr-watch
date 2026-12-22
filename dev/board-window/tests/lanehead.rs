mod unit;

use crate::common;
use common::{click, running, saved, settle, wait_for, WIDE};
use prw_dev::lanehead::LaneHead;
use prw_dev::reader::flight::Flight;
use prw_dev::reader::shipping::StageState::{self, Done, Held, Running, Waits};
use prw_dev::reader::stages::{
    Stage,
    StageName::{self, Build, Check, Live, Merge, Push, Release},
};
use prw_dev::Recorder;

fn flight(stages: &[(StageName, StageState)], since: &str) -> Flight {
    let stage =
        |(name, state): &(StageName, StageState)| Stage::new(*name, *state, "–", "", "", 1.0);
    Flight {
        item: "An item".into(),
        commit: String::new(),
        pushed: None,
        size: None,
        kind: None,
        units: None,
        usual: None,
        stages: stages.iter().map(stage).collect(),
        since: since.into(),
        by: None,
        release_eta: String::new(),
        check_logs: vec![],
        parts: None,
        step: None,
        priority: prw_dev::reader::items::Priority::Medium,
        earlier: String::new(),
        source: None,
        estimate: None,
    }
}

pub(crate) fn runner(states: [StageState; 4], on: &str) -> Flight {
    let mut f = flight(
        &[
            (Build, states[0]),
            (Check, states[1]),
            (Push, states[2]),
            (Release, states[3]),
        ],
        "05:51",
    );
    f.stages
        .iter_mut()
        .filter(|s| s.state == Running)
        .for_each(|s| s.step = on.into());
    f
}

#[test]
fn building_shows_since() {
    let f = runner([Running, Waits, Waits, Waits], "");
    assert_eq!(
        LaneHead::step(&f).as_deref(),
        Some("Building · since 05:51")
    );
    assert_eq!(
        LaneHead::step(&Flight {
            since: String::new(),
            ..f
        })
        .as_deref(),
        Some("Building")
    );
}

#[test]
fn a_check_on_cargo() {
    assert_eq!(
        LaneHead::step(&runner([Done, Running, Waits, Waits], "cargo")).as_deref(),
        Some("Checking · cargo")
    );
    assert_eq!(
        LaneHead::step(&runner([Done, Running, Waits, Waits], "train")).as_deref(),
        Some("Queued to ship")
    );
    assert_eq!(
        LaneHead::step(&runner([Done, Running, Waits, Waits], "")).as_deref(),
        Some("Checking"),
        "between steps"
    );
}

#[test]
fn a_push() {
    assert_eq!(
        LaneHead::step(&runner([Done, Done, Running, Waits], "")).as_deref(),
        Some("Pushing")
    );
}

#[test]
fn a_release() {
    assert_eq!(
        LaneHead::step(&runner([Done, Done, Done, Running], "v1.270.0")).as_deref(),
        Some("Releasing v1.270.0")
    );
}

#[test]
fn the_tools_lane_names_its_held_stages() {
    let tools = |merge, live| {
        flight(
            &[(Build, Done), (Check, Done), (Merge, merge), (Live, live)],
            "05:51",
        )
    };
    assert_eq!(
        LaneHead::step(&tools(Held, Waits)).as_deref(),
        Some("Merging")
    );
    assert_eq!(
        LaneHead::step(&tools(Done, Held)).as_deref(),
        Some("Going live")
    );
}

#[test]
fn nothing_running_names_no_step() {
    assert_eq!(LaneHead::step(&runner([Done, Done, Done, Waits], "")), None);
}

mod saved_lanes {
    use super::*;
    use prw_dev::lanehead::LaneHead;
    use prw_dev::reader::building::Building;
    use prw_dev::reader::gateheld::GatePause;
    use prw_dev::reader::later::LaterRow;
    use prw_dev::reader::queue::QueueRow;
    use prw_dev::reader::runner::State;
    use prw_dev::reader::sessions::{RunnerSession, Sessions};
    use prw_dev::snapshot::{Lane, Snapshot};
    use prw_ui::theme::Tone;
    use serde_json::json;

    fn lane(state: State) -> Lane {
        let mut l = Snapshot::lanes_of(&common::saved())
            .into_iter()
            .find(|l| l.key == "tools")
            .unwrap();
        l.flight = Ok(prw_dev::reader::flight::InFlight::Nothing);
        l.queue.rows.clear();
        l.later.rows.clear();
        let r = l.runner.as_mut().unwrap();
        (r.running, r.state, r.building, r.paused, r.bugs_wait) = (true, state, None, None, 0);
        l
    }

    fn later(title: &str) -> LaterRow {
        serde_json::from_value(json!({"title": title, "day": "", "valuable": "", "id": title}))
            .unwrap()
    }

    fn building() -> Building {
        serde_json::from_value(json!({"item": "x", "minutes": 1, "seconds": 5, "ran": 1, "stage": "Build", "label": "build", "pid": "1", "cost": {"Err": "n"}}))
            .unwrap()
    }

    fn words(l: &Lane) -> String {
        LaneHead::of(l, &Snapshot::empty()).pill.unwrap().0
    }

    fn doctors_row(what: &str) -> prw_dev::reader::stuck::StuckRow {
        prw_dev::reader::stuck::StuckRow {
            key: "doctors:tools:14:44".into(),
            tone: prw_dev::reader::stuck::Tone::Warning,
            what: what.into(),
            since: String::new(),
            lane: "tools".into(),
        }
    }

    fn pushing() -> Lane {
        let mut l = lane(State::Building);
        let mut f = flight(
            &[
                (StageName::Build, Done),
                (StageName::Check, Done),
                (StageName::Push, Running),
            ],
            "",
        );
        f.stages[2].value = "26".into();
        f.stages[2].unit = "min".into();
        l.flight = Ok(prw_dev::reader::flight::InFlight::Item(Box::new(f)));
        l
    }

    #[test]
    fn a_held_lane_says_held() {
        let mut l = lane(State::Waiting);
        l.runner.as_mut().unwrap().mac_held = "accounts-197 uses the Mac since 14:02".into();
        let (said, tone, _) = LaneHead::of(&l, &Snapshot::empty()).pill.unwrap();
        assert_eq!(
            (said.as_str(), tone),
            ("Held · accounts-197 uses the Mac since 14:02", Tone::Muted)
        );
        l.later.rows = vec![later("t")];
        assert!(!words(&l).starts_with("Idle"));
    }

    #[test]
    fn no_item_and_no_hold_is_idle() {
        let mut l = lane(State::Waiting);
        l.later.rows = (0..3).map(|n| later(&format!("t{n}"))).collect();
        assert_eq!(words(&l), "Idle · 3 in Later");
    }

    #[test]
    fn a_runner_in_the_release_suite_shows_release_suite() {
        let mut l = lane(State::Running);
        l.runner.as_mut().unwrap().release_suite = true;
        let (said, tone, busy) = LaneHead::of(&l, &Snapshot::empty()).pill.unwrap();
        assert_eq!(
            (said.as_str(), tone, busy),
            ("Release suite", Tone::Green, true)
        );
    }

    #[test]
    fn a_runner_waiting_for_another_runners_cargo_shows_waits_for() {
        let mut l = lane(State::Running);
        l.runner.as_mut().unwrap().wait_for =
            "the runner's release suite of a5278c9 (since 23:52)".into();
        let (said, tone, busy) = LaneHead::of(&l, &Snapshot::empty()).pill.unwrap();
        assert_eq!(
            (said.as_str(), tone, busy),
            (
                "Waits for the runner's release suite of a5278c9 (since 23:52)",
                Tone::Muted,
                false
            )
        );
    }

    #[test]
    fn a_runner_with_an_empty_queue_and_no_build_shows_idle() {
        let l = lane(State::Waiting);
        let (said, tone, busy) = LaneHead::of(&l, &Snapshot::empty()).pill.unwrap();
        assert_eq!((said.as_str(), tone, busy), ("Idle", Tone::Muted, false));
    }

    #[test]
    fn a_stuck_lane_says_stuck_with_its_stage() {
        let mut l = pushing();
        l.stuck = Some(doctors_row(
            "Tools: 3 of 3 doctors used, next free at 14:44",
        ));
        let head = LaneHead::of(&l, &Snapshot::empty());
        let (said, tone, _) = head.pill.unwrap();
        assert_eq!((said.as_str(), tone), ("Stuck · Push 26 min", Tone::Amber));
        assert_eq!(
            head.pill_tip,
            "Tools: 3 of 3 doctors used, next free at 14:44"
        );
        l.stuck.as_mut().unwrap().tone = prw_dev::reader::stuck::Tone::Error;
        assert_eq!(
            LaneHead::of(&l, &Snapshot::empty()).pill.unwrap().1,
            Tone::Red
        );
        l.flight = Ok(prw_dev::reader::flight::InFlight::Nothing);
        assert_eq!(words(&l), "Stuck");
    }

    #[test]
    fn no_stuck_row_reads_as_today() {
        let l = pushing();
        assert_eq!(words(&l), "Pushing");
        assert_eq!(words(&lane(State::Waiting)), "Idle");
    }

    #[test]
    fn a_pending_restart_with_nothing_building_shows_restarting() {
        assert_eq!(words(&lane(State::Restarting)), "Restarting");
    }

    #[test]
    fn a_restart_during_the_item_shows_restarts_after_this_item() {
        let mut l = lane(State::Restarting);
        l.runner.as_mut().unwrap().building = Some(building());
        assert_eq!(words(&l), "Restarts after this item");
    }

    #[test]
    fn no_restart_keeps_the_step_or_idle() {
        assert_eq!(words(&lane(State::Waiting)), "Idle");
    }

    #[test]
    fn an_empty_lane_with_13_in_later_says_so() {
        let mut l = lane(State::Waiting);
        l.later.rows = (0..13).map(|n| later(&format!("t{n}"))).collect();
        assert_eq!(words(&l), "Idle · 13 in Later");
        assert_eq!(
            LaneHead::idle_words(&l).as_deref(),
            Some("Idle · 13 in Later")
        );
    }

    #[test]
    fn a_lane_whose_one_item_waits_names_the_need() {
        let mut l = lane(State::Waiting);
        l.queue.rows = vec![QueueRow {
            id: "a".into(),
            title: "A".into(),
            waits: "waits for B".into(),
            ..QueueRow::default()
        }];
        assert_eq!(words(&l), "Idle · waits for B");
    }

    #[test]
    fn a_long_wait_shows_its_short_words_and_the_full_ones_on_hover() {
        let mut l = lane(State::Waiting);
        let full = "waits for Guard tests hold the code's shape: loose functions, the crate graph · Tickets: the ticket-work functions";
        let short = "waits for Guard tests hold the code's shape (tools) +1 more";
        l.queue.rows = vec![QueueRow {
            id: "a".into(),
            waits: full.into(),
            waits_short: short.into(),
            ..QueueRow::default()
        }];
        let head = LaneHead::of(&l, &Snapshot::empty());
        assert_eq!(head.pill.unwrap().0, format!("Idle · {short}"));
        assert_eq!(head.pill_tip, format!("Idle · {full}"));
        assert_eq!(
            LaneHead::idle_words(&l).as_deref(),
            Some(format!("Idle · {full}").as_str()),
            "the Runners card still says it in full"
        );
        assert_eq!(
            LaneHead::of(&lane(State::Waiting), &Snapshot::empty()).pill_tip,
            "",
            "a pill with nothing cut has no hover of its own"
        );
    }

    fn paused_for(why: &str) -> prw_dev::cards::Head<'static> {
        let mut r = common::saved();
        common::set_lane_pauses(&mut r, &[("tools", "01:38")]);
        common::hold(&mut r, |h| {
            h.lane_why.insert("tools".into(), why.into());
        });
        LaneHead::of(&lane(State::Waiting), &Snapshot::of(&r))
    }

    fn cut_to(why: &str, shown: &str) {
        let head = paused_for(why);
        assert_eq!(
            head.pill.unwrap().0,
            format!("Paused by you · 01:38 · {shown}")
        );
        let whole = format!("Paused by you · 01:38 · {why}");
        let tip = if shown == why { "" } else { whole.as_str() };
        assert_eq!(head.pill_tip, tip);
    }

    #[test]
    fn a_long_pause_reason_is_cut_at_a_words_end_and_hover_says_it_whole() {
        cut_to(common::LONG_WHY, common::LONG_WHY_CUT);
        cut_to("wait for the night's end now", "wait for the night's end…");
    }

    #[test]
    fn a_pause_reason_of_24_characters_or_fewer_shows_whole_with_no_hover() {
        cut_to("wait for the night's end", "wait for the night's end");
        for preset in prw_dev::pausewhy::PRESETS {
            cut_to(preset, preset);
        }
    }

    #[test]
    fn a_pause_reason_with_no_words_end_is_cut_inside_the_word() {
        cut_to(&"x".repeat(25), &format!("{}…", "x".repeat(24)));
    }

    #[test]
    fn a_pause_reason_is_cut_by_characters_not_bytes() {
        cut_to(
            "așteptăm până când toate construcțiile sunt gata",
            "așteptăm până când toate…",
        );
        cut_to(&"ș".repeat(24), &"ș".repeat(24));
        cut_to(&"ș".repeat(25), &format!("{}…", "ș".repeat(24)));
    }

    #[test]
    fn a_held_lane_says_waits_for_room() {
        let mut l = lane(State::Waiting);
        l.later.rows = vec![later("t")];
        l.runner.as_mut().unwrap().paused = Some(GatePause {
            until: "07:26".into(),
            next_look: String::new(),
        });
        assert_eq!(words(&l), "Waits for room until 07:26");
    }

    #[test]
    fn a_gate_hold_is_said_by_gate_wait() {
        let mut l = lane(State::Waiting);
        l.runner.as_mut().unwrap().paused = Some(GatePause {
            until: String::new(),
            next_look: "11:46".into(),
        });
        assert_eq!(
            prw_dev::snapshot::Snapshot::gate_wait(&l).as_deref(),
            Some("Waits for room · gate looks again 11:46")
        );
        l.runner.as_mut().unwrap().paused = None;
        assert_eq!(prw_dev::snapshot::Snapshot::gate_wait(&l), None);
    }

    #[test]
    fn a_lane_asleep_in_the_gate_with_no_file_says_waits_for_room() {
        let mut l = lane(State::Paused);
        l.runner.as_mut().unwrap().paused = Some(GatePause::default());
        assert_eq!(words(&l), "Waits for room");
    }

    #[test]
    fn an_item_with_no_stage_running_is_not_building() {
        let mut l = lane(State::Waiting);
        let stages = [
            (StageName::Build, Done),
            (StageName::Check, Done),
            (StageName::Push, Waits),
        ];
        l.flight = Ok(prw_dev::reader::flight::InFlight::Item(Box::new(flight(
            &stages, "",
        ))));
        l.runner.as_mut().unwrap().paused = Some(GatePause {
            until: "02:12".into(),
            next_look: String::new(),
        });
        assert_eq!(words(&l), "Waits for room until 02:12");
        l.runner.as_mut().unwrap().paused = None;
        assert_eq!(words(&l), "Idle");
    }

    #[test]
    fn the_row_and_the_header_read_one_restart() {
        for with in [None, Some(building())] {
            let mut l = lane(State::Restarting);
            l.runner.as_mut().unwrap().building = with;
            let row = prw_dev::rowstate::RowState::of(&Snapshot::empty(), "tools", &l.runner).0;
            assert_eq!(row.words, words(&l));
        }
    }

    #[test]
    fn two_done_light_the_word() {
        let mut l = lane(State::Waiting);
        let row = || {
            serde_json::from_value(json!({"day": "2026-11-08", "title": "t", "sha": "abc"}))
                .unwrap()
        };
        l.done = Ok(vec![row(), row()]);
        let head = LaneHead::of(&l, &Snapshot::empty());
        assert!(common::by(&head, "done").lit);
        l.done = Ok(vec![]);
        assert!(!common::by(&LaneHead::of(&l, &Snapshot::empty()), "done").lit);
    }

    fn costing(costs: &[(Option<f64>, bool)]) -> Lane {
        let mut l = lane(State::Waiting);
        l.queue.rows = costs
            .iter()
            .map(|&(cost, building)| QueueRow {
                cost,
                building,
                ..QueueRow::default()
            })
            .collect();
        l
    }

    fn facts(l: &Lane, read: &serde_json::Value) -> Vec<(String, String)> {
        LaneHead::of(l, &Snapshot::of(read))
            .facts
            .into_iter()
            .map(|f| (f.value, f.what))
            .collect()
    }

    fn week_sum(costs: &[(Option<f64>, bool)]) -> String {
        let all = facts(&costing(costs), &json!({"usage": {"week_unit": 10.0}}));
        assert_eq!(all[1].1, "Claude week");
        all[1].0.clone()
    }

    #[test]
    fn a_lane_s_title_adds_up_its_waiting_costs_in_percent_of_the_week() {
        assert_eq!(
            week_sum(&[(Some(1.0), false), (Some(2.0), false), (Some(3.0), false)]),
            "≈ 0.6\u{a0}%"
        );
    }

    #[test]
    fn a_row_with_no_cost_adds_nothing() {
        let l = costing(&[(Some(1.0), false), (None, false)]);
        let all = facts(&l, &json!({"usage": {"week_unit": 10.0}}));
        assert_eq!(all[1].0, "≈ 0.1\u{a0}%");
        let words: Vec<&str> = all.iter().map(|f| f.1.as_str()).collect();
        assert_eq!(
            words,
            [
                "waiting",
                "Claude week",
                "done",
                "parked",
                "blocked",
                "later"
            ]
        );
    }

    #[test]
    fn a_building_row_is_not_counted() {
        assert_eq!(
            week_sum(&[(Some(5.0), true), (Some(1.0), false)]),
            "≈ 0.1\u{a0}%"
        );
    }

    fn parted(cost: f64, part: u32, total: u32, building: bool) -> Lane {
        use prw_dev::reader::partsrow::PartsRow;
        let mut l = costing(&[]);
        l.queue.rows = vec![QueueRow {
            cost: Some(cost),
            building,
            parts: Some(PartsRow {
                part,
                total: Some(total),
                ..PartsRow::default()
            }),
            ..QueueRow::default()
        }];
        l
    }

    fn week_of(l: &Lane) -> String {
        let all = facts(l, &json!({"usage": {"week_unit": 10.0}}));
        assert_eq!(all[1].1, "Claude week");
        all[1].0.clone()
    }

    #[test]
    fn a_split_item_being_built_counts_nothing() {
        for part in [(5, 6), (3, 27)] {
            let words: Vec<String> = facts(
                &parted(5.0, part.0, part.1, true),
                &json!({"usage": {"week_unit": 10.0}}),
            )
            .into_iter()
            .map(|f| f.1)
            .collect();
            assert_eq!(words, ["waiting", "done", "parked", "blocked", "later"]);
        }
    }

    #[test]
    fn a_waiting_split_item_counts_once_in_the_lane_sum() {
        assert_eq!(week_of(&parted(5.0, 3, 6, false)), "≈ 0.5\u{a0}%");
        assert_eq!(week_of(&parted(5.0, 1, 6, false)), "≈ 0.5\u{a0}%");
    }

    #[test]
    fn a_plain_building_item_counts_nothing() {
        let words: Vec<String> = facts(
            &costing(&[(Some(5.0), true)]),
            &json!({"usage": {"week_unit": 10.0}}),
        )
        .into_iter()
        .map(|f| f.1)
        .collect();
        assert_eq!(words, ["waiting", "done", "parked", "blocked", "later"]);
    }

    #[test]
    fn no_week_unit_gives_no_sum_and_an_empty_queue_emits_no_claude_week() {
        for read in [json!({}), json!({"usage": {"week_unit": 0}})] {
            let words: Vec<String> = facts(&costing(&[(Some(1.0), false)]), &read)
                .into_iter()
                .map(|f| f.1)
                .collect();
            assert_eq!(words, ["waiting", "done", "parked", "blocked", "later"]);
        }
        assert_eq!(LaneHead::source_totals(&[], Some(10.0)), vec![]);
        assert_eq!(week_sum(&[(Some(0.5), false)]), "under 0.1\u{a0}%");
    }

    fn read_with(sessions: Vec<RunnerSession>) -> Snapshot {
        Snapshot::of(&json!({ "sessions": Sessions { runner: sessions, ..Sessions::default() } }))
    }

    #[test]
    fn a_lane_whose_runner_runs_a_groom_session_says_grooming() {
        let l = lane(State::Waiting);
        let head = LaneHead::of(
            &l,
            &read_with(vec![common::session("tools", "groom", "7", 2, "")]),
        );
        assert_eq!(
            head.pill.unwrap(),
            ("Grooming".to_string(), Tone::Green, true)
        );
    }

    #[test]
    fn a_groom_session_of_another_lane_leaves_this_lane_idle() {
        let l = lane(State::Waiting);
        let r = read_with(vec![
            common::session("bugs", "groom", "7", 2, ""),
            common::session("tools", "build", "8", 2, ""),
        ]);
        assert_eq!(LaneHead::of(&l, &r).pill.unwrap().0, "Idle");
    }
}

mod drawn_tag {
    use super::common::{self, drawn_from, picture, saved, WIDE};
    use eframe::egui::{pos2, Rect};
    use egui_kittest::kittest::Queryable;
    use prw_dev::reader::flight::InFlight;
    use prw_dev::reader::queue::QueueRow;
    use prw_dev::reader::runner::State;
    use prw_dev::Board;

    const FULL: &str = "waits for Guard tests hold the code's shape: loose functions, the crate graph, and who may run `gh`, `git` and programs. · Tickets: the ticket-work functions become methods of a ticket-work type (the open tickets, one state per ticket).";
    const SHORT: &str = "waits for Guard tests hold the code's shape (tools) +1 more";

    fn read() -> serde_json::Value {
        let mut r = saved();
        common::runner(&mut r, "refactor", |x| {
            (x.running, x.state, x.building, x.paused, x.bugs_wait) =
                (true, State::Waiting, None, None, 0);
        });
        common::flight(&mut r, "refactor", |f| *f = InFlight::Nothing);
        common::queue(&mut r, "refactor", |q| {
            q.rows = vec![QueueRow {
                id: "a".into(),
                title: "A".into(),
                waits: FULL.into(),
                waits_short: SHORT.into(),
                ..QueueRow::default()
            }];
        });
        r
    }

    fn pill(h: &common::H) -> Rect {
        h.get_by_label_contains(&format!("Idle · {SHORT}")).rect()
    }

    #[test]
    fn the_lane_tag_is_one_short_line_that_keeps_the_facts_their_room() {
        let mut h = drawn_from(Board::new(read()), WIDE);
        let tag = pill(&h);
        assert!(tag.height() < 22.0, "the tag is one line: {tag:?}");
        assert!(
            tag.width() < WIDE * 0.6,
            "the tag is as wide as the header: {tag:?}"
        );
        picture(
            &mut h,
            "lane-tag-wide",
            Some(Rect::from_min_max(
                pos2(0.0, tag.min.y - 20.0),
                pos2(WIDE, tag.max.y + 20.0),
            )),
        );
    }

    #[test]
    fn a_narrow_window_cuts_the_tag_and_hover_says_the_full_words() {
        let mut h = drawn_from(Board::new(read()), 520.0);
        let tag = pill(&h);
        let natural = pill(&drawn_from(Board::new(read()), WIDE)).width();
        assert!(
            tag.width() < natural - 10.0,
            "the tag was not cut: {} of {natural}",
            tag.width()
        );
        assert!(
            tag.height() < 22.0 && tag.max.x < 520.0 * 0.8,
            "the tag runs off: {tag:?}"
        );
        h.get_by_label_contains(&format!("Idle · {SHORT}")).hover();
        h.run_steps(8);
        assert!(
            h.query_by_label_contains(&format!("Idle · {FULL}"))
                .is_some(),
            "no hover with the full words"
        );
        picture(
            &mut h,
            "lane-tag-narrow-hover",
            Some(Rect::from_min_max(
                pos2(0.0, tag.min.y - 20.0),
                pos2(520.0, tag.max.y + 120.0),
            )),
        );
    }

    #[test]
    fn a_long_pause_reason_leaves_the_counts_their_room_and_hover_says_it_whole() {
        const WINDOW: f32 = 1000.0;
        let mut r = saved();
        common::set_top_pause(&mut r, "01:38");
        common::hold(&mut r, |h| {
            h.pause.as_mut().unwrap().why = common::LONG_WHY.into();
        });
        let mut b = Board::new(r);
        for lane in ["FEATURES", "BUGS", "TESTS", "REFACTOR"] {
            b.fold(lane);
        }
        let mut h = drawn_from(b, WINDOW);
        let heads = common::card(&h, "FEATURES")
            .frame
            .union(common::card(&h, "REFACTOR").frame);
        picture(&mut h, "pause-reason", Some(heads));
        let shown = format!("Paused by you · 01:38 · {}", common::LONG_WHY_CUT);
        let tag = h
            .query_all_by_label(&shown)
            .map(|n| n.rect())
            .find(|at| heads.contains(at.center()))
            .expect("no lane head with the short reason");
        assert!(tag.width() < WINDOW * 0.4, "the tag is too wide: {tag:?}");
        h.hover_at(tag.center());
        h.run_steps(8);
        assert!(
            h.query_by_label(&format!("Paused by you · 01:38 · {}", common::LONG_WHY))
                .is_some(),
            "no hover with the whole reason"
        );
        picture(&mut h, "pause-reason-hover", Some(heads));
    }

    #[test]
    fn an_urgent_item_in_flight_draws_the_urgent_chip_after_its_state_chip() {
        use prw_dev::reader::items::Priority;

        let make = |priority: Option<Priority>| {
            let mut r = saved();
            common::runner(&mut r, "bugs", |x| {
                (x.running, x.state, x.building, x.paused, x.bugs_wait) =
                    (true, State::Building, None, None, 0);
            });
            common::flight(&mut r, "bugs", |f| {
                *f = match priority {
                    Some(p) => InFlight::Item(Box::new(common::just_building("Fix", p))),
                    None => InFlight::Nothing,
                };
            });
            drawn_from(Board::new(r), WIDE)
        };

        let h = make(Some(Priority::Urgent));
        let frame = common::card(&h, "BUGS").frame;
        let top = frame.min.y;
        let head_texts: Vec<_> = common::texts_and_dots(&h)
            .0
            .into_iter()
            .filter(|t| t.rect.center().y >= top && t.rect.center().y <= top + 26.0)
            .collect();
        let state = head_texts
            .iter()
            .find(|t| t.words == "Building · since 01:41")
            .expect("state chip");
        let urgent = head_texts
            .iter()
            .find(|t| t.words == "Urgent")
            .expect("Urgent chip on BUGS title line");
        assert!(
            urgent.rect.left() > state.rect.right(),
            "Urgent chip sits right of the state chip"
        );
        assert_eq!(urgent.colour, prw_ui::theme::SPRING_NIGHT.red);

        for other in [Some(Priority::High), Some(Priority::Medium), None] {
            let h = make(other);
            let frame = common::card(&h, "BUGS").frame;
            let top = frame.min.y;
            let head_texts: Vec<_> = common::texts_and_dots(&h)
                .0
                .into_iter()
                .filter(|t| t.rect.center().y >= top && t.rect.center().y <= top + 26.0)
                .collect();
            for label in ["Urgent", "High", "Medium", "Low"] {
                assert!(
                    head_texts.iter().all(|t| t.words != label),
                    "no {label} chip on title line for {other:?}"
                );
            }
        }
    }
}

fn workers_board(
    lane: &str,
    n: u32,
    on: bool,
    rec: &Recorder,
) -> egui_kittest::Harness<'static, prw_dev::Board> {
    let mut r = saved();
    r["settings"]["lanes"][lane]["workers"] = n.into();
    r["runners"][lane]["Ok"]["running"] = on.into();
    let mut h = running(r, rec, WIDE);
    settle(&mut h);
    h
}

#[test]
fn add_a_worker_writes_the_count_and_starts_it() {
    for (lane, at) in [("bugs", 1), ("tools", 3)] {
        let rec = Recorder::new();
        let mut h = workers_board(lane, 2, true, &rec);
        click(&mut h, "Add a worker", at);
        wait_for(&mut h, &rec, 2);
        assert_eq!(
            rec.calls(),
            [
                format!("set-setting {lane} workers 3"),
                format!("start-{lane}")
            ]
        );
        let rec = Recorder::new();
        let mut h = workers_board(lane, 2, true, &rec);
        click(&mut h, "Remove a worker", at);
        wait_for(&mut h, &rec, 1);
        assert_eq!(rec.calls(), [format!("set-setting {lane} workers 1")]);
    }
}

fn add_a_worker_with_your_stop_set(state: &str) {
    let rec = Recorder::new();
    let mut r = saved();
    r["settings"]["lanes"]["bugs"]["workers"] = 2.into();
    r["runners"]["bugs"]["Ok"]["running"] = true.into();
    r["runners"]["bugs"]["Ok"]["state"] = state.into();
    r["holds"]["stops"] = serde_json::json!({"bugs": ""});
    r["holds"]["stop_by_you"] = serde_json::json!(["bugs"]);
    let mut h = running(r, &rec, WIDE);
    settle(&mut h);
    click(&mut h, "Add a worker", 1);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["set-setting bugs workers 3"], "{state}");
    assert_eq!(h.state().snap.settings.lanes["bugs"].workers, 3, "{state}");
    assert!(h.state().snap.holds.stopped_by_you("bugs"), "{state}");
}

#[test]
fn add_a_worker_on_a_stopping_lane_only_raises_the_number() {
    add_a_worker_with_your_stop_set("Stopping");
}

#[test]
fn add_a_worker_on_a_restarting_lane_you_stopped_only_raises_the_number() {
    add_a_worker_with_your_stop_set("Restarting");
}

#[test]
fn worker_buttons_update_optimistically_and_roll_back_on_error() {
    let rec = Recorder::new();
    let hold = rec.hold();
    let mut h = workers_board("bugs", 2, true, &rec);
    click(&mut h, "Add a worker", 1);
    assert_eq!(h.state().snap.settings.lanes["bugs"].workers, 3);
    drop(hold);
    wait_for(&mut h, &rec, 2);

    let mut read = saved();
    read["settings"]["lanes"][""]["workers"] = 1.into();
    let mut snap = prw_dev::snapshot::Snapshot::of(&read);
    let old = prw_dev::now::Press::apply(
        &mut snap,
        &[
            "set-setting".into(),
            "runner".into(),
            "workers".into(),
            "2".into(),
        ],
    );
    assert!(old.is_some());
    assert_eq!(snap.settings.lanes[""].workers, 2);

    let rec = Recorder::new();
    rec.answers(Err("boom"));
    let hold = rec.hold();
    let mut h = workers_board("bugs", 2, true, &rec);
    click(&mut h, "Add a worker", 1);
    assert_eq!(h.state().snap.settings.lanes["bugs"].workers, 3);
    drop(hold);
    wait_for(&mut h, &rec, 1);
    settle(&mut h);
    assert_eq!(h.state().snap.settings.lanes["bugs"].workers, 2);
}

#[test]
fn run_steps_emits_board_action_trace_span() {
    let rec = Recorder::new();
    let mut steps = prw_dev::run::cmd(&["set-setting", "bugs", "workers", "3"]);
    steps.extend(prw_dev::run::cmd(&["start-bugs"]));
    let (res, lines) =
        crate::common::traced("board-action", || prw_dev::run::run_steps(&rec, &steps));
    assert!(res.is_ok());
    let actions: Vec<_> = lines.iter().filter(|l| l.name == "board:action").collect();
    assert_eq!(actions.len(), 2);
    assert_eq!(
        actions[0].fields.get("cmd").and_then(|v| v.as_str()),
        Some("set-setting")
    );
    assert_eq!(
        actions[0].fields.get("result").and_then(|v| v.as_str()),
        Some("ok")
    );
    assert_eq!(
        actions[1].fields.get("cmd").and_then(|v| v.as_str()),
        Some("start-bugs")
    );
}

#[test]
fn one_worker_greys_remove_and_every_lane_draws_the_same_stepper() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let h = workers_board("bugs", 1, false, &Recorder::new());
    let each = |label: &str| h.query_all_by_label(label).count();
    assert!(
        h.query_all_by_label("Remove a worker")
            .all(|n| n.accesskit_node().is_disabled()),
        "Remove a worker is on at one worker"
    );
    assert_eq!(
        (
            each("Add a worker"),
            each("Remove a worker"),
            each("Workers")
        ),
        (5, 5, 5),
        "one stepper for each build lane, Tools too"
    );
    assert_eq!(
        h.query_all_by_label("Add a worker")
            .filter(|n| n.accesskit_node().is_disabled())
            .count(),
        0,
        "no + is greyed"
    );
    assert!(
        h.query_all_by_label("1").count() >= 5,
        "each row shows its count"
    );
}

#[test]
fn a_button_at_rest_has_no_fill_and_no_edge() {
    use eframe::egui::Shape;
    use prw_ui::icons::Icon;
    use prw_ui::theme::{self, SPRING_NIGHT};
    fn has_rect(s: &Shape) -> bool {
        match s {
            Shape::Rect(r) => {
                r.fill == SPRING_NIGHT.raised
                    || (r.stroke.width > 0.0 && r.stroke.color == SPRING_NIGHT.raised_edge)
            }
            Shape::Vec(all) => all.iter().any(has_rect),
            _ => false,
        }
    }
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, |ctx| {
        prw_dev::fonts::Fonts::install(ctx);
        egui_extras::install_image_loaders(ctx);
    })
    .with_size(eframe::egui::vec2(80.0, 40.0))
    .build_ui(|ui| {
        prw_ui::controls::quiet_button(
            ui,
            Icon::Refresh.image(theme::ICON_BOX),
            "Refresh",
            "",
            true,
            None,
        );
    });
    h.run_ok();
    assert!(!h.output().shapes.iter().any(|s| has_rect(&s.shape)));
}

mod grooming {
    use prw_dev::lanehead::LaneHead;
    use serde_json::json;

    fn read(lane: &str) -> prw_dev::snapshot::Snapshot {
        let s = json!({"label": "groom", "pid": "1", "minutes": 1, "lane": lane, "cost": {"Err": "x"}, "runs_on": {"Err": "x"}});
        prw_dev::snapshot::Snapshot::of(&json!({"sessions": {"runner": [s]}}))
    }

    #[test]
    fn a_sweep_lights_every_lane() {
        for lane in ["queue", "bugs", "tools", "testfix", "refactor"] {
            assert!(LaneHead::grooming(&read("sweep"), lane), "{lane}");
        }
    }

    #[test]
    fn a_features_groom_lights_every_lane() {
        for lane in ["queue", "bugs", "tools", "testfix", "refactor"] {
            assert!(LaneHead::grooming(&read(""), lane), "{lane}");
        }
    }

    #[test]
    fn a_lane_groom_lights_that_lane_only() {
        assert!(LaneHead::grooming(&read("bugs"), "bugs"));
        for lane in ["queue", "tools", "testfix", "refactor"] {
            assert!(!LaneHead::grooming(&read("bugs"), lane), "{lane}");
        }
    }
}

mod short_workers {
    use super::*;
    use serde_json::json;

    fn read(
        running: [bool; 3],
        hand_stop: bool,
    ) -> (prw_dev::snapshot::Snapshot, prw_dev::snapshot::Lane) {
        let mut r = common::saved();
        r["settings"]["lanes"]["tools"]["workers"] = json!(3);
        let base = r["runners"]["tools"].clone();
        for (n, up) in running.iter().enumerate() {
            let key = if n == 0 {
                "tools".to_string()
            } else {
                format!("tools{}", n + 1)
            };
            let mut row = base.clone();
            row["Ok"]["running"] = json!(up);
            r["runners"][key] = row;
        }
        if hand_stop {
            r["runners"]["tools"]["Ok"]["stopped"] =
                json!({"item": "", "why": "", "said": "", "time": ""});
        }
        let snap = prw_dev::snapshot::Snapshot::of(&r);
        let lane = snap
            .lanes
            .iter()
            .find(|l| l.key == "tools")
            .unwrap()
            .clone();
        (snap, lane)
    }

    #[test]
    fn one_of_three_running_is_said() {
        let (r, l) = read([true, false, false], false);
        assert_eq!(
            LaneHead::short_workers(&r, &l).as_deref(),
            Some("1 of 3 workers running")
        );
    }

    #[test]
    fn all_running_says_nothing() {
        let (r, l) = read([true, true, true], false);
        assert_eq!(LaneHead::short_workers(&r, &l), None);
    }

    #[test]
    fn a_lane_stopped_by_hand_says_nothing() {
        let (r, l) = read([true, false, false], true);
        assert_eq!(LaneHead::short_workers(&r, &l), None);
    }
}

#[test]
fn lane_totals_with_two_sources_show_two_lines_never_one_sum() {
    use prw_dev::reader::estimate::{CostUnit, Estimate};
    use prw_dev::reader::queue::QueueRow;
    use prw_dev::reader::sources::{Pool, Step, Way};

    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let rows = vec![
        QueueRow {
            id: "a".into(),
            source: Some(agy_gemini),
            estimate: Some(Estimate {
                source: agy_gemini,
                unit: CostUnit::QuotaPct,
                value: Some(4.0),
                has_fallback: true,
            }),
            ..QueueRow::default()
        },
        QueueRow {
            id: "b".into(),
            source: Some(Step::Subscription),
            cost: Some(3.0),
            estimate: Some(Estimate {
                source: Step::Subscription,
                unit: CostUnit::ClaudeWeekPct,
                value: Some(0.3),
                has_fallback: false,
            }),
            ..QueueRow::default()
        },
        QueueRow {
            id: "c".into(),
            source: Some(Step::Api),
            estimate: Some(Estimate {
                source: Step::Api,
                unit: CostUnit::Dollars,
                value: Some(0.40),
                has_fallback: false,
            }),
            ..QueueRow::default()
        },
    ];
    let totals = LaneHead::source_totals(&rows, Some(10.0));
    assert_eq!(totals.len(), 3);
    assert_eq!(totals[0].source, agy_gemini);
    assert_eq!(totals[0].what, "Gemini quota");
    assert_eq!(totals[0].value, "≈ 4\u{a0}%");
    assert_eq!(totals[1].source, Step::Subscription);
    assert_eq!(totals[1].what, "Claude week");
    assert_eq!(totals[1].value, "≈ 0.3\u{a0}%");
    assert_eq!(totals[2].source, Step::Api);
    assert_eq!(totals[2].what, "Claude API credit");
    assert_eq!(totals[2].value, "≈ $0.40");
}

#[test]
fn a_tight_header_hides_zeros_then_drops_whole_facts() {
    let widths = [30.0, 30.0, 30.0, 30.0];
    let zero = [false, true, false, false];
    assert_eq!(
        prw_dev::cards::fit_facts(&widths, &zero, 4.0, 100.0),
        vec![0, 2, 3]
    );
    assert_eq!(
        prw_dev::cards::fit_facts(&widths, &zero, 4.0, 70.0),
        vec![0, 2]
    );
    assert_eq!(
        prw_dev::cards::fit_facts(&widths, &zero, 4.0, 200.0),
        vec![0, 1, 2, 3]
    );
}

#[test]
fn a_narrow_header_draws_whole_facts_and_no_zero() {
    use eframe::egui::Shape;
    let mut r = saved();
    for key in ["queue", "bugs", "testfix", "tools", "refactor"] {
        r["parked"][key] = serde_json::json!({"rows": []});
        r["later"][key] = serde_json::json!({"rows": []});
    }
    let mut h = common::drawn_from(prw_dev::Board::new(r), 520.0);
    common::tall(&mut h);
    let frame = common::card(&h, "BUGS").frame;
    let head = frame.min.y..=frame.min.y + 26.0;
    let mut seen = 0;
    for c in &h.output().shapes {
        let Shape::Text(t) = &c.shape else { continue };
        let rect = t.galley.rect.translate(t.pos.to_vec2());
        if !head.contains(&rect.center().y) || !frame.x_range().contains(rect.center().x) {
            continue;
        }
        let words = t.galley.text();
        seen += 1;
        assert_ne!(words, "0", "a 0 is left in a tight header");
        assert!(!t.galley.elided, "{words} is cut");
        assert!(
            c.clip_rect.expand(0.5).x_range().contains(rect.left())
                && c.clip_rect.expand(0.5).x_range().contains(rect.right()),
            "{words} at {rect:?} runs past {:?}",
            c.clip_rect
        );
    }
    assert!(seen > 1, "the header draws its facts");
}
