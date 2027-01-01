use crate::common;

use common::painted::{filled, find, frame_around, painted, shapes, starting};
use common::watching::{
    accounts_world, activity_world, errors_world, fix_clock, recent_world, update_world,
    usage_world, window_sized, Watching, REPOS_WORLD,
};
use eframe::egui::{self, epaint::Shape, Role};
use egui_kittest::kittest::Queryable;
use prw_core::tokens::TokenPlace;
use prw_ui::theme;
use prw_ui::themes::Scheme;
use prw_window::appearance::{AppearanceSection, LookRow};
use prw_window::claudesection::ClaudeSection;
use prw_window::claudetool::{ClaudeAnswer, ClaudeState, How, Switch};
use prw_window::errors::{ErrorRow, ErrorsAnswer, ErrorsState, Summary};
use prw_window::errorspane::ErrorsPane;
use prw_window::fields::{FieldKind, FieldPart, FieldSetting, Fields};
use prw_window::fieldssection::FieldsSection;
use prw_window::folds::Folds;
use prw_window::framelayout::ChatTabSide;
use prw_window::health::{Check, Health};
use prw_window::jirasettings::JiraSection;
use prw_window::logrow::LogRow;
use prw_window::logs::LogName;
use prw_window::myprs::{MyPrs, Watched};
use prw_window::pane::Pane;
use prw_window::presetsection::PresetsSection;
use prw_window::repostool::{FixedLine, PresetEditor, ReposAnswer, ReposState, RuleDraft};
use prw_window::rulesection::RulesSection;
use prw_window::settings::SettingsState;
use prw_window::sidebar::Sidebar;
use prw_window::state::State;
use prw_window::tokenrow::{GithubTokens, TokenRow};
use prw_window::toolfeed::Feed;
use prw_window::updateline::{Note, UpdateDialog, UpdateState};
use prw_window::updatenews::UpdateNews;
use prw_window::usage::{AgyMeter, UsageKind};
use prw_window::whatsnew::{WhatsNew, WhatsNewDialog, WhatsNewState};
use std::collections::BTreeMap;
use std::sync::Arc;

fn has_chevron_line<S>(
    harness: &egui_kittest::Harness<'_, S>,
    fold_left: f32,
    body_rect: egui::Rect,
) -> bool {
    let want_x = fold_left + theme::PAD + theme::CARET / 2.0;
    shapes(&harness.output().shapes).into_iter().any(|shape| {
        let Shape::LineSegment {
            points: [a, b],
            stroke,
        } = shape
        else {
            return false;
        };
        let top = a.y.min(b.y);
        let bottom = a.y.max(b.y);
        stroke.color == theme::SPRING_NIGHT.hair
            && (a.x - b.x).abs() <= 0.5
            && (a.x - want_x).abs() <= 1.0
            && top <= body_rect.top() + 2.0
            && bottom >= body_rect.bottom() - 2.0
    })
}

#[test]
fn appearance_swatch_uses_active_theme_raised_edge_stroke() {
    for palette in [
        Scheme::default_for(true).palette,
        Scheme::default_for(false).palette,
    ] {
        let mut harness = prw_ui::kit_harness::builder(palette, common::setup)
            .with_size(egui::vec2(700.0, 260.0))
            .build_ui_state(
                |ui, settings: &mut SettingsState| {
                    let mut asks = Vec::new();
                    AppearanceSection {
                        settings,
                        chat_tabs: ChatTabSide::Top,
                    }
                    .ui(
                        ui,
                        &[LookRow::DarkTheme, LookRow::LightTheme],
                        &mut asks,
                    );
                },
                SettingsState::default(),
            );
        harness.run_steps(2);
        let swatches: Vec<_> = filled(&harness)
            .into_iter()
            .filter(|shape| {
                (shape.rect.width() - theme::SWATCH.x).abs() < 1.0
                    && (shape.rect.height() - theme::SWATCH.y).abs() < 1.0
            })
            .collect();
        assert!(swatches.len() >= 2, "expected 2 swatches, got {swatches:?}");
        for swatch in swatches {
            assert_eq!(swatch.stroke.color, palette.raised_edge);
        }
    }
}

