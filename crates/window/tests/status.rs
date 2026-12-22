use crate::common;

use common::watching::{update_world, window_on, Watching};
use eframe::egui::{vec2, Rect, Ui};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::theme::{self, Tone};
use prw_window::app::App;
use prw_window::errors::{ErrorsAnswer, Filter, Severity, Summary};
#[cfg(feature = "plus")]
use prw_window::mainview::MainView;
use prw_window::pane::Pane;
use prw_window::sessions::SessionsAnswer;
use prw_window::state::State;
use prw_window::status::{
    problems, summary, DevFit, LoadFit, Problem, StatusButton, StripFit, StripWidths,
};
use prw_window::tickets::Tickets;

fn errors_state(state: &mut State, open: usize, worst: Option<&str>) {
    state.errors.set_answer(Some(ErrorsAnswer {
        summary: Summary {
            open,
            worst: worst.map(String::from),
        },
        errors: Vec::new(),
    }));
}

fn sessions_state(state: &mut State, rogue: usize) {
    state.sessions.set_answer(Some(SessionsAnswer {
        rogue,
        ..SessionsAnswer::default()
    }));
}

fn jira_state(state: &mut State, last_read: &str) {
    state.tickets.answer = Some(Tickets {
        login: true,
        last_read: last_read.into(),
        ..Tickets::default()
    });
}

#[test]
fn nothing_wrong_gives_no_problem_zero_plain_and_status_words() {
    let state = State::new();
    assert_eq!(problems(&state), []);
    assert_eq!(summary(&state, None), (0, Tone::Plain));
    assert_eq!(StatusButton::button_label(0), "Status");
}

#[test]
fn open_errors_count_and_tone_match_worst_severity() {
    let mut err_state = State::new();
    errors_state(&mut err_state, 3, Some("error"));
    let list = problems(&err_state);
    assert_eq!(
        list,
        vec![Problem {
            name: "Errors",
            words: "3 open, the worst an error".into(),
            count: 3,
            tone: Tone::Red,
            pane: Pane::Errors,
        }]
    );
    assert_eq!(summary(&err_state, None), (3, Tone::Red));
    assert_eq!(StatusButton::button_label(3), "Status 3");

    let mut warn_state = State::new();
    errors_state(&mut warn_state, 2, Some("warning"));
    assert_eq!(summary(&warn_state, None), (2, Tone::Amber));

    let mut info_state = State::new();
    errors_state(&mut info_state, 1, Some("info"));
    assert_eq!(summary(&info_state, None), (1, Tone::Muted));
}

#[test]
fn stuck_sessions_and_jira_not_answering_add_counts_and_tones() {
    let mut stuck = State::new();
    sessions_state(&mut stuck, 2);
    let list = problems(&stuck);
    assert_eq!(
        list,
        vec![Problem {
            name: "Sessions",
            words: "2 stuck".into(),
            count: 2,
            tone: Tone::Red,
            pane: Pane::Sessions,
        }]
    );
    assert_eq!(summary(&stuck, None), (2, Tone::Red));

    let mut jira_bad = State::new();
    jira_state(&mut jira_bad, "Jira did not answer 02:00");
    let list = problems(&jira_bad);
    assert_eq!(
        list,
        vec![Problem {
            name: "Jira",
            words: "did not answer 02:00".into(),
            count: 1,
            tone: Tone::Amber,
            pane: Pane::Tickets,
        }]
    );
    assert_eq!(summary(&jira_bad, None), (1, Tone::Amber));

    let mut jira_empty = State::new();
    jira_state(&mut jira_empty, "Jira answered with no tickets 02:00");
    assert_eq!(
        problems(&jira_empty),
        vec![Problem {
            name: "Jira",
            words: "answered with no tickets 02:00".into(),
            count: 1,
            tone: Tone::Amber,
            pane: Pane::Tickets,
        }]
    );

    let mut jira_ok = State::new();
    jira_state(&mut jira_ok, "as of 02:00");
    assert_eq!(problems(&jira_ok), []);
    assert_eq!(summary(&jira_ok, None), (0, Tone::Plain));
}

