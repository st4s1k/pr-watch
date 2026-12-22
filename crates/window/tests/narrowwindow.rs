use crate::common;

use crate::common::Told;
use common::fixed::WORLD;
use common::watching::{
    accounts_world, fields_world, usage_world, window_sized, words_of, Watching, CHAT_DRAFT_WORLD,
};
use eframe::egui::{self, vec2, Pos2, Rect, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::collision;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::keys::Act;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::search::{Scope, Search};
use prw_window::settings::Section;
use prw_window::tool::Tool;
use serde_json::Value;

const NARROW_WIDTHS: [f32; 2] = [480.0, 520.0];
const HEIGHT: f32 = 900.0;

fn frame_rect(width: f32) -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(width, HEIGHT))
}

fn assert_clean(harness: &Harness<'static, App>, width: f32) {
    collision::assert_no_collisions(&harness.ctx, &harness.output().shapes, frame_rect(width));
}

#[test]
fn detail_steps_have_no_overlap_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        let (prw, _) = Watching::new();
        let mut harness = window_sized(
            &format!("narrow-detail-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        let data = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
        let step_names: Vec<String> = data.band.cards[0]
            .steps
            .iter()
            .map(|s| s.name.clone())
            .collect();
        assert_eq!(step_names.len(), 4);
        harness.state_mut().state.selected = data.band.cards.first().map(|c| c.key.clone());
        harness.state_mut().state.my_prs = Some(data);
        harness.state_mut().focus_pane(Pane::Detail);
        harness.run_steps(6);

        assert_clean(&harness, width);

        let rects: Vec<Rect> = step_names
            .iter()
            .map(|name| harness.get_by_role_and_label(Role::Label, name).rect())
            .collect();
        if harness
            .state()
            .pane_rect(Pane::Detail)
            .is_some_and(|r| r.width() < theme::COMPACT)
        {
            for pair in rects.windows(2) {
                assert!(
                    pair[1].top() >= pair[0].bottom() - 0.5,
                    "step {:?} did not stack below {:?} at {width}",
                    pair[1],
                    pair[0]
                );
            }
        }
    }
}

const SETTINGS_SECTIONS: [Section; 5] = [
    Section::General,
    Section::Accounts,
    Section::Reviews,
    Section::MyPrs,
    Section::Tickets,
];

fn settings_widths() -> [f32; 4] {
    let two_columns_from =
        theme::SETTINGS_NARROW + 2.0 * (theme::MODAL_EDGE + f32::from(theme::DIALOG_PAD));
    let [narrowest, narrow] = NARROW_WIDTHS;
    [
        narrowest,
        narrow,
        two_columns_from - 20.0,
        two_columns_from + 20.0,
    ]
}

#[test]
fn every_section_of_settings_has_no_overlap_in_a_narrow_window_and_around_its_two_layouts() {
    for width in settings_widths() {
        for section in SETTINGS_SECTIONS {
            let (prw, _) = Watching::new();
            let prw = prw
                .field_answers(vec![Ok(fields_world())])
                .with_accounts(accounts_world());
            let mut harness = window_sized(
                &format!("narrow-settings-{section:?}-{width}.json"),
                prw,
                vec2(width, HEIGHT),
            );
            harness.state_mut().close_pane(Pane::Detail);
            harness.state_mut().focus_pane(Pane::Settings);
            harness.state_mut().state.open_setting(section);
            harness.run_steps(6);

            assert_clean(&harness, width);

            if (width - 520.0).abs() < 0.5 && section == Section::General {
                let pane = harness
                    .state()
                    .pane_rect(Pane::Settings)
                    .expect("Settings pane rect");
                let label = harness
                    .get_by_role_and_label(Role::Label, "Dark theme")
                    .rect();
                let control = harness
                    .get_by_role_and_label(Role::ComboBox, "Dark theme")
                    .rect();
                assert!(
                    !control.intersects(label),
                    "Dark theme control {control:?} overlaps label {label:?}"
                );
                assert!(
                    control.right() <= pane.right() + 0.5,
                    "Dark theme control {control:?} overflows Settings pane {pane:?}"
                );
            }
        }
    }
}