#[test]
fn jira_token_buttons_stay_on_one_row_and_narrow_inputs_clamp() {
    let mut wide_state = SettingsState::default();
    wide_state.accounts = Some(accounts_world());
    let mut wide = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(740.0, 500.0))
        .build_ui_state(
            |ui, settings: &mut SettingsState| {
                let mut asks = Vec::new();
                JiraSection { settings }.ui(ui, &mut asks);
            },
            wide_state,
        );
    wide.run_steps(2);
    let test = wide.get_by_role_and_label(Role::Button, "Test").rect();
    let save = wide.get_by_role_and_label(Role::Button, "Save").rect();
    let create = wide.get_by_label("Create a token \u{2197}").rect();
    assert!(
        (test.center().y - save.center().y).abs() < 2.0,
        "Jira footer buttons wrapped: test={test:?} save={save:?}"
    );
    let link_gap = create.top() - test.bottom();
    assert!(
        test.right() <= save.left()
            && (create.left() - test.left()).abs() <= 1.0
            && (0.0..=theme::SECTION_GAP).contains(&link_gap),
        "Jira link misaligned or gapped: test={test:?} save={save:?} create={create:?}"
    );

    let narrow_w = 180.0;
    let mut narrow_settings = SettingsState::default();
    narrow_settings.accounts = Some(accounts_world());
    let mut narrow_jira = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(narrow_w, 600.0))
        .build_ui_state(
            |ui, settings: &mut SettingsState| {
                let mut asks = Vec::new();
                JiraSection { settings }.ui(ui, &mut asks);
            },
            narrow_settings,
        );
    narrow_jira.run_steps(2);
    for input in narrow_jira.query_all_by_role(Role::TextInput) {
        assert!(
            input.rect().right() <= narrow_w + 1.0,
            "narrow Jira text input overflowed: {:?}",
            input.rect()
        );
    }
    for input in narrow_jira.query_all_by_role(Role::PasswordInput) {
        assert!(
            input.rect().right() <= narrow_w + 1.0,
            "narrow Jira token input overflowed: {:?}",
            input.rect()
        );
    }

    let mut narrow_token = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(narrow_w, 260.0))
        .build_ui_state(
            |ui, tokens: &mut GithubTokens| {
                let _ = TokenRow {
                    host: "github.com",
                    page: "",
                    place: TokenPlace::None,
                    main: true,
                    tokens,
                }
                .ui(ui);
            },
            GithubTokens::default(),
        );
    narrow_token.run_steps(2);
    for input in narrow_token.query_all_by_role(Role::PasswordInput) {
        assert!(
            input.rect().right() <= narrow_w + 1.0,
            "narrow GitHub token input overflowed: {:?}",
            input.rect()
        );
    }

    let mut repos_state = ReposState::default();
    let answer: ReposAnswer = serde_json::from_str(REPOS_WORLD).expect("valid repos world fixture");
    repos_state.feed.answer = Some(Arc::new(answer));
    repos_state.preset.open(PresetEditor {
        heading: "New preset".into(),
        ..PresetEditor::default()
    });
    let mut narrow_preset = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(narrow_w, 600.0))
        .build_ui_state(
            |ui, state: &mut ReposState| {
                let mut asks = Vec::new();
                PresetsSection { state }.presets(ui, &mut asks);
            },
            repos_state,
        );
    narrow_preset.run_steps(2);
    for role in [Role::TextInput, Role::MultilineTextInput] {
        for input in narrow_preset.query_all_by_role(role) {
            assert!(
                input.rect().right() <= narrow_w + 1.0,
                "narrow preset input overflowed: {:?}",
                input.rect()
            );
        }
    }
}