#[test]
fn combined_problems_and_devboard_summary_sum_and_take_worst_tone() {
    let mut all_red = State::new();
    errors_state(&mut all_red, 1, Some("error"));
    sessions_state(&mut all_red, 2);
    jira_state(&mut all_red, "Jira did not answer 02:00");
    assert_eq!(summary(&all_red, None), (4, Tone::Red));
    assert_eq!(summary(&all_red, Some((3, Tone::Amber))), (7, Tone::Red));

    let mut warn_jira = State::new();
    errors_state(&mut warn_jira, 1, Some("warning"));
    jira_state(&mut warn_jira, "Jira did not answer 02:00");
    assert_eq!(summary(&warn_jira, None), (2, Tone::Amber));

    let mut info_only = State::new();
    errors_state(&mut info_only, 1, Some("info"));
    assert_eq!(
        summary(&info_only, Some((3, Tone::Amber))),
        (4, Tone::Amber)
    );
}

#[test]
fn a_devboard_tone_worse_than_the_windows_wins_and_its_count_adds() {
    let mut warnings = State::new();
    errors_state(&mut warnings, 2, Some("warning"));
    assert_eq!(summary(&warnings, Some((2, Tone::Red))), (4, Tone::Red));
    assert_eq!(
        summary(&State::new(), Some((1, Tone::Muted))),
        (1, Tone::Muted)
    );
}

#[test]
fn info_guard_refusals_do_not_inflate_status_but_stay_visible_in_errors() {
    let answer = serde_json::from_str::<ErrorsAnswer>(
        r#"{"summary": {"open": 0, "worst": null}, "errors": [
            {"id": "g1", "source": "background sessions", "severity": "info",
             "message": "no_gap refused", "resolved": false}
        ]}"#,
    )
    .expect("valid errors answer");
    let mut state = State::new();
    state.errors.set_answer(Some(answer.clone()));
    assert_eq!(problems(&state), []);
    assert_eq!(summary(&state, None), (0, Tone::Plain));
    assert_eq!(StatusButton::button_label(0), "Status");

    let (open_all, resolved_all) = Filter::default().shown(&answer.errors);
    assert_eq!(open_all.len(), 1);
    assert_eq!(open_all[0].id, "g1");
    assert_eq!(resolved_all, Vec::<&_>::new());

    let info_filter = Filter {
        severity: Some(Severity::Info),
        ..Filter::default()
    };
    let (open_info, _) = info_filter.shown(&answer.errors);
    assert_eq!(open_info.len(), 1);
    assert_eq!(open_info[0].id, "g1");
}

#[test]
fn strip_fit_drops_cores_update_done_cells_load_then_status() {
    let w = StripWidths {
        fixed: 500.0,
        strip_sep: 12.0,
        status: 80.0,
        dev_switch: 34.0,
        dev_label: 60.0,
        load_text: 70.0,
        load_cells: 40.0,
        load_cores: 70.0,
        done: 60.0,
        mode: 0.0,
        update: 120.0,
    };
    assert_eq!(
        StripFit::fit(1046.0, w),
        StripFit {
            status: true,
            dev: DevFit {
                switch: true,
                label: true,
                mode: false,
            },
            load: LoadFit {
                text: true,
                cells: true,
                cores: true,
            },
            done: true,
            update: true,
        }
    );
    assert_eq!(
        StripFit::fit(1000.0, w),
        StripFit {
            status: true,
            dev: DevFit {
                switch: true,
                label: true,
                mode: false,
            },
            load: LoadFit {
                text: true,
                cells: true,
                cores: false,
            },
            done: true,
            update: true,
        }
    );
    assert_eq!(
        StripFit::fit(900.0, w),
        StripFit {
            status: true,
            dev: DevFit {
                switch: true,
                label: true,
                mode: false,
            },
            load: LoadFit {
                text: true,
                cells: true,
                cores: false,
            },
            done: true,
            update: false,
        }
    );
    assert_eq!(
        StripFit::fit(820.0, w),
        StripFit {
            status: true,
            dev: DevFit {
                switch: true,
                label: true,
                mode: false,
            },
            load: LoadFit {
                text: true,
                cells: true,
                cores: false,
            },
            done: false,
            update: false,
        }
    );
    assert_eq!(
        StripFit::fit(760.0, w),
        StripFit {
            status: true,
            dev: DevFit {
                switch: true,
                label: true,
                mode: false,
            },
            load: LoadFit {
                text: true,
                cells: false,
                cores: false,
            },
            done: false,
            update: false,
        }
    );
    assert_eq!(
        StripFit::fit(700.0, w),
        StripFit {
            status: true,
            dev: DevFit {
                switch: true,
                label: false,
                mode: false,
            },
            load: LoadFit {
                text: true,
                cells: false,
                cores: false,
            },
            done: false,
            update: false,
        }
    );
    assert_eq!(
        StripFit::fit(640.0, w),
        StripFit {
            status: true,
            dev: DevFit {
                switch: true,
                label: false,
                mode: false,
            },
            load: LoadFit::default(),
            done: false,
            update: false,
        }
    );
    assert_eq!(
        StripFit::fit(600.0, w),
        StripFit {
            status: true,
            dev: DevFit::default(),
            load: LoadFit::default(),
            done: false,
            update: false,
        }
    );
    assert_eq!(StripFit::fit(590.0, w), StripFit::default());
}

