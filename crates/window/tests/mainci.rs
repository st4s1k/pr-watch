use crate::common::watching::fix_clock;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_types::clock;
use prw_window::mainci::{CiDot, DotLook, FailingCheck, MainCi, MainCiState, RunningCheck};
use prw_window::myprs::{MyPrs, Watched};
use prw_window::sidebar::Sidebar;
use prw_window::state::State;

fn sidebar(watched: Vec<Watched>) -> Harness<'static, State> {
    let mut state = State::new();
    state.my_prs = Some(MyPrs {
        watched,
        ..Default::default()
    });
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(320.0, 400.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Sidebar { state }.ui(ui);
                },
                state,
            );
    harness.run();
    harness
}

fn opened_urls(harness: &Harness<'static, State>) -> Vec<String> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect()
}

fn repo(name: &str, main_ci: Option<MainCi>, error: &str) -> Watched {
    Watched {
        name: name.into(),
        host: "git.corp.test".into(),
        repo: format!("acme/{name}"),
        branch: "main".into(),
        auto_review: true,
        waiting: false,
        error: error.into(),
        main_ci,
    }
}

#[test]
fn watched_deserializes_host_branch_and_main_ci() {
    let body = r#"{
        "band": {},
        "watched": [{
            "name": "orders",
            "host": "git.corp.test",
            "repo": "acme/orders",
            "branch": "main",
            "autoReview": true,
            "waiting": false,
            "error": "",
            "mainCi": {
                "state": "red",
                "sha": "abc1234",
                "commit": "abc1234567890",
                "failing": [{"name": "build", "url": "https://git.corp.test/acme/orders/runs/7", "at": "2026-12-15T10:00:00Z"}],
                "going": [{"name": "deploy", "status": "in_progress", "url": "https://git.corp.test/acme/orders/runs/8", "started": "2026-12-15T10:02:00Z"}],
                "redSince": "2026-12-15T10:00:00Z",
                "error": null
            }
        }]
    }"#;
    let parsed = serde_json::from_str::<MyPrs>(body).expect("parses watched mainCi");
    let one = &parsed.watched[0];
    assert_eq!(one.host, "git.corp.test");
    assert_eq!(one.branch, "main");
    let ci = one.main_ci.as_ref().expect("main_ci present");
    assert_eq!(ci.state, MainCiState::Red);
    assert_eq!(ci.sha, "abc1234");
    assert_eq!(ci.commit, "abc1234567890");
    assert_eq!(ci.failing.len(), 1);
    assert_eq!(ci.failing[0].name, "build");
    assert_eq!(
        ci.failing[0].url,
        "https://git.corp.test/acme/orders/runs/7"
    );
    assert_eq!(ci.going.len(), 1);
    assert_eq!(ci.going[0].name, "deploy");
    assert_eq!(ci.red_since, "2026-12-15T10:00:00Z");
    assert_eq!(ci.error, None);
}

#[test]
fn dot_look_follows_error_and_main_ci_state() {
    let broken = repo(
        "broken",
        Some(MainCi {
            state: MainCiState::Green,
            ..Default::default()
        }),
        "dial tcp: no such host",
    );
    let red = repo(
        "red",
        Some(MainCi {
            state: MainCiState::Red,
            ..Default::default()
        }),
        "",
    );
    let running = repo(
        "running",
        Some(MainCi {
            state: MainCiState::Running,
            ..Default::default()
        }),
        "",
    );
    let green = repo(
        "green",
        Some(MainCi {
            state: MainCiState::Green,
            ..Default::default()
        }),
        "",
    );
    let none = repo(
        "none",
        Some(MainCi {
            state: MainCiState::None,
            ..Default::default()
        }),
        "",
    );
    let unread = repo("unread", None, "");

    assert_eq!(CiDot::of(&broken).look(), DotLook::Error);
    assert_eq!(CiDot::of(&red).look(), DotLook::Red);
    assert_eq!(CiDot::of(&running).look(), DotLook::Running);
    assert_eq!(CiDot::of(&green).look(), DotLook::Green);
    assert_eq!(CiDot::of(&none).look(), DotLook::Grey);
    assert_eq!(CiDot::of(&unread).look(), DotLook::Grey);
}