#[test]
fn rules_builtin_bar_uses_switch_state_order_aligns_and_new_fits_long_repo() {
    let mut answer: ReposAnswer =
        serde_json::from_str(REPOS_WORLD).expect("valid repos world fixture");
    let long_repo = "payments-checkout-api";
    answer.rules.repos.push(long_repo.into());
    answer.rules.fixed.repos = vec![
        FixedLine {
            name: long_repo.into(),
            level: "Full review".into(),
            source: "Auto review on \u{b7} Settings \u{203a} Repos".into(),
            ..FixedLine::default()
        },
        FixedLine {
            name: "quiet-repo".into(),
            level: "Comments only".into(),
            source: "Auto review off \u{b7} Settings \u{203a} Repos".into(),
            ..FixedLine::default()
        },
    ];
    let mut repos_state = ReposState::default();
    repos_state.feed.answer = Some(Arc::new(answer));
    repos_state.new_rule = Some(RuleDraft {
        repo: long_repo.into(),
        ..RuleDraft::default()
    });
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(1100.0, 900.0))
        .build_ui_state(
            |ui, state: &mut ReposState| {
                let mut asks = Vec::new();
                RulesSection { state }.rules(ui, &mut asks);
            },
            repos_state,
        );
    harness.run_steps(3);

    let full_label = painted(&harness)
        .into_iter()
        .find(|p| p.words == long_repo && p.font == theme::semibold(theme::BODY))
        .expect("builtin Full review repo label");
    let quiet_label = find(&harness, "quiet-repo");
    let bars: Vec<_> = filled(&harness)
        .into_iter()
        .filter(|r| (r.rect.width() - theme::TABLE_ROW_BAR).abs() < 0.5)
        .collect();
    let bar_for = |y: f32| {
        bars.iter()
            .find(|bar| bar.rect.y_range().contains(y))
            .unwrap_or_else(|| panic!("no row bar at y={y}"))
            .fill
    };
    assert_eq!(
        bar_for(full_label.rect.center().y),
        theme::SPRING_NIGHT.blue_mark
    );
    assert_eq!(
        bar_for(quiet_label.rect.center().y),
        theme::SPRING_NIGHT.faint
    );

    let order_head = find(&harness, "Order");
    let up = harness
        .query_all_by_label("Up")
        .next()
        .expect("Up order button")
        .rect();
    assert!(
        (order_head.ink_left - up.left()).abs() <= 2.0,
        "Order header {} not aligned with Up button {}",
        order_head.ink_left,
        up.left()
    );

    let draft_repo = harness
        .get_by_role_and_label(Role::ComboBox, "Repo of the new rule")
        .rect();
    let draft_text = painted(&harness)
        .into_iter()
        .find(|p| p.words == long_repo && draft_repo.contains(p.rect.center()))
        .expect("draft repo picker text");
    assert!(!draft_text.cut, "long watched repo clipped in draft row");
}

#[test]
fn errors_health_band_spans_full_width_and_fold_bodies_indent() {
    let mut state = ErrorsState::default();
    state.resolved_open = true;
    state.health_open = Some(true);
    state.details.insert("e1".into());
    state.set_answer(Some(ErrorsAnswer {
        summary: Summary {
            open: 1,
            worst: Some("error".into()),
        },
        errors: vec![
            ErrorRow {
                id: "e1".into(),
                source: "reviews".into(),
                severity: "error".into(),
                message: "Open review failure".into(),
                times: "14:40".into(),
                text: "open detail trace".into(),
                ..ErrorRow::default()
            },
            ErrorRow {
                id: "e2".into(),
                resolved: true,
                source: "reviews".into(),
                severity: "warning".into(),
                message: "Resolved warning row".into(),
                times: "14:10".into(),
                text: "resolved detail".into(),
                ..ErrorRow::default()
            },
        ],
    }));
    state.health.answer = Some(Health {
        at: "2026-11-23T14:41:00Z".into(),
        when: "14:41".into(),
        checks: vec![Check {
            id: "gh".into(),
            level: "amber".into(),
            name: "GitHub token".into(),
            text: "expires soon".into(),
            ..Check::default()
        }],
        changed: None,
    });
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(640.0, 640.0))
        .build_ui_state(
            |ui, state: &mut ErrorsState| {
                let _ = ErrorsPane { state }.ui(ui);
            },
            state,
        );
    harness.run_steps(3);

    let health_label = find(&harness, "Health");
    let check_again = find(&harness, "Check again");
    let health_band = frame_around(&harness, &health_label);
    assert!(
        health_band.rect.contains_rect(check_again.rect),
        "Health band {:?} must cover Check again {:?}",
        health_band.rect,
        check_again.rect
    );

    let expected_left = health_band.rect.left() + f32::from(theme::HEAD_TEXT_MARGIN);
    let check_name = find(&harness, "GitHub token");
    let detail_text = find(&harness, "open detail trace");
    let resolved_msg = find(&harness, "Resolved warning row");
    assert!(
        check_name.rect.left() >= expected_left - 1.0,
        "Health body not indented: {} < {expected_left}",
        check_name.rect.left()
    );
    assert!(
        detail_text.rect.left() >= expected_left - 1.0,
        "Details body not indented: {} < {expected_left}",
        detail_text.rect.left()
    );
    assert!(
        resolved_msg.rect.left() >= expected_left - 1.0,
        "Resolved body not indented: {} < {expected_left}",
        resolved_msg.rect.left()
    );
    let details_band = frame_around(&harness, &find(&harness, "Details"));
    let resolved_band = frame_around(&harness, &find(&harness, "Resolved (1)"));
    assert!(
        has_chevron_line(&harness, health_band.rect.left(), check_name.rect),
        "Health fold missing vertical hairline under chevron"
    );
    assert!(
        has_chevron_line(&harness, details_band.rect.left(), detail_text.rect),
        "Details fold missing vertical hairline under chevron"
    );
    assert!(
        has_chevron_line(&harness, resolved_band.rect.left(), resolved_msg.rect),
        "Resolved fold missing vertical hairline under chevron"
    );
}

