use crate::common;

use common::watching::{usage_world, window_on, Watching};
use eframe::egui::vec2;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::cmds::usage::figures::Figures;
use prw_dev::reader::gaterule::Gate;
use prw_dev::reader::usage::{PaceLine, Usage};
use prw_dev::usage::UsageCard;
use prw_dev::Board;
use prw_ui::theme::Tone;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::usageline::{UsageFit, UsageLine};
use serde_json::json;

fn sample_usage(week: f64, calendar: f64) -> Usage {
    Usage {
        line: Ok(Figures {
            window: Some(15.0),
            week,
            week_resets: "Mon 14 14:00".into(),
            calendar: Some(calendar),
            ..Figures::default()
        }),
        gate: Gate::default(),
        pace_line: Some(PaceLine {
            from: "2026-12-07T14:00:00".into(),
            to: "2026-12-14T14:00:00".into(),
            now: "2026-12-09T08:00:00".into(),
        }),
        ..Usage::default()
    }
}

fn board_with_subscription(usage: &Usage, sub_on: bool) -> serde_json::Value {
    use prw_dev::reader::settings::Settings;
    use prw_dev::reader::sources::{Pool, Step, Way};
    use prw_dev::session::masters::Masters;
    let order = if sub_on {
        vec![Step::Subscription]
    } else {
        vec![
            Step::Agy(Pool::Claude, Way::Subscription),
            Step::Subscription,
        ]
    };
    let mut settings = Settings {
        on: Masters::two(sub_on, !sub_on),
        ..Settings::default()
    };
    settings.orders.plan.clone_from(&order);
    settings.orders.build = order;
    json!({
        "settings": settings,
        "usage": usage
    })
}

fn open_window(name: &str, size: eframe::egui::Vec2) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window_on(std::env::temp_dir().join(name), prw, size);
    harness.state_mut().frame.set_dev_tools(true);
    harness
}

#[test]
fn line_text_and_fit_cover_all_three_widths_and_hide_when_out_of_room() {
    let line = UsageLine::from_usage(&sample_usage(64.0, 64.0)).expect("usage line");
    assert_eq!(
        line.text(UsageFit::Full),
        "fable 15 % \u{b7} week 64 % \u{b7} 36 % left for 5d 6h"
    );
    assert_eq!(
        line.text(UsageFit::NoFable),
        "week 64 % \u{b7} 36 % left for 5d 6h"
    );
    assert_eq!(line.text(UsageFit::WeekOnly), "week 64 %");
    assert_eq!(line.text(UsageFit::None), "");

    let measure = |s: &str| f32::from(u16::try_from(s.chars().count()).unwrap_or(u16::MAX)) * 6.0;
    let full_w = measure(&line.text(UsageFit::Full));
    let no_fable_w = measure(&line.text(UsageFit::NoFable));
    let week_w = measure(&line.text(UsageFit::WeekOnly));

    assert_eq!(line.fit_with(full_w, measure), UsageFit::Full);
    assert_eq!(line.fit_with(full_w - 1.0, measure), UsageFit::NoFable);
    assert_eq!(line.fit_with(no_fable_w - 1.0, measure), UsageFit::WeekOnly);
    assert_eq!(line.fit_with(week_w - 1.0, measure), UsageFit::None);
    assert_eq!(line.fit_with(0.0, measure), UsageFit::None);
}

#[test]
fn tail_is_red_exactly_when_usage_card_pace_is_tight() {
    let ok_usage = sample_usage(64.0, 64.0);
    assert_ne!(UsageCard::tone(&ok_usage), Tone::Red);
    let ok_line = UsageLine::from_usage(&ok_usage).expect("ok line");
    assert!(!ok_line.tight);

    let tight_usage = sample_usage(88.0, 50.0);
    assert_eq!(UsageCard::tone(&tight_usage), Tone::Red);
    let tight_line = UsageLine::from_usage(&tight_usage).expect("tight line");
    assert!(tight_line.tight);
}

#[test]
fn line_is_absent_when_source_is_not_claude_subscription_or_read_is_off() {
    let mut harness = open_window("usage-line-absent.json", vec2(1280.0, 720.0));
    let usage = sample_usage(64.0, 64.0);

    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(Board::new(board_with_subscription(&usage, false)));
    harness.run_steps(4);
    assert!(harness.query_by_label_contains("week 64 %").is_none());

    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(Board::new(board_with_subscription(&usage, true)));
    let mut off = usage_world();
    off.read = false;
    harness.state_mut().state.usage.set_answer(Some(off));
    harness.run_steps(4);
    assert!(harness.query_by_label_contains("week 64 %").is_none());

    let mut on = usage_world();
    on.read = true;
    harness.state_mut().state.usage.set_answer(Some(on));
    harness.run_steps(4);
    assert!(harness.query_by_label_contains("week 64 %").is_some());
}

#[test]
fn narrow_bar_keeps_error_words_whole_shrinks_line_and_press_opens_usage() {
    let mut harness = open_window("usage-line-narrow.json", vec2(600.0, 720.0));
    harness.state_mut().state.queue.set_answer(None);
    let usage = sample_usage(64.0, 64.0);
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(Board::new(board_with_subscription(&usage, true)));
    let err = "Merge refused: the branch is behind main";
    harness
        .state_mut()
        .said
        .failed(prw_window::said::Press::Check, err.into());
    harness.run_steps(4);

    harness.get_by_label(err);
    let line_node = harness
        .query_by_label_contains("week 64 %")
        .expect("usage line visible");
    assert!(
        !line_node
            .accesskit_node()
            .label()
            .unwrap_or_default()
            .contains("fable"),
        "narrow bar drops fable before cutting error words"
    );

    line_node.click();
    harness.run_steps(4);
    assert!(harness.state().on_screen(Pane::Usage));
}

#[test]
fn status_bar_usage_line_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let dir = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&dir).unwrap();

    for (tone, dark) in [("dark", true), ("light", false)] {
        let mut harness = open_window(
            &format!("status-bar-usage-line-{tone}.json"),
            vec2(1280.0, 720.0),
        );
        let usage = sample_usage(64.0, 64.0);
        harness
            .state_mut()
            .state
            .dev_panes
            .set_board(Board::new(board_with_subscription(&usage, true)));
        let look = prw_window::appearance::Appearance {
            mode: if dark {
                prw_ui::themes::Mode::Dark
            } else {
                prw_ui::themes::Mode::Light
            },
            ..prw_window::appearance::Appearance::default()
        };
        harness.state_mut().keep_look(look.clone());
        prw_ui::theme::install(&harness.ctx, look.shown(None).palette);
        harness.run_steps(4);
        let full = harness.render().expect("render status bar usage line");
        let strip = full.height().min(96);
        image::imageops::crop_imm(&full, 0, full.height() - strip, full.width(), strip)
            .to_image()
            .save(dir.join(format!("status-bar-usage-line-{tone}.png")))
            .unwrap();
    }
}