#[test]
fn settings_shortcuts_have_no_overlap_and_reset_fits_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        let act = Act::CheckNow;
        let mut map = std::collections::BTreeMap::new();
        map.insert(act.id(), "Cmd+Shift+K".to_string());
        let (prw, _) = Watching::new();
        let prw = prw.with_keys(map);
        let mut harness = window_sized(
            &format!("narrow-shortcuts-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Settings);
        harness.state_mut().state.open_setting(Section::Shortcuts);
        harness.run_steps(6);

        assert_clean(&harness, width);

        let pane = harness
            .state()
            .pane_rect(Pane::Settings)
            .expect("Settings pane rect");
        let tabs = prw_window::keys::TabNames::of(
            &harness.state().frame,
            harness.state().state.jira_signed_in,
        );
        let reset = harness
            .get_by_role_and_label(Role::Link, &format!("Reset {}", act.label(&tabs)))
            .rect();
        assert!(
            reset.right() <= pane.right() + 0.5,
            "Reset link {reset:?} overflows Settings pane {pane:?} at {width}"
        );
        let full_w = harness.ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                "Reset".to_string(),
                theme::regular(theme::BODY),
                egui::Color32::WHITE,
            )
            .size()
            .x
        });
        assert!(
            reset.width() + 0.5 >= full_w,
            "Reset link {reset:?} narrower than text width {full_w}"
        );
    }
}

#[test]
fn search_palette_fits_within_margins_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        let (prw, _) = Watching::new();
        let mut harness = window_sized(
            &format!("narrow-search-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().state.search = Some(Search::new(Scope::All));
        harness.run_steps(6);

        assert_clean(&harness, width);

        let input = harness.get_by_role(Role::TextInput).rect();
        assert!(
            input.left() >= theme::MODAL_EDGE - 1.0
                && input.right() <= width - theme::MODAL_EDGE + 1.0,
            "Search input {input:?} outside margins [{}, {}] at {width}",
            theme::MODAL_EDGE,
            width - theme::MODAL_EDGE
        );
    }
}

#[test]
fn usage_pane_has_no_overlap_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        let (prw, _) = Watching::new();
        let prw = prw.usage_answers(vec![Ok(usage_world())]);
        let mut harness = window_sized(
            &format!("narrow-usage-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Usage);
        harness.run_steps(6);

        assert_clean(&harness, width);

        let refresh = harness.get_by_label("Refresh Usage").rect();
        let mut compared = 0;
        for node in harness.query_all_by_role(Role::Label) {
            let label = words_of(&node);
            if !label.is_empty() {
                compared += 1;
                assert!(
                    !refresh.intersects(node.rect()),
                    "Refresh Usage {refresh:?} intersects label '{label}' {:?} at {width}",
                    node.rect()
                );
            }
        }
        assert!(compared > 0, "no label was compared at {width}");
    }
}

fn has_back(harness: &Harness<'static, App>) -> bool {
    harness.query_all_by_label("\u{2039} Back").next().is_some()
}