#[test]
fn settings_folds_indent_bodies_after_chevron_with_line() {
    let fields = Fields {
        sections: BTreeMap::from([(
            "claude".to_string(),
            vec![
                FieldSetting {
                    name: "Full review".into(),
                    fold: "Model per kind".into(),
                    parts: vec![FieldPart {
                        key: "auto_review.models.full.model".into(),
                        kind: FieldKind::Text,
                        value: "opus".into(),
                        live: true,
                        ..FieldPart::default()
                    }],
                    ..FieldSetting::default()
                },
                FieldSetting {
                    name: "Outside the hours".into(),
                    advanced: true,
                    parts: vec![FieldPart {
                        key: "work_hours.outside".into(),
                        kind: FieldKind::Switch,
                        value: "false".into(),
                        live: true,
                        ..FieldPart::default()
                    }],
                    ..FieldSetting::default()
                },
            ],
        )]),
        ..Fields::default()
    };
    let mut settings = SettingsState::default();
    settings.fields.answer = Some(Arc::new(fields));
    let mut folds = Folds::default();
    folds.keep(&Folds::named("claude", "Model per kind"), true);
    folds.keep(&Folds::advanced("claude"), true);
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(640.0, 500.0))
        .build_ui_state(
            |ui, (settings, folds): &mut (SettingsState, Folds)| {
                let mut asks = Vec::new();
                FieldsSection {
                    settings,
                    folds,
                    key: "claude",
                }
                .ui(ui, &mut asks);
            },
            (settings, folds),
        );
    harness.run_steps(3);

    for (fold_title, body_label) in [
        ("Model per kind", "Full review"),
        ("Advanced", "Outside the hours"),
    ] {
        let title = find(&harness, fold_title);
        let band = frame_around(&harness, &title);
        let body = find(&harness, body_label);
        let expected_left = band.rect.left() + theme::HEAD_TEXT;
        assert!(
            body.rect.left() >= expected_left - 1.0,
            "{fold_title} body ({}) started under chevron instead of after it ({expected_left})",
            body.rect.left()
        );
        assert!(
            has_chevron_line(&harness, band.rect.left(), body.rect),
            "{fold_title} fold missing vertical hairline under chevron"
        );
    }

    let mut claude_state = ClaudeState::default();
    claude_state.feed.answer = Some(Arc::new(ClaudeAnswer {
        switches: vec![Switch {
            which: "review".into(),
            on: true,
            status: "On".into(),
            how: vec!["prw-pr-review".into()],
        }],
        ..ClaudeAnswer::default()
    }));
    let mut how_feed = Feed::default();
    how_feed.answer = Some(Arc::new(How {
        name: "prw-pr-review".into(),
        about: "Reviews PRs carefully.".into(),
        ..How::default()
    }));
    claude_state.how = Some(("prw-pr-review".into(), how_feed));
    let mut claude_folds = Folds::default();
    claude_folds.keep(&Folds::how("review"), true);
    claude_folds.keep(&Folds::never(), true);
    let mut claude_harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(640.0, 500.0))
        .build_ui_state(
            |ui, (state, folds): &mut (ClaudeState, Folds)| {
                let mut asks = Vec::new();
                let mut section = ClaudeSection { state, folds };
                section.switch(ui, "review", "Reviews", &mut asks);
                section.instructions(ui, &mut asks);
            },
            (claude_state, claude_folds),
        );
    claude_harness.run_steps(3);

    for (fold_title, body_prefix) in [
        ("How it works", "Reviews PRs carefully."),
        ("What these may never do", "Never, whatever these say:"),
    ] {
        let title = find(&claude_harness, fold_title);
        let band = frame_around(&claude_harness, &title);
        let body = starting(&claude_harness, body_prefix);
        let expected_left = band.rect.left() + theme::HEAD_TEXT;
        assert!(
            body.rect.left() >= expected_left - 1.0,
            "{fold_title} body ({}) started under chevron instead of after it ({expected_left})",
            body.rect.left()
        );
        assert!(
            has_chevron_line(&claude_harness, band.rect.left(), body.rect),
            "{fold_title} fold missing vertical hairline under chevron"
        );
    }
}

