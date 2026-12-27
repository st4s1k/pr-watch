use crate::common::watching::{accounts_world, window_sized, Watching, CLAUDE_WORLD, REPOS_WORLD};
use crate::common::Told;
use eframe::egui::{self, pos2, vec2, Color32, PointerButton, Rect, Role, Shape};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_ui::themes::{Mode, Scheme};
use prw_window::app::App;
use prw_window::appearance::Appearance;
use prw_window::settings::{ReposTab, Section};
use serde_json::{json, Value};

fn done(body: Value) -> Told {
    Told { ok: true, body }
}

fn set_scheme(harness: &mut Harness<'static, App>, scheme: &Scheme) {
    let look = Appearance {
        mode: if scheme.dark { Mode::Dark } else { Mode::Light },
        dark: scheme.id.into(),
        light: scheme.id.into(),
        ..Appearance::default()
    };
    harness.state_mut().keep_look(look);
    theme::install(&harness.ctx, scheme.palette);
    harness.run_steps(4);
}

struct TextRun {
    words: String,
    rect: Rect,
    size: f32,
    rows: usize,
}

fn texts(harness: &Harness<'static, App>) -> Vec<TextRun> {
    fn walk(shape: &Shape, found: &mut Vec<TextRun>) {
        match shape {
            Shape::Vec(list) => list.iter().for_each(|one| walk(one, found)),
            Shape::Text(text) => {
                let size = text
                    .galley
                    .job
                    .sections
                    .first()
                    .map_or(0.0, |s| s.format.font_id.size);
                found.push(TextRun {
                    words: text.galley.text().to_string(),
                    rect: Rect::from_min_size(text.pos, text.galley.size()),
                    size,
                    rows: text.galley.rows.len(),
                });
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, &mut found);
    }
    found
}

fn rects(harness: &Harness<'static, App>) -> Vec<egui::epaint::RectShape> {
    fn walk(shape: &Shape, found: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            Shape::Vec(list) => list.iter().for_each(|one| walk(one, found)),
            Shape::Rect(rect) => found.push(rect.clone()),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, &mut found);
    }
    found
}

fn open_settings(
    name: &str,
    section: Section,
    size: egui::Vec2,
    prw: Watching,
    scheme: &Scheme,
) -> Harness<'static, App> {
    let mut harness = window_sized(name, prw, size);
    set_scheme(&mut harness, scheme);
    harness.state_mut().open_setting(section);
    harness.run_steps(6);
    harness
}

#[test]
fn accounts_title_is_larger_than_heads_and_heads_larger_than_token() {
    let schemes = [Scheme::default_for(false), Scheme::default_for(true)];
    for width in [800.0, 1100.0] {
        for scheme in schemes {
            let prw = Watching::new().0.with_accounts(accounts_world());
            let harness = open_settings(
                &format!("accounts-sizes-{width}-{}", scheme.id),
                Section::Accounts,
                vec2(width, 1200.0),
                prw,
                scheme,
            );
            let all = texts(&harness);
            let github = all
                .iter()
                .find(|t| t.words == "GitHub")
                .expect("GitHub heading");
            let accounts = all
                .iter()
                .filter(|t| t.words == "Accounts")
                .max_by(|a, b| a.rect.left().total_cmp(&b.rect.left()))
                .expect("Accounts page title");
            let token = all
                .iter()
                .find(|t| t.words == "Token")
                .expect("Token field label");
            assert!(
                accounts.size > github.size,
                "{} @ {width}: Accounts ({}) must be larger than GitHub ({})",
                scheme.name,
                accounts.size,
                github.size
            );
            assert!(
                github.size > token.size,
                "{} @ {width}: GitHub ({}) must be larger than Token ({})",
                scheme.name,
                github.size,
                token.size
            );
            #[cfg(feature = "plus")]
            {
                let jira = all
                    .iter()
                    .find(|t| t.words == "Jira")
                    .expect("Jira heading");
                assert!(
                    accounts.size > jira.size,
                    "{} @ {width}: Accounts ({}) must be larger than Jira ({})",
                    scheme.name,
                    accounts.size,
                    jira.size
                );
                assert!(
                    jira.size > token.size,
                    "{} @ {width}: Jira ({}) must be larger than Token ({})",
                    scheme.name,
                    jira.size,
                    token.size
                );
            }
        }
    }
}

#[test]
fn ai_provider_fold_is_not_larger_than_your_instructions_in_light_theme() {
    let claude: Value = serde_json::from_str(CLAUDE_WORLD).unwrap();
    let prw = Watching::new()
        .0
        .with_accounts(accounts_world())
        .tool_read_answers("/api/settings/ai-provider", vec![done(claude)]);
    let harness = open_settings(
        "ai-provider-fold-size-light.json",
        Section::Claude,
        vec2(1100.0, 1400.0),
        prw,
        Scheme::default_for(false),
    );
    let all = texts(&harness);
    let instructions = all
        .iter()
        .find(|t| t.words == "Your instructions")
        .expect("Your instructions");
    let never = all
        .iter()
        .find(|t| t.words == "What these may never do")
        .expect("What these may never do");
    assert!(
        never.size <= instructions.size,
        "What these may never do ({}) must not be larger than Your instructions ({})",
        never.size,
        instructions.size
    );
}

