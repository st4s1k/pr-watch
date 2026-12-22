use crate::common;
use crate::paneswidth::{draw_card, make_board, rich_snapshot};
use crate::tableslot::{all_shown, Shown};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;
use prw_dev::panes::{ActivityTab, DevCard};
use prw_dev::reader::sessions::{Cost, RunnerSession};
use prw_dev::Board;
use serde_json::{json, Value};

fn activity(width: f32, tab: ActivityTab) -> Harness<'static, Board> {
    draw_card(DevCard::BuildActivity, width, make_board(None, tab))
}

fn sessions(width: f32, change: impl FnOnce(&mut Value)) -> Harness<'static, Board> {
    let mut read = rich_snapshot(None);
    change(&mut read);
    let mut b = Board::new(read);
    b.activity_tab = ActivityTab::Sessions;
    draw_card(DevCard::BuildActivity, width, b)
}

fn of(h: &Harness<'static, Board>, words: &str) -> Shown {
    all_shown(h)
        .into_iter()
        .find(|s| s.words == words)
        .unwrap_or_else(|| panic!("{words} is not drawn"))
}

#[test]
fn run_now_can_be_pressed_at_any_width_and_no_head_of_the_jobs_is_cut() {
    for width in [300.0_f32, 360.0, 420.0, 480.0, 700.0, 1100.0] {
        let h = activity(width, ActivityTab::Jobs);
        let runs: Vec<_> = h
            .query_all(By::new().label("Run now").role(Role::Button))
            .map(|n| n.rect())
            .collect();
        assert!(!runs.is_empty(), "no Run now at {width}");
        for run in runs {
            assert!(run.right() <= width, "Run now ends at {run:?} of {width}");
        }
        for s in all_shown(&h) {
            if ["Job", "State", "Last run", "Next run", "Share of use"].contains(&s.words.as_str())
            {
                assert!(!s.cut, "{} is cut at {width}", s.words);
            }
        }
    }
}

#[test]
fn a_job_says_in_its_hover_what_its_columns_had_no_room_for() {
    let mut h = activity(360.0, ActivityTab::Jobs);
    let all = all_shown(&h);
    assert!(!all.iter().any(|s| s.words == "Next run"));
    let state = of(&h, "State").seen;
    let name = of(&h, "Groom").seen;
    h.hover_at(eframe::egui::pos2(state.left() + 4.0, name.center().y));
    common::settle(&mut h);
    common::settle(&mut h);
    h.get_by_label_contains("Next run: ");
}

#[test]
fn a_runners_share_of_use_is_whole_in_the_narrowest_dock() {
    let h = activity(300.0, ActivityTab::Runners);
    for words in ["Share", "40 %", "25 %"] {
        let s = of(&h, words);
        assert!(!s.cut && s.seen.right() <= 300.0, "{words}: {:?}", s.seen);
    }
}

#[test]
fn the_heads_of_the_names_stand_over_the_names() {
    for (tab, head, name) in [
        (ActivityTab::Runners, "Runner", "App bugs"),
        (ActivityTab::Jobs, "Job", "Groom"),
    ] {
        let h = activity(700.0, tab);
        let (head, name) = (of(&h, head).seen.left(), of(&h, name).seen.left());
        assert!((head - name).abs() < 1.0, "head at {head}, name at {name}");
    }
}

#[test]
fn a_group_of_sessions_with_nothing_in_it_says_so() {
    let none = sessions(700.0, |read| {
        read["sessions"]["runner"] = json!([]);
        read["sessions"]["other"] = json!([]);
        read["sessions"]["ps"] = Value::Null;
    });
    none.get_by_label("No runner session runs now.");
    none.get_by_label("None of your sessions is open.");
    let unread = sessions(700.0, |read| {
        read["sessions"]["runner"] = json!([]);
        read["sessions"]["other"] = json!([]);
        read["sessions"]["ps"] = json!("ps did not answer");
    });
    assert!(unread
        .query_by_label("No runner session runs now.")
        .is_none());
}

fn own(name: &str) -> Value {
    json!({"name": name, "pid": "4242", "sid": "s1", "state": "idle", "minutes": 5})
}

#[test]
fn rows_of_sessions_stand_22_apart_and_a_heading_is_3_above_its_first_row() {
    let h = sessions(700.0, |read| {
        read["sessions"]["other"] = json!([own("first-session"), own("second-session")]);
    });
    let (first, second) = (of(&h, "first-session").seen, of(&h, "second-session").seen);
    assert!((second.center().y - first.center().y - 22.0).abs() <= 0.5);
    let head = h.get_by_label("Your pr-watch sessions").rect();
    let row_top = first.center().y - 11.0;
    let gap = row_top - head.bottom();
    assert!((gap - 3.0).abs() <= 1.0, "{gap}");
}

#[test]
fn a_session_words_second_line_starts_under_its_name() {
    let h = sessions(300.0, |read| {
        read["sessions"]["runner"] = json!([RunnerSession {
            label: "build".into(),
            pid: "404".into(),
            minutes: 61,
            lane: "queue".into(),
            step: "build".into(),
            step_words: "running cargo nextest on the crates it touched".into(),
            cost: Ok(Cost::Units(0.15)),
            runs_on: Err("not read".into()),
            step_at: None,
            live: std::path::PathBuf::new(),
        }]);
    });
    let all = all_shown(&h);
    let names: Vec<_> = all.iter().filter(|s| s.words == "build").collect();
    let name = names.first().expect("no runner session");
    let under = all
        .iter()
        .filter(|s| {
            s.seen.top() >= name.seen.bottom() - 2.0 && s.seen.top() < name.seen.top() + 30.0
        })
        .min_by(|a, b| a.seen.top().total_cmp(&b.seen.top()))
        .expect("no second line");
    assert!(under.seen.right() <= 300.0, "{:?}", under.seen);
    assert!(
        (under.seen.left() - name.seen.left()).abs() < 1.0,
        "{} at {:?}, name at {:?}",
        under.words,
        under.seen,
        name.seen
    );
}