#[test]
fn logs_details_indent_and_show_older_aligns_with_log_text() {
    fix_clock();
    let mut answer = errors_world();
    answer.older = true;
    for line in &mut answer.lines {
        line.detail = Some("logs detail trace line".into());
    }
    let (prw, _) = Watching::new();
    let mut harness = window_sized(
        "polish-logs.json",
        prw.log_answers(LogName::Errors, vec![Ok(answer)]),
        egui::vec2(720.0, 620.0),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Logs);
    harness.state_mut().state.logs.picked = LogName::Errors;
    harness.run_steps(6);

    harness
        .get_all_by_label("Details")
        .next()
        .expect("Details fold")
        .click();
    harness.run_steps(3);
    let details_head = frame_around(&harness, &find(&harness, "Details"));
    let trace = find(&harness, "logs detail trace line");
    assert!(
        trace.rect.left() >= details_head.rect.left() + f32::from(theme::HEAD_TEXT_MARGIN) - 1.0,
        "Logs Details body not indented: {} vs {:?}",
        trace.rect.left(),
        details_head.rect
    );

    let show_older = find(&harness, "Show older");
    let expected_older = details_head.rect.left() + LogRow::text_left();
    assert!(
        (show_older.rect.left() - expected_older).abs() <= 2.0,
        "Show older at {} expected near {expected_older}",
        show_older.rect.left()
    );
}

#[test]
fn activity_models_indent_and_summary_pins_to_bottom() {
    fix_clock();
    let (prw, _) = Watching::new();
    let mut harness = window_sized(
        "polish-activity.json",
        prw.activity_answers(vec![Ok(activity_world())]),
        egui::vec2(720.0, 620.0),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Activity);
    harness.run_steps(6);

    harness.get_by_label("Models this week").click();
    harness.run_steps(3);
    let models_band = frame_around(&harness, &find(&harness, "Models this week"));
    let note = find(&harness, "Last 7 days, in plan units");
    let expected_left = models_band.rect.left() + f32::from(theme::HEAD_TEXT_MARGIN);
    assert!(
        (note.rect.left() - expected_left).abs() <= 2.0,
        "Models note at {} expected near {expected_left}",
        note.rect.left()
    );

    let foot = find(&harness, "120 actions · newest first");
    assert!(
        foot.rect.bottom() >= 540.0,
        "Activity summary should pin near pane bottom, got {:?}",
        foot.rect
    );
}

#[test]
fn recent_pane_applies_pane_pad_margin() {
    fix_clock();
    let (prw, _) = Watching::new();
    let mut harness = window_sized(
        "polish-recent.json",
        prw.recent_answers(vec![Ok(recent_world())]),
        egui::vec2(520.0, 480.0),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Recent);
    harness.run_steps(6);

    let first = starting(&harness, "api #215: new \u{2192} in_review (check)");
    let bg = filled(&harness)
        .into_iter()
        .filter(|shape| {
            shape.fill == theme::SPRING_NIGHT.bg && shape.rect.contains_rect(first.rect)
        })
        .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
        .expect("RecentPane background frame");
    let min_left = bg.rect.left() + f32::from(theme::PANE_PAD) + LogRow::text_left() - 2.0;
    assert!(
        first.rect.left() >= min_left,
        "RecentPane content missing PANE_PAD left inset: {:?} inside {:?}",
        first.rect,
        bg.rect
    );
}