#[test]
fn hovering_each_dot_shows_its_plain_english_tooltip_and_cursor() {
    fix_clock();
    let ten_min_ago = clock::stamp(clock::now() - 600);
    let mut harness = sidebar(vec![
        repo(
            "orders",
            Some(MainCi {
                state: MainCiState::Red,
                sha: "abc1234".into(),
                commit: "abc1234567890".into(),
                failing: vec![
                    FailingCheck {
                        name: "build".into(),
                        url: "https://git.corp.test/acme/orders/runs/1".into(),
                        at: ten_min_ago.clone(),
                    },
                    FailingCheck {
                        name: "lint".into(),
                        url: String::new(),
                        at: ten_min_ago.clone(),
                    },
                ],
                red_since: ten_min_ago,
                ..Default::default()
            }),
            "",
        ),
        repo(
            "deploy",
            Some(MainCi {
                state: MainCiState::Running,
                commit: "def5678901234".into(),
                going: vec![RunningCheck {
                    name: "release".into(),
                    status: "in_progress".into(),
                    url: "https://git.corp.test/acme/deploy/runs/9".into(),
                    started: String::new(),
                }],
                ..Default::default()
            }),
            "",
        ),
        repo(
            "api",
            Some(MainCi {
                state: MainCiState::Green,
                sha: "1122334".into(),
                commit: "11223344556677".into(),
                ..Default::default()
            }),
            "",
        ),
        repo(
            "empty",
            Some(MainCi {
                state: MainCiState::None,
                ..Default::default()
            }),
            "",
        ),
        repo("web", None, "dial tcp: no such host"),
    ]);

    harness.get_by_label("Main CI, orders").hover();
    harness.run_steps(40);
    assert!(
        harness
            .query_by_label("main failed: build, lint · since 10 min ago")
            .is_some(),
        "red dot tooltip shows failing check names and since when"
    );
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );

    harness.get_by_label("Main CI, deploy").hover();
    harness.run_steps(40);
    assert!(
        harness.query_by_label("main running: release").is_some(),
        "blue dot tooltip shows running check names"
    );
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );

    harness.get_by_label("Main CI, api").hover();
    harness.run_steps(40);
    assert!(
        harness.query_by_label("main passed at 1122334").is_some(),
        "green dot tooltip shows passed sha"
    );
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );

    harness.get_by_label("Main CI, empty").hover();
    harness.run_steps(40);
    assert!(
        harness.query_by_label("No checks on main").is_some(),
        "grey dot tooltip explains no checks"
    );
    assert_ne!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );

    harness.get_by_label("Main CI, web").hover();
    harness.run_steps(40);
    assert!(
        harness.query_by_label("dial tcp: no such host").is_some(),
        "error dot tooltip shows the read error"
    );
    assert_ne!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
}

#[test]
fn clicking_a_dot_opens_its_checks_url_without_switching_repo_filter() {
    let mut harness = sidebar(vec![
        repo(
            "red-direct",
            Some(MainCi {
                state: MainCiState::Red,
                commit: "aaa11112222".into(),
                failing: vec![FailingCheck {
                    name: "test".into(),
                    url: "https://git.corp.test/acme/red-direct/runs/42".into(),
                    at: String::new(),
                }],
                ..Default::default()
            }),
            "",
        ),
        repo(
            "red-fallback",
            Some(MainCi {
                state: MainCiState::Red,
                commit: "bbb33334444".into(),
                failing: vec![FailingCheck {
                    name: "test".into(),
                    url: String::new(),
                    at: String::new(),
                }],
                ..Default::default()
            }),
            "",
        ),
        repo(
            "blue-direct",
            Some(MainCi {
                state: MainCiState::Running,
                commit: "ccc55556666".into(),
                going: vec![RunningCheck {
                    name: "deploy".into(),
                    status: "in_progress".into(),
                    url: "https://git.corp.test/acme/blue-direct/runs/99".into(),
                    started: String::new(),
                }],
                ..Default::default()
            }),
            "",
        ),
        repo(
            "green-repo",
            Some(MainCi {
                state: MainCiState::Green,
                sha: "ddd7777".into(),
                commit: "ddd77778888".into(),
                ..Default::default()
            }),
            "",
        ),
    ]);

    harness.state_mut().repo_filter = Some("green-repo".into());
    harness.run();

    harness.get_by_label("Main CI, red-direct").click();
    harness.step();
    assert_eq!(
        opened_urls(&harness),
        ["https://git.corp.test/acme/red-direct/runs/42"]
    );
    assert_eq!(
        harness.state().repo_filter.as_deref(),
        Some("green-repo"),
        "clicking red dot does not switch repo filter"
    );

    harness.get_by_label("Main CI, red-fallback").click();
    harness.step();
    assert_eq!(
        opened_urls(&harness),
        ["https://git.corp.test/acme/red-fallback/commit/bbb33334444/checks"]
    );
    assert_eq!(harness.state().repo_filter.as_deref(), Some("green-repo"));

    harness.get_by_label("Main CI, blue-direct").click();
    harness.step();
    assert_eq!(
        opened_urls(&harness),
        ["https://git.corp.test/acme/blue-direct/runs/99"]
    );
    assert_eq!(harness.state().repo_filter.as_deref(), Some("green-repo"));

    harness.get_by_label("Main CI, green-repo").click();
    harness.step();
    assert_eq!(
        opened_urls(&harness),
        ["https://git.corp.test/acme/green-repo/commit/ddd77778888/checks"]
    );
    assert_eq!(harness.state().repo_filter.as_deref(), Some("green-repo"));
}

#[test]
fn non_http_check_urls_are_rejected_and_not_opened() {
    for bad in [
        "FILE:///Applications/Test.app",
        "file:///Applications/Test.app",
        "smb://host/share",
        "applescript://com.apple.scripteditor",
    ] {
        let watched = repo(
            "unsafe",
            Some(MainCi {
                state: MainCiState::Red,
                failing: vec![FailingCheck {
                    name: "build".into(),
                    url: bad.into(),
                    at: String::new(),
                }],
                ..Default::default()
            }),
            "",
        );
        assert_eq!(CiDot::of(&watched).url(), None, "{bad}");
    }
}
