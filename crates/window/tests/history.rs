use std::path::{Path, PathBuf};

use crate::common::watching::{fresh, window_on, Watching};
use egui_kittest::kittest::Queryable;
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::history::{HistoryAnswer, HistoryPr, HistorySprint, HistoryStory, HistoryTicket};
use prw_window::myprs::MyPrs;

fn sample_history() -> HistoryAnswer {
    HistoryAnswer {
        searched: true,
        count: 6,
        sprints: vec![
            HistorySprint {
                id: "23".into(),
                name: "Sprint 23".into(),
                active: true,
                when: "ends Wed 25 Nov".into(),
                count: 3,
                stories: vec![HistoryStory {
                    key: "KIT-140".into(),
                    title: "Export job retries".into(),
                    url: "https://jira.example/browse/KIT-140".into(),
                    count: 2,
                    tickets: vec![HistoryTicket {
                        key: "KIT-143".into(),
                        title: "Retry header on export calls".into(),
                        url: "https://jira.example/browse/KIT-143".into(),
                        prs: vec![
                            HistoryPr {
                                key: "acme/harbor#214".into(),
                                title: "Add retry header to export calls".into(),
                                state: "merged".into(),
                                day: "16 Nov".into(),
                                place: "harbor #214".into(),
                                url: "https://github.com/acme/harbor/pull/214".into(),
                            },
                            HistoryPr {
                                key: "acme/harbor#209".into(),
                                title: "Retry header, first try".into(),
                                state: "closed".into(),
                                day: "12 Nov".into(),
                                place: "harbor #209".into(),
                                url: "https://github.com/acme/harbor/pull/209".into(),
                            },
                        ],
                    }],
                }],
                tickets: vec![HistoryTicket {
                    key: "KIT-151".into(),
                    title: "Round the quote to cents".into(),
                    url: "https://jira.example/browse/KIT-151".into(),
                    prs: vec![HistoryPr {
                        key: "acme/lantern#58".into(),
                        title: "Round quote to cents".into(),
                        state: "merged".into(),
                        day: "13 Nov".into(),
                        place: "lantern #58".into(),
                        url: "https://github.com/acme/lantern/pull/58".into(),
                    }],
                }],
                prs: Vec::new(),
            },
            HistorySprint {
                id: "22".into(),
                name: "Sprint 22".into(),
                active: false,
                when: "ended Wed 11 Nov".into(),
                count: 2,
                stories: Vec::new(),
                tickets: vec![HistoryTicket {
                    key: "KIT-132".into(),
                    title: "Column order in the file".into(),
                    url: "https://jira.example/browse/KIT-132".into(),
                    prs: vec![HistoryPr {
                        key: "acme/quarry#27".into(),
                        title: "Fix the column order".into(),
                        state: "merged".into(),
                        day: "5 Nov".into(),
                        place: "quarry #27".into(),
                        url: "https://github.com/acme/quarry/pull/27".into(),
                    }],
                }],
                prs: Vec::new(),
            },
            HistorySprint {
                id: "none".into(),
                name: "No sprint".into(),
                active: false,
                when: String::new(),
                count: 1,
                stories: Vec::new(),
                tickets: Vec::new(),
                prs: vec![HistoryPr {
                    key: "acme/quarry#33".into(),
                    title: "Drop the old report flag".into(),
                    state: "closed".into(),
                    day: "13 Nov".into(),
                    place: "quarry #33".into(),
                    url: "https://github.com/acme/quarry/pull/33".into(),
                }],
            },
        ],
    }
}

#[test]
fn history_reads_ask_no_search_while_closed_and_search_once_opened() {
    let closed_answer = HistoryAnswer {
        searched: false,
        count: 0,
        sprints: Vec::new(),
    };
    let (prw, seen) = Watching::new();
    let prw = prw.history_answers(vec![Ok(closed_answer), Ok(sample_history())]);
    let mut harness = window_on(
        fresh("history-reads"),
        prw,
        eframe::egui::vec2(1400.0, 900.0),
    );

    assert_eq!(seen.lock().unwrap().history_reads, vec![false]);

    harness.get_by_label("History").click();
    harness.run_steps(4);

    assert_eq!(seen.lock().unwrap().history_reads, vec![false, true]);
    assert!(harness.query_by_label("Sprint 23").is_some());
}

#[test]
fn opening_history_reads_cached_rows_first_then_refreshes_in_place() {
    let (prw, seen) = Watching::new();
    let mut refreshed = sample_history();
    refreshed.count = 7;
    let prw = prw.history_answers(vec![Ok(sample_history()), Ok(refreshed)]);

    let mut state = prw_window::historystate::HistoryState::default();
    state.read(&prw, true);
    assert_eq!(seen.lock().unwrap().history_reads, vec![false]);

    state.poll(&prw);
    assert_eq!(
        state.answer.as_ref().map(|a| (a.searched, a.count)),
        Some((true, 6))
    );
    assert!(state.is_reading());
    assert_eq!(seen.lock().unwrap().history_reads, vec![false, true]);

    state.poll(&prw);
    assert_eq!(
        state.answer.as_ref().map(|a| (a.searched, a.count)),
        Some((true, 7))
    );
    assert!(!state.is_reading());
}

#[test]
fn the_folds_keep_what_you_pressed() {
    let layout = fresh("history-folds");
    {
        let (prw, _) = Watching::new();
        let prw = prw.history_answers(vec![Ok(sample_history())]);
        let mut harness = window_on(layout.clone(), prw, eframe::egui::vec2(1400.0, 900.0));

        harness.get_by_label("History").click();
        harness.run_steps(3);
        harness.get_by_label("KIT-140 Export job retries").click();
        harness.run_steps(2);
        assert!(harness.query_by_label("KIT-143 ↗").is_some());

        harness.get_by_label("Sprint 23").click();
        harness.run_steps(2);
        assert!(harness
            .query_by_label("KIT-140 Export job retries")
            .is_none());

        harness.state_mut().keep_layout();
    }

    let (prw, _) = Watching::new();
    let prw = prw.history_answers(vec![Ok(sample_history()), Ok(sample_history())]);
    let mut harness = window_on(layout, prw, eframe::egui::vec2(1400.0, 900.0));

    assert!(
        harness.query_by_label("Sprint 23").is_some(),
        "History stayed open"
    );
    assert!(
        harness
            .query_by_label("KIT-140 Export job retries")
            .is_none(),
        "Sprint 23 stayed closed"
    );

    harness.get_by_label("Sprint 23").click();
    harness.run_steps(2);
    assert!(
        harness.query_by_label("KIT-143 ↗").is_some(),
        "KIT-140 stayed open inside Sprint 23"
    );
}

#[test]
fn my_prs_history_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("history-picture.json");
    let _ = std::fs::remove_file(&layout);
    let (prw, _) = Watching::new();
    let prw = prw.history_answers(vec![Ok(sample_history())]);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1400.0, 760.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(layout, Box::new(prw));
                app.state.my_prs = Some(MyPrs::default());
                app.state.history.answer = Some(sample_history());
                app.state.folds.keep(&Folds::history("all"), true);
                app.state
                    .folds
                    .keep(&Folds::history("story:23:KIT-140"), true);
                app
            });
    harness.run_steps(6);
    let image = harness.render().expect("draw the window");
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).unwrap();
    image.save(folder.join("my-prs-history.png")).unwrap();
}