#[test]
fn chosen_section_fills_list_without_border_and_right_end_click_opens_general() {
    for scheme in [Scheme::default_for(true), Scheme::default_for(false)] {
        let prw = Watching::new().0.with_accounts(accounts_world());
        let mut harness = open_settings(
            &format!("chosen-section-{}.json", scheme.id),
            Section::Accounts,
            vec2(1100.0, 900.0),
            prw,
            scheme,
        );
        let p = scheme.palette;
        let all = texts(&harness);
        let accounts_in_list = all
            .iter()
            .filter(|t| t.words == "Accounts")
            .min_by(|a, b| a.rect.left().total_cmp(&b.rect.left()))
            .expect("Accounts in section list");
        let general_in_list = all
            .iter()
            .filter(|t| t.words == "General")
            .min_by(|a, b| a.rect.left().total_cmp(&b.rect.left()))
            .expect("General in section list");
        let chosen_rect = rects(&harness)
            .into_iter()
            .find(|r| r.fill == p.selected && r.rect.contains(accounts_in_list.rect.center()))
            .unwrap_or_else(|| panic!("{}: chosen section fill not found", scheme.name));
        assert!(
            chosen_rect.rect.width() > accounts_in_list.rect.width() + 40.0,
            "{}: chosen fill ({}) must fill list, not just the word ({})",
            scheme.name,
            chosen_rect.rect.width(),
            accounts_in_list.rect.width()
        );
        assert!(
            chosen_rect.stroke.width == 0.0 || chosen_rect.stroke.color == Color32::TRANSPARENT,
            "{}: chosen fill must have no border, got {:?}",
            scheme.name,
            chosen_rect.stroke
        );
        let right_end = pos2(
            chosen_rect.rect.right() - 6.0,
            general_in_list.rect.center().y,
        );
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(right_end));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: right_end,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(2);
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: right_end,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(4);
        assert_eq!(
            harness.state().state.settings.section,
            Section::General,
            "{}: clicking right end of General's line must open General",
            scheme.name
        );
    }
}

#[test]
fn rules_tab_draws_rules_once_and_puts_info_mark_on_help_line() {
    let repos: Value = serde_json::from_str(REPOS_WORLD).unwrap();
    let prw = Watching::new()
        .0
        .with_accounts(accounts_world())
        .tool_read_answers("/api/settings/repos", vec![done(repos)]);
    let mut harness = open_settings(
        "rules-tab-heading.json",
        Section::ReposRules,
        vec2(1100.0, 900.0),
        prw,
        Scheme::default_for(false),
    );
    harness.state_mut().state.settings.repos_tab = ReposTab::Rules;
    harness.run_steps(4);
    let all = texts(&harness);
    let rules_count = all.iter().filter(|t| t.words == "Rules").count();
    assert_eq!(rules_count, 1, "Rules must be drawn once in the page");
    let help = all
        .iter()
        .find(|t| t.words.starts_with("Override review level"))
        .expect("Rules help text");
    let info = harness
        .get_by_role_and_label(Role::Button, "More about Rules")
        .rect();
    assert!(
        (info.center().y - help.rect.center().y).abs() <= 4.0,
        "info mark ({:?}) must stand on the help line ({:?})",
        info,
        help.rect
    );
}

#[test]
fn undo_dialog_shows_only_these_change_as_its_own_single_line_label() {
    let undo = json!({
        "mark": "0123456789abcdef",
        "at": "Mon 23 Nov 12:00",
        "by": "Settings",
        "broken": "",
        "rows": [{
            "section": "Checking",
            "label": "Check PRs every",
            "key": "check_interval",
            "what": "5 min → 1 min"
        }]
    });
    let prw = Watching::new()
        .0
        .with_accounts(accounts_world())
        .tool_read_answers("/api/settings/undo", vec![done(undo)]);
    let mut harness = open_settings(
        "undo-only-these-change.json",
        Section::General,
        vec2(1100.0, 900.0),
        prw,
        Scheme::default_for(true),
    );
    harness.get_by_label("Undo last save").scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label("Undo last save").click();
    harness.run_steps(4);
    harness.get_by_label("Only these change:");
    let label = texts(&harness)
        .into_iter()
        .find(|t| t.words == "Only these change:")
        .expect("Only these change: painted text");
    assert_eq!(
        label.rows, 1,
        "Only these change: must be on one line, got {} rows",
        label.rows
    );
}