#[test]
fn strip_fit_accounts_for_mode_width() {
    let w = StripWidths {
        fixed: 500.0,
        strip_sep: 12.0,
        status: 80.0,
        dev_switch: 34.0,
        dev_label: 60.0,
        load_text: 70.0,
        load_cells: 40.0,
        load_cores: 70.0,
        done: 60.0,
        mode: 50.0,
        update: 0.0,
    };
    assert!(StripFit::fit(920.0, w).dev.mode);
    assert!(!StripFit::fit(860.0, w).dev.mode);
}

fn open_with_problems(name: &str, width: f32) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let prw = prw.update_answers(vec![Ok(update_world())]);
    let mut harness = window_on(common::watching::fresh(name), prw, vec2(width, 600.0));
    harness.state_mut().state.jira_signed_in = true;
    harness.state_mut().state.read_at = Some(1000.0);
    errors_state(&mut harness.state_mut().state, 2, Some("critical"));
    sessions_state(&mut harness.state_mut().state, 1);
    jira_state(&mut harness.state_mut().state, "Jira did not answer 02:00");
    harness.run_steps(4);
    harness
}

#[cfg(feature = "plus")]
#[test]
fn pressing_status_rows_opens_their_panes() {
    let mut harness = open_with_problems("status-presses.json", 1400.0);
    harness.get_by_label("Status 4").click();
    harness.run_steps(3);
    harness
        .get_by_label("Errors: 2 open, the worst critical")
        .click();
    harness.run_steps(4);
    assert!(harness.state().on_screen(Pane::Errors));

    harness.get_by_label("Status 4").click();
    harness.run_steps(3);
    harness.get_by_label("Sessions: 1 stuck").click();
    harness.run_steps(4);
    assert!(harness.state().on_screen(Pane::Sessions));

    harness.get_by_label("Status 4").click();
    harness.run_steps(3);
    harness.get_by_label("Jira: did not answer 02:00").click();
    harness.run_steps(4);
    assert_eq!(harness.state().frame.middle_pane(), Pane::Tickets);
    assert_eq!(harness.state().frame.view, MainView::MyTickets);
}

#[cfg(not(feature = "dev"))]
#[test]
fn standard_build_shows_status_and_load_without_done() {
    let (prw, _) = Watching::new();
    let mut harness = window_on(
        common::watching::fresh("status-standard-scene.json"),
        prw,
        vec2(1400.0, 600.0),
    );
    errors_state(&mut harness.state_mut().state, 2, Some("critical"));
    sessions_state(&mut harness.state_mut().state, 0);
    harness.run_steps(4);

    harness.get_by_label("Status 2");
    harness.get_by_label("Load");
    assert!(harness.query_by_label_contains("Done").is_none());

    harness.get_by_label("Status 2").click();
    harness.run_steps(3);
    harness.get_by_label("Errors: 2 open, the worst critical");
}

#[test]
fn narrow_window_still_draws_status() {
    let narrow = open_with_problems("status-narrow-1000.json", 1000.0);
    narrow.get_by_label("Status 4");
    let tighter = open_with_problems("status-narrow-680.json", 680.0);
    tighter.get_by_label("Status 4");
}