#[test]
fn update_dialog_warning_has_amber_stroke_icon_and_spin_spinner() {
    for palette in [
        Scheme::default_for(true).palette,
        Scheme::default_for(false).palette,
    ] {
        let mut line = update_world();
        line.dialog.warnings = vec!["Local changes block update.".into()];
        let mut update = UpdateState::default();
        update.answer = Some(line);
        update.open();
        let (prw, _) = Watching::new();
        let prw = prw.holding_updates();
        let mut harness = prw_ui::kit_harness::builder(palette, common::setup)
            .with_size(egui::vec2(600.0, 520.0))
            .build_ui_state(
                move |ui, state: &mut UpdateState| {
                    UpdateDialog::show(ui.ctx(), state, &prw);
                },
                update,
            );
        harness.run_steps(3);

        let warning = find(&harness, "Local changes block update.");
        let box_rect = frame_around(&harness, &warning);
        assert_eq!(box_rect.stroke.color, palette.amber_mark);
        assert!(box_rect.stroke.width >= theme::KIT_STROKE);
        let has_icon = shapes(&harness.output().shapes).into_iter().any(|shape| {
            let bounds = match shape {
                Shape::Mesh(mesh) => mesh.calc_bounds(),
                Shape::Rect(rect) if rect.fill_texture_id() != egui::TextureId::default() => {
                    rect.rect
                }
                _ => return false,
            };
            box_rect.rect.contains_rect(bounds) && bounds.right() <= warning.rect.left() + 1.0
        });
        assert!(
            has_icon,
            "warning box should draw Icon::Warning left of text"
        );

        theme::set_reduced_motion(&harness.ctx, true);
        harness
            .get_by_role_and_label(Role::Button, "Update now")
            .click();
        harness.run_steps(3);
        harness.get_by_label("Installing the new version\u{2026}");
    }
}

#[test]
fn whats_new_renders_boxed_close_via_dialogfoot() {
    let news = WhatsNew {
        ok: true,
        entries: vec![Note {
            title: "v1.5.0 \u{b7} 2026-12-27".into(),
            ..Note::default()
        }],
        ..WhatsNew::default()
    };
    let (prw, _) = Watching::new();
    let state = (
        Some(WhatsNewState::after_update(news)),
        UpdateNews::default(),
    );
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(600.0, 480.0))
        .build_ui_state(
            move |ui, (open, news): &mut (Option<WhatsNewState>, UpdateNews)| {
                WhatsNewDialog::show(ui.ctx(), open, news, &prw);
            },
            state,
        );
    harness.run_steps(3);

    let close_text = find(&harness, "Close");
    let close_frame = frame_around(&harness, &close_text);
    assert_ne!(
        close_frame.fill,
        theme::SPRING_NIGHT.main_fill,
        "What's new Close button must be boxed, not green main_button"
    );
}

#[test]
fn sidebar_elided_repo_name_shows_tooltip_on_hover() {
    let long_name = "very-long-watched-repository-name-that-elides";
    let mut state = State::new();
    state.my_prs = Some(MyPrs {
        watched: vec![Watched {
            repo: format!("acme/{long_name}"),
            name: long_name.into(),
            ..Watched::default()
        }],
        ..MyPrs::default()
    });
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(500.0, 300.0))
        .build_ui_state(
            |ui, state: &mut State| {
                ui.allocate_ui(egui::vec2(210.0, 260.0), |ui| {
                    Sidebar { state }.ui(ui);
                });
            },
            state,
        );
    harness.run_steps(3);

    let row = harness
        .get_by_role_and_label(Role::Button, long_name)
        .rect();
    let elided = painted(&harness)
        .into_iter()
        .find(|p| row.contains(p.rect.center()) && p.cut)
        .expect("long repo name should elide in narrow sidebar");
    assert!(elided.cut);

    harness
        .get_by_role_and_label(Role::Button, long_name)
        .hover();
    harness.run_steps(6);
    assert_eq!(
        harness.get_all_by_label(long_name).count(),
        2,
        "hovering elided sidebar repo should show full name tooltip"
    );
}

#[test]
fn usage_tables_do_not_clip_columns_at_side_min() {
    let mut answer = usage_world();
    answer.sources.clear();
    answer.providers.agy = true;
    answer.agy_meters = vec![AgyMeter {
        group: "Gemini".into(),
        id: "g1".into(),
        name: "5-hour window".into(),
        remaining_percent: 82.0,
        ..AgyMeter::default()
    }];
    answer.kinds = vec![UsageKind {
        label: "Full review".into(),
        facts: "4 passes".into(),
        share: "42 %".into(),
    }];
    let (prw, _) = Watching::new();
    let mut harness = window_sized(
        "polish-usage-narrow.json",
        prw.usage_answers(vec![Ok(answer)]),
        egui::vec2(theme::SIDE_MIN + 120.0, 1600.0),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(6);

    for [first, second] in [["Antigravity pool", "Window"], ["Session", "Passes"]] {
        let left = find(&harness, first).rect;
        let right = find(&harness, second).rect;
        assert!(
            left.right() <= right.left()
                && right.left() - left.left() >= theme::KIT_TABLE_COL - 1.0,
            "Usage table columns crushed at narrow width: {first}={left:?} {second}={right:?}"
        );
    }
}