#[test]
fn narrow_window_queue_in_right_top_fills_between_rails_with_back() {
    for width in NARROW_WIDTHS {
        let (prw, _) = Watching::new();
        let mut harness = window_sized(
            &format!("narrow-queue-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        let data = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
        let list_title = data.band.cards[0].title.clone();
        harness.state_mut().state.my_prs = Some(data);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Queue);
        harness.run_steps(6);

        assert_clean(&harness, width);
        assert!(has_back(&harness), "expected Back link at {width}");
        assert!(
            harness.query_all_by_label(&list_title).next().is_none(),
            "center list text '{list_title}' should not be drawn while Queue fills at {width}"
        );
        let queue_rect = harness
            .state()
            .pane_rect(Pane::Queue)
            .expect("Queue pane rect");
        assert!(
            queue_rect.width() >= width - 100.0,
            "Queue rect {queue_rect:?} did not fill between rails at {width}"
        );
        assert!(harness.state().pane_rect(Pane::List).is_none());
    }
}

#[test]
fn narrow_window_repos_in_left_top_fills_between_rails_with_back() {
    for width in NARROW_WIDTHS {
        let (prw, _) = Watching::new();
        let mut harness = window_sized(
            &format!("narrow-repos-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        let data = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
        let list_title = data.band.cards[0].title.clone();
        harness.state_mut().state.my_prs = Some(data);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Sidebar);
        harness.run_steps(6);

        assert_clean(&harness, width);
        assert!(has_back(&harness), "expected Back link at {width}");
        assert!(
            harness.query_all_by_label(&list_title).next().is_none(),
            "center list text '{list_title}' should not be drawn while Repos fills at {width}"
        );
        let repos_rect = harness
            .state()
            .pane_rect(Pane::Sidebar)
            .expect("Repos pane rect");
        assert!(
            repos_rect.width() >= width - 100.0,
            "Repos rect {repos_rect:?} did not fill between rails at {width}"
        );
    }
}

#[test]
fn clicking_back_closes_filling_side_pane_and_restores_list() {
    let (prw, _) = Watching::new();
    let mut harness = window_sized("narrow-back-click.json", prw, vec2(520.0, HEIGHT));
    let data = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    let list_title = data.band.cards[0].title.clone();
    harness.state_mut().state.my_prs = Some(data);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Queue);
    harness.run_steps(6);

    assert!(has_back(&harness));
    harness.get_by_label("\u{2039} Back").click();
    harness.run_steps(6);

    assert!(!has_back(&harness));
    assert!(!harness.state().on_screen(Pane::Queue));
    assert!(harness.state().on_screen(Pane::List));
    harness.get_by_label(&list_title);
    assert_clean(&harness, 520.0);
}

#[test]
fn wide_window_docks_side_pane_beside_center_without_back() {
    for width in [800.0_f32, 1200.0] {
        let (prw, _) = Watching::new();
        let mut harness = window_sized(
            &format!("wide-queue-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Queue);
        harness.run_steps(6);

        assert!(!has_back(&harness), "unexpected Back link at {width}");
        let center = harness
            .state()
            .pane_rect(Pane::List)
            .expect("List pane rect");
        assert!(
            center.width() + 0.5 >= theme::CENTER_MIN,
            "center rect {center:?} narrower than CENTER_MIN at {width}"
        );
        assert!(harness.state().pane_rect(Pane::Queue).is_some());
    }
}

#[test]
fn side_pane_opened_at_520_docks_at_saved_width_after_resizing_to_1200() {
    let (prw, _) = Watching::new();
    let mut harness = window_sized("narrow-resize-1200.json", prw, vec2(520.0, HEIGHT));
    harness.state_mut().close_pane(Pane::Detail);
    let saved_right = 340.0;
    harness.state_mut().frame.sizes.right = saved_right;
    harness.state_mut().toggle_tool(Tool::ReviewQueue);
    harness.run_steps(6);

    assert!(has_back(&harness));
    assert!((harness.state().frame.sizes.right - saved_right).abs() < 0.5);

    harness.set_size(vec2(1200.0, HEIGHT));
    harness.run_steps(6);

    assert!(!has_back(&harness));
    let queue_rect = harness
        .state()
        .pane_rect(Pane::Queue)
        .expect("Queue pane rect at 1200");
    assert!(
        (queue_rect.width() - saved_right).abs() < 12.0,
        "Queue width {} did not restore saved width {saved_right}",
        queue_rect.width()
    );
}

fn draft_and_chat(name: &str, width: f32) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let draft_body: Value = serde_json::from_str(CHAT_DRAFT_WORLD).expect("draft world");
    let prw = prw.tool_read_answers(
        "/api/newticket/draft",
        vec![Told {
            ok: true,
            body: draft_body,
        }],
    );
    let mut harness = window_sized(name, prw, vec2(width, HEIGHT));
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(8);
    harness.state_mut().focus_pane(Pane::Draft);
    harness.run_steps(4);
    harness.state_mut().focus_pane(Pane::Chat);
    harness.run_steps(6);
    harness
}

#[test]
fn narrow_window_draft_and_chat_lets_chat_fill_with_back() {
    for width in NARROW_WIDTHS {
        let harness = draft_and_chat(&format!("narrow-draft-chat-{width}.json"), width);

        assert_clean(&harness, width);
        assert!(has_back(&harness), "expected Back link at {width}");
        let chat_rect = harness
            .state()
            .pane_rect(Pane::Chat)
            .expect("Chat pane rect");
        assert!(
            chat_rect.width() >= width - 100.0,
            "Chat rect {chat_rect:?} did not fill between rails at {width}"
        );
        assert!(
            harness.state().pane_rect(Pane::Draft).is_none(),
            "Draft should not be drawn while Chat fills at {width}"
        );
        assert!(
            harness
                .query_all_by_label("Close the payment check when an order is voided")
                .next()
                .is_none()
                || harness.state().pane_rect(Pane::Draft).is_none()
        );
    }
}

#[test]
fn clicking_back_from_chat_restores_draft_with_its_title_kept() {
    let mut harness = draft_and_chat("narrow-draft-back.json", 520.0);
    assert!(has_back(&harness));

    harness.get_by_label("\u{2039} Back").click();
    harness.run_steps(6);

    assert!(!has_back(&harness));
    assert!(!harness.state().on_screen(Pane::Chat));
    assert!(harness.state().on_screen(Pane::Draft));
    assert!(harness.state().pane_rect(Pane::Draft).is_some());
    assert!(
        harness
            .query_all_by_role(Role::MultilineTextInput)
            .any(|n| n
                .accesskit_node()
                .value()
                .is_some_and(|v| v == "Close the payment check when an order is voided")),
        "draft title input did not keep its title after returning from Chat"
    );
}

#[test]
fn focusing_draft_while_chat_fills_closes_chat_and_shows_draft() {
    let mut harness = draft_and_chat("narrow-focus-draft.json", 520.0);
    assert!(has_back(&harness));
    assert!(!harness.state().on_screen(Pane::Draft));

    harness.state_mut().focus_pane(Pane::Draft);
    assert!(
        harness.state().on_screen(Pane::Draft),
        "on_screen(Pane::Draft) must hold right after focus_pane(Pane::Draft)"
    );
    harness.run_steps(6);

    assert!(!has_back(&harness));
    assert!(!harness.state().on_screen(Pane::Chat));
    assert!(harness.state().pane_rect(Pane::Draft).is_some());
}

#[test]
fn wide_window_docks_chat_beside_draft_without_back() {
    for width in [800.0_f32, 1200.0] {
        let harness = draft_and_chat(&format!("wide-draft-chat-{width}.json"), width);

        assert!(!has_back(&harness), "unexpected Back link at {width}");
        let draft_rect = harness
            .state()
            .pane_rect(Pane::Draft)
            .expect("Draft pane rect");
        assert!(
            draft_rect.width() + 0.5 >= theme::CENTER_MIN,
            "Draft rect {draft_rect:?} narrower than CENTER_MIN at {width}"
        );
        assert!(harness.state().pane_rect(Pane::Chat).is_some());
    }
}

#[cfg(feature = "dev")]
mod developer {
    use super::*;

    #[test]
    fn narrow_window_dev_side_panes_fill_with_back_and_no_overlap() {
        use prw_dev::Board;
        use serde_json::json;
        let tools = [
            Tool::BuildUsage,
            Tool::BuildActivity,
            Tool::BuildAlerts,
            Tool::Topics,
            Tool::BuildSettings,
        ];
        let board = json!({
            "now": "12:00",
            "usage": {
                "line": {
                    "Ok": {
                        "plan": "Max",
                        "week": 34.5,
                        "week_used": 34.5,
                        "window": 18.0,
                        "window_resets": "14:00",
                        "calendar": 40.0,
                        "pace": "behind",
                        "reset_at": 1764000000
                    }
                },
                "series": {
                    "Ok": {
                        "now": 1763900000,
                        "reset": 1764000000,
                        "used": [[0.0, 0.0], [3.0, 34.5]],
                        "builds": [[0.0, 0.0], [3.0, 12.0]],
                        "prwatch": [[0.0, 0.0], [3.0, 3.0]]
                    }
                },
                "gate": {
                    "mode": "calendar",
                    "points": 12.0,
                    "gap": 0.0,
                    "pause_start": 0.0,
                    "corner": 0.0,
                    "keep_day": 0.0,
                    "follow_line": false,
                    "spend": 0.0,
                    "spend_until": "",
                    "spend_at": 0,
                    "spend_end": 0,
                    "bad": {}
                },
                "held": null,
                "credit": { "Ok": null }
            },
            "settings": {
                "on": { "on": [false, false, true, false, false, false] },
                "auto_update": true,
                "lanes": {},
                "jobs": {},
                "by_size": {},
                "orders": { "plan": [], "build": [] }
            },
            "holds": { "lanes": {}, "jobs": {}, "pause": null, "stop": null },
            "runners": {},
            "jobs": { "Ok": [] },
            "lanes": {},
            "queues": {},
            "doneMarks": {},
            "sessions": { "Ok": { "runner": [], "yours": [], "others": [], "cleanup": [], "bad": [], "ps": null } },
            "errors": { "Ok": { "none_yet": true, "rows": [], "bad": [], "counts": { "came_back": 0, "handled_today": 0, "in_progress": 0, "flow": 0 } } },
            "released": { "Ok": { "today": 0, "rows": [], "bad": [] } },
            "shares": { "Ok": null }
        });
        for tool in tools {
            let (prw, _) = Watching::new();
            let mut harness = window_sized(
                &format!("narrow-dev-{tool:?}.json"),
                prw,
                vec2(520.0, HEIGHT),
            );
            harness
                .state_mut()
                .state
                .dev_panes
                .set_board(Board::new(board.clone()));
            harness.state_mut().close_pane(Pane::Detail);
            harness.state_mut().focus_pane(tool.pane());
            harness.run_steps(6);

            assert!(has_back(&harness), "expected Back link for {tool:?}");
            let rect = harness
                .state()
                .pane_rect(tool.pane())
                .expect("dev pane rect");
            assert!(
                rect.width() >= 520.0 - 100.0,
                "{tool:?} rect {rect:?} did not fill between rails"
            );
            assert_clean(&harness, 520.0);
        }
    }
}