#[cfg(not(feature = "dev"))]
#[test]
fn top_bar_standard_after_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let dir = std::path::Path::new(&folder);
    std::fs::create_dir_all(dir).unwrap();
    let panel =
        serde_json::from_str::<prw_window::panel::PanelAnswer>(include_str!("worlds/panel.json"))
            .unwrap();
    let errors = serde_json::from_str::<ErrorsAnswer>(include_str!("worlds/errors.json")).unwrap();
    for (suffix, dark, open_popup) in [("dark", true, true), ("light", false, false)] {
        let (prw, _) = Watching::new();
        let mut harness = window_on(
            common::watching::fresh(&format!("after-std-{suffix}.json")),
            prw,
            vec2(1400.0, 600.0),
        );
        harness.state_mut().state.jira_signed_in = true;
        harness.state_mut().state.read_at = Some(1000.0);
        harness.state_mut().state.panel.answer = Some(panel.clone());
        harness
            .state_mut()
            .state
            .errors
            .set_answer(Some(errors.clone()));
        sessions_state(&mut harness.state_mut().state, 0);
        jira_state(&mut harness.state_mut().state, "Jira did not answer 02:00");
        let look = prw_window::appearance::Appearance {
            mode: if dark {
                prw_ui::themes::Mode::Dark
            } else {
                prw_ui::themes::Mode::Light
            },
            ..Default::default()
        };
        harness.state_mut().keep_look(look.clone());
        prw_ui::theme::install(&harness.ctx, look.shown(None).palette);
        harness.run_steps(4);
        if open_popup {
            harness.get_by_label("Status 3").click();
            harness.run_steps(4);
        }
        let full = harness.render().expect("render");
        image::imageops::crop_imm(&full, 0, 0, full.width(), 420)
            .to_image()
            .save(dir.join(format!("top-standard-after-{suffix}.png")))
            .unwrap();
    }
}

struct Popup {
    state: State,
    parts: usize,
    view: Rect,
    rows: Vec<Rect>,
}

impl Popup {
    fn draw(ui: &mut Ui, popup: &mut Popup) {
        let (count, tone) = summary(&popup.state, None);
        popup.rows.clear();
        let mut draw_parts = |ui: &mut Ui| {
            popup.view = ui.clip_rect();
            for at in 0..popup.parts {
                popup.rows.push(ui.label(format!("part {at}")).rect);
            }
        };
        StatusButton::show(ui, &popup.state, count, tone, Some(&mut draw_parts));
    }

    fn in_view(&self) -> usize {
        let rows = self.rows.iter();
        rows.filter(|row| self.view.contains_rect(**row)).count()
    }
}

fn status_popup(parts: usize) -> Harness<'static, Popup> {
    let mut state = State::new();
    sessions_state(&mut state, 1);
    let popup = Popup {
        state,
        parts,
        view: Rect::NOTHING,
        rows: Vec::new(),
    };
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(900.0, 900.0))
            .build_ui_state(Popup::draw, popup);
    harness.get_by_label("Status 1").click();
    harness.run_steps(4);
    harness.get_by_label("Sessions: 1 stuck");
    assert_eq!(harness.state().in_view(), parts);
    harness
}

#[test]
fn an_open_status_popup_grows_with_its_rows() {
    let mut harness = status_popup(1);
    harness.state_mut().parts = 10;
    harness.step();
    assert_eq!(harness.state().in_view(), 10, "{:?}", harness.state().view);
}

#[test]
fn an_open_status_popup_grows_to_its_most_height_and_no_further() {
    const MOST: f32 = 520.0;
    let mut harness = status_popup(1);
    harness.state_mut().parts = 100;
    harness.step();
    let high = harness.state().view.height();
    assert!(
        (MOST..MOST + theme::ROW).contains(&high),
        "the list is {high} high"
    );
}

#[test]
fn problems_that_come_while_the_status_popup_is_open_are_all_in_view() {
    let mut harness = open_with_problems("status-grows.json", 1400.0);
    errors_state(&mut harness.state_mut().state, 0, None);
    jira_state(&mut harness.state_mut().state, "as of 02:00");
    harness.run_steps(4);
    harness.get_by_label("Status 1").click();
    harness.run_steps(4);
    harness.get_by_label("Sessions: 1 stuck");
    errors_state(&mut harness.state_mut().state, 2, Some("critical"));
    jira_state(&mut harness.state_mut().state, "Jira did not answer 02:00");
    harness.step();
    let last = harness.get_by_label("Jira: did not answer 02:00").rect();
    let popup = harness
        .ctx
        .memory(|memory| {
            let layer = memory.layer_id_at(last.center_top())?;
            memory.area_rect(layer.id)
        })
        .expect("the popup's area");
    assert!(
        last.bottom() <= popup.bottom() - theme::PAD,
        "{last:?} is cut by {popup:?}"
    );
}
