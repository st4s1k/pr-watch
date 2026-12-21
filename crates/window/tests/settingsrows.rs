use crate::common;

use common::painted::{find, painted};
use common::watching::{accounts_world, fields_world, window_sized, Watching};
use common::words_ink_in;
use eframe::egui::{self, vec2, Key, Rect, Role, Shape, Vec2};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme;
use prw_window::accounts::{Accounts, GithubHost};
use prw_window::app::App;
use prw_window::fields::Fields;
use prw_window::folds::Folds;
use prw_window::settings::Section;

const WIDE: f32 = 1100.0;
const LEAST: f32 = 800.0;
const NARROW: f32 = 480.0;
const HEIGHT: f32 = 900.0;
const LEAST_PANE: f32 = 360.0;
const WHOLE_PAGE: f32 = 6000.0;

fn opened(name: &str, section: Section, width: f32, prw: Watching) -> Harness<'static, App> {
    opened_at(name, section, vec2(width, HEIGHT), prw)
}

fn opened_at(name: &str, section: Section, size: Vec2, prw: Watching) -> Harness<'static, App> {
    let mut harness = window_sized(name, prw, size);
    harness.state_mut().open_setting(section);
    if let Some(key) = section.table_key() {
        harness
            .state_mut()
            .state
            .folds
            .keep(&Folds::advanced(key), true);
    }
    harness.run_steps(6);
    harness
}

fn section(name: &str, section: Section, width: f32) -> Harness<'static, App> {
    let prw = Watching::new().0.with_accounts(accounts_world());
    opened(name, section, width, prw)
}

fn whole_page(name: &str, section: Section, width: f32) -> Harness<'static, App> {
    whole_page_of(name, section, width, accounts_world())
}

fn whole_page_of(
    name: &str,
    section: Section,
    width: f32,
    accounts: Accounts,
) -> Harness<'static, App> {
    let prw = Watching::new().0.with_accounts(accounts);
    opened_at(name, section, vec2(width, WHOLE_PAGE), prw)
}

fn whole() -> Rect {
    Rect::from_min_size(egui::Pos2::ZERO, vec2(4000.0, 4000.0))
}

fn control(harness: &Harness<'static, App>, role: Role, name: &str) -> Rect {
    harness.get_by_role_and_label(role, name).rect()
}

fn label(harness: &Harness<'static, App>, name: &str) -> Rect {
    control(harness, Role::Label, name)
}

fn has(harness: &Harness<'static, App>, words: &str) -> bool {
    harness.query_all_by_label(words).next().is_some()
}

struct Drawn {
    rect: Rect,
    cut: bool,
    letters: f32,
    inks: Vec<egui::Color32>,
}

fn drawn(harness: &Harness<'static, App>, words: &str) -> Vec<Drawn> {
    fn walk(shape: &Shape, words: &str, found: &mut Vec<Drawn>) {
        match shape {
            Shape::Vec(list) => list.iter().for_each(|one| walk(one, words, found)),
            Shape::Text(text) if text.galley.text() == words => found.push(Drawn {
                rect: Rect::from_min_size(text.pos, text.galley.size()),
                cut: text.galley.elided,
                letters: text.galley.job.sections[0].format.font_id.size,
                inks: text
                    .galley
                    .job
                    .sections
                    .iter()
                    .map(|one| one.format.color)
                    .collect(),
            }),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, words, &mut found);
    }
    found
}

fn boxes(harness: &Harness<'static, App>, beside: Rect) -> Vec<Rect> {
    fn walk(shape: &Shape, beside: Rect, found: &mut Vec<Rect>) {
        match shape {
            Shape::Vec(list) => list.iter().for_each(|one| walk(one, beside, found)),
            Shape::Rect(one)
                if (10.0..=20.0).contains(&one.rect.width())
                    && (one.rect.width() - one.rect.height()).abs() < 0.5
                    && beside.expand(6.0).contains_rect(one.rect) =>
            {
                found.push(one.rect);
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, beside, &mut found);
    }
    found
}

fn painted_box(harness: &Harness<'static, App>, name: &str) -> Rect {
    let found = boxes(harness, control(harness, Role::CheckBox, name));
    *found.first().expect("the box of the switch is painted")
}

fn assert_beside(harness: &Harness<'static, App>, role: Role, name: &str, width: f32) {
    let (name_at, control_at) = (label(harness, name), control(harness, role, name));
    assert!(
        (name_at.center().y - control_at.center().y).abs() <= 1.0,
        "{name} at {width}: its name {name_at:?} and its control {control_at:?} are on two lines"
    );
}

#[test]
fn a_control_stands_on_the_line_of_its_name_whatever_the_help_wraps_to() {
    for width in [WIDE, NARROW] {
        let general = section("rows-general.json", Section::General, width);
        for (role, name) in [
            (Role::CheckBox, "Reduce animations"),
            (Role::ComboBox, "Check PRs every"),
            (Role::CheckBox, "Notifications"),
        ] {
            assert_beside(&general, role, name, width);
        }
        if width > NARROW {
            assert_beside(&general, Role::ComboBox, "Dark theme", width);
        }
    }
    for width in [WIDE, 500.0] {
        let accounts = section("rows-accounts.json", Section::Accounts, width);
        assert_beside(&accounts, Role::PasswordInput, "Token", width);
        #[cfg(feature = "plus")]
        for name in ["Site", "Work email"] {
            assert_beside(&accounts, Role::TextInput, name, width);
        }
    }
}

#[test]
fn the_info_mark_stands_beside_its_name_in_a_narrow_window() {
    let reviews = section("rows-marks.json", Section::Reviews, NARROW);
    for name in ["What a review may do", "Goes first after waiting"] {
        let mark = control(&reviews, Role::Image, &format!("More about {name}"));
        let name_at = label(&reviews, name);
        assert!(
            (mark.center().y - name_at.center().y).abs() <= 1.0,
            "{name} is at {name_at:?}, its mark at {mark:?}"
        );
    }
}

#[test]
fn a_checkbox_at_the_right_edge_takes_a_click_while_the_page_scrolls() {
    const SHOWN: &str = "Show What's new";
    let (prw, seen) = Watching::new();
    let mut general = opened("rows-click.json", Section::General, WIDE, prw);
    general
        .get_by_role_and_label(Role::CheckBox, SHOWN)
        .scroll_to_me();
    general.run_steps(4);
    general.get_by_role_and_label(Role::CheckBox, SHOWN).click();
    general.run_steps(4);
    let saved = seen.lock().unwrap().settings.clone();
    assert_eq!(saved.len(), 1, "one click, one save: {saved:?}");
    assert_eq!(saved[0].0, "update_show_whats_new");
}

#[test]
fn a_checkbox_under_its_name_starts_where_the_name_starts() {
    let mut narrow = section("rows-edges-narrow.json", Section::General, LEAST_PANE);
    narrow
        .get_by_role_and_label(Role::CheckBox, "Working hours")
        .scroll_to_me();
    narrow.run_steps(8);
    let name = label(&narrow, "Working hours");
    let tick = painted_box(&narrow, "Working hours");
    assert!(tick.top() >= name.bottom(), "the box stands under its name");
    assert!(
        (tick.left() - name.left()).abs() <= 1.0,
        "the box starts at {}, its name at {}",
        tick.left(),
        name.left()
    );
}

#[test]
fn a_dropdown_under_its_name_starts_its_word_where_the_name_starts() {
    let narrow = section("rows-word-narrow.json", Section::General, LEAST_PANE);
    let (name, word) = (find(&narrow, "Dark theme"), find(&narrow, "Spring Night"));
    assert!(word.rect.top() >= name.rect.bottom(), "it stands under");
    assert!(
        (word.ink_left - name.ink_left).abs() <= 1.0,
        "the word starts at {}, the name at {}",
        word.ink_left,
        name.ink_left
    );
}

#[test]
fn check_for_updates_stands_as_far_from_the_last_setting_as_two_settings_do() {
    let mut general = section("rows-updates.json", Section::General, WIDE);
    general.get_by_label("Undo last save").scroll_to_me();
    general.run_steps(4);
    let between = label(&general, "Update from branch").top()
        - label(&general, "How many days of packed logs to keep.").bottom();
    let after = general.get_by_label("Check for updates").rect().top()
        - label(&general, "Install releases from a git branch.").bottom();
    assert!(
        after >= between - 4.0,
        "{after} px under the last setting, {between} px between two settings"
    );
}

#[test]
fn every_section_starts_as_far_under_its_line_of_help() {
    let gap = |file: &str, at: Section| {
        let harness = section(file, at, WIDE);
        let help = label(&harness, at.about());
        let below = harness
            .query_all_by_role(Role::Label)
            .map(|node| node.rect())
            .filter(|row| row.left() >= help.left() && row.top() > help.bottom())
            .map(|row| row.top())
            .fold(f32::INFINITY, f32::min);
        below - help.bottom()
    };
    let general = gap("rows-top-general.json", Section::General);
    let reviews = gap("rows-top-reviews.json", Section::Reviews);
    assert!(
        (general - reviews).abs() <= 1.0,
        "General starts {general} px under its help, Reviews {reviews} px"
    );
}

#[test]
fn an_empty_limit_shows_its_whole_hint() {
    let reviews = section("rows-hint.json", Section::Reviews, WIDE);
    let hints = drawn(&reviews, "no limit");
    assert!(!hints.is_empty(), "the empty limit shows its hint");
    assert!(hints.iter().all(|hint| !hint.cut), "the hint is cut");
}

#[test]
fn a_refused_value_is_red_until_it_is_typed_again() {
    const KEY: &str = "auto_review.max_lines";
    let mut reviews = section("rows-refused.json", Section::Reviews, WIDE);
    let settings = &mut reviews.state_mut().state.settings;
    settings.drafts.insert(KEY.into(), "many".into());
    settings
        .refusals
        .insert(KEY.into(), "a whole number".into());
    reviews.run_steps(3);
    let red = theme::tokens(&reviews.ctx).red;
    assert_eq!(words_ink_in(&reviews, "many", whole()), Some(red));

    let field = reviews.get_by_role_and_label(Role::TextInput, "Auto review up to (lines)");
    field.click();
    reviews.run_steps(2);
    reviews.key_press(Key::End);
    reviews.key_press(Key::Backspace);
    reviews.run_steps(3);
    let ink = words_ink_in(&reviews, "man", whole());
    assert!(ink.is_some() && ink != Some(red), "typed again: {ink:?}");
}

#[cfg(feature = "plus")]
#[test]
fn the_jira_moves_fold_says_its_name_once_and_its_heads_stand_over_their_words() {
    let mut tickets = section("rows-moves.json", Section::Tickets, WIDE);
    let fold = Folds::named("tickets", "Jira moves");
    tickets.state_mut().state.folds.keep(&fold, true);
    tickets.run_steps(6);
    assert!(has(&tickets, "Jira moves · 5 steps"));
    assert!(!has(&tickets, "Jira moves"), "the fold already says it");
    for (head, words) in [("Status", "In Progress"), ("How", "By itself")] {
        let words_at = drawn(&tickets, words)[0].rect;
        let heads = drawn(&tickets, head);
        let head_at = heads
            .iter()
            .map(|one| one.rect)
            .find(|rect| (0.0..=30.0).contains(&(words_at.top() - rect.top())))
            .expect("a head right over the first row");
        assert!(
            (head_at.left() - words_at.left()).abs() <= 1.0,
            "{head} starts at {}, {words} at {}",
            head_at.left(),
            words_at.left()
        );
    }
}

#[test]
fn a_shortcuts_name_is_whole_where_the_row_has_room() {
    for width in [1600.0, WIDE, 700.0, NARROW] {
        let shortcuts = section("rows-keys.json", Section::Shortcuts, width);
        let names = drawn(&shortcuts, "Search PRs and tickets");
        assert_eq!(names.len(), 1);
        assert!(!names[0].cut, "the name is cut at {width}");
    }
}

fn names_of(harness: &Harness<'static, App>, start: &str) -> Vec<String> {
    harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .filter(|name| name.starts_with(start))
        .collect()
}

fn searched(name: &str, find: &str) -> Harness<'static, App> {
    let nothing: Fields =
        serde_json::from_str(r#"{"sections": {}}"#).expect("an answer with no setting");
    let (prw, _) = Watching::new();
    let prw = prw.field_answers(vec![Ok(fields_world()), Ok(nothing)]);
    let mut harness = opened(name, Section::General, WIDE, prw);
    harness.get_by_label("Search settings").click();
    harness.run_steps(2);
    harness.get_by_label("Search settings").type_text(find);
    harness.run_steps(6);
    harness
}

#[test]
fn a_search_finds_the_appearance_rows_it_names_and_counts_them() {
    let theme = searched("rows-find-theme.json", "theme");
    assert!(has(&theme, "Dark theme") && has(&theme, "Light theme"));
    assert!(!has(&theme, "Reduce animations"));
    assert!(!has(&theme, "No setting here matches “theme”."));
    assert_eq!(names_of(&theme, "General"), ["General · 2"]);

    let motion = searched("rows-find-motion.json", "animations");
    assert!(has(&motion, "Reduce animations"));
    assert!(!has(&motion, "Dark theme"));
    assert_eq!(names_of(&motion, "General"), ["General · 1"]);
}

#[test]
fn a_section_with_no_match_says_so_and_its_name_stays_readable() {
    let none = searched("rows-find-none.json", "zebra");
    assert!(has(&none, "No setting here matches “zebra”."));
    let t = theme::tokens(&none.ctx);
    let ink = words_ink_in(&none, "Reviews · 0", whole()).expect("the section with no match");
    assert!(
        theme::contrast(ink, t.side) >= 4.5,
        "Reviews · 0 at {}",
        theme::contrast(ink, t.side)
    );
}

#[test]
fn the_undo_dialog_writes_each_change_as_one_sentence_and_a_key_you_can_read() {
    const CHANGE: &str = "Checking · Check PRs every: 5 min → 1 min  check_interval";
    let mut general = section("rows-undo.json", Section::General, WIDE);
    general.get_by_label("Undo last save").scroll_to_me();
    general.run_steps(3);
    general.get_by_label("Undo last save").click();
    general.run_steps(5);
    assert!(has(&general, CHANGE));
    let t = theme::tokens(&general.ctx);
    for ink in drawn(&general, CHANGE).iter().flat_map(|one| &one.inks) {
        assert!(theme::contrast(*ink, t.panel) >= 4.5, "{ink:?}");
    }
}

#[test]
fn the_accounts_heads_are_larger_than_the_names_of_their_rows() {
    let accounts = section("rows-heads.json", Section::Accounts, WIDE);
    let head = drawn(&accounts, "GitHub")[0].letters;
    let row = drawn(&accounts, "Token")[0].letters;
    assert!(
        head > row,
        "the head is written at {head}, a row's name at {row}"
    );
}

fn helps(key: &str) -> Vec<String> {
    fields_world()
        .section(key)
        .iter()
        .filter(|setting| !setting.parts.iter().any(|part| part.kind.is_tool()))
        .filter(|setting| setting.fold.is_empty() && !setting.help.is_empty())
        .map(|setting| setting.help.clone())
        .collect()
}

#[test]
fn a_rows_help_uses_the_whole_width_of_the_page() {
    const HOURS: &str = "Pause reviews, plans and builds outside these hours.";
    let least = whole_page("rows-help-least.json", Section::General, LEAST);
    let (name, help) = (find(&least, "Working hours"), find(&least, HOURS));
    assert!(
        help.lines == 1 || help.last_line.split_whitespace().count() > 1,
        "the help ends with {:?} alone",
        help.last_line
    );
    assert!((help.ink_left - name.ink_left).abs() <= 1.0);

    for (file, section, key) in [
        ("rows-help-general.json", Section::General, "general"),
        ("rows-help-reviews.json", Section::Reviews, "reviews"),
        #[cfg(feature = "plus")]
        ("rows-help-mine.json", Section::MyPrs, "mine"),
        #[cfg(feature = "plus")]
        ("rows-help-tickets.json", Section::Tickets, "tickets"),
    ] {
        let mut wide = whole_page(file, section, WIDE);
        for words in helps(key) {
            wide.get_by_label(&words).scroll_to_me();
            wide.run_steps(4);
            let help = find(&wide, &words);
            assert_eq!(help.lines, 1, "{words:?} ends with {:?}", help.last_line);
        }
    }
}

fn chevron_ink_right(harness: &Harness<'static, App>, name: &str) -> f32 {
    const CHEVRON: f32 = 12.0;
    const INK_ENDS_AT: f32 = 18.0 / 24.0;
    fn walk(shape: &Shape, face: Rect, found: &mut Vec<Rect>) {
        match shape {
            Shape::Vec(list) => list.iter().for_each(|one| walk(one, face, found)),
            Shape::Rect(one)
                if one.brush.is_some()
                    && (one.rect.width() - CHEVRON).abs() < 0.5
                    && face.expand(1.0).contains_rect(one.rect) =>
            {
                found.push(one.rect);
            }
            _ => {}
        }
    }
    let face = control(harness, Role::ComboBox, name);
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, face, &mut found);
    }
    let icon = found.first().expect("the dropdown has a chevron");
    icon.left() + icon.width() * INK_ENDS_AT
}

#[test]
fn a_dropdown_a_switch_and_a_field_end_on_one_line() {
    for (file, section, dropdown, switch, field) in [
        (
            "rows-ends-general.json",
            Section::General,
            "Check PRs every",
            "Notifications",
            "Update from branch",
        ),
        (
            "rows-ends-reviews.json",
            Section::Reviews,
            "What a review may do",
            "Auto review",
            "Auto review up to (lines)",
        ),
        #[cfg(feature = "plus")]
        (
            "rows-ends-tickets.json",
            Section::Tickets,
            "Open groups up to",
            "Plan by itself",
            "Testing statuses",
        ),
    ] {
        let page = whole_page(file, section, WIDE);
        let ends = [
            chevron_ink_right(&page, dropdown),
            painted_box(&page, switch).right(),
            control(&page, Role::TextInput, field).right(),
        ];
        let most = ends.into_iter().fold(f32::MIN, f32::max);
        let least = ends.into_iter().fold(f32::MAX, f32::min);
        assert!(
            most - least <= 4.0,
            "{section:?}: the chevron, the switch and the field end at {ends:?}"
        );
    }
}

#[test]
fn rows_with_their_control_under_the_name_never_overlap_below_the_first_screen() {
    let fold = "Model per kind";
    let prw = Watching::new().0.with_accounts(accounts_world());
    let mut page = window_sized("rows-models.json", prw, vec2(LEAST, 500.0));
    page.state_mut().open_setting(Section::Claude);
    let open = Folds::named("claude", fold);
    page.state_mut().state.folds.keep(&open, true);
    page.run_steps(6);
    let names: Vec<String> = fields_world()
        .section("claude")
        .iter()
        .filter(|setting| setting.fold == fold)
        .map(|setting| setting.name.clone())
        .collect();
    let last = names.last().expect("the fold has rows");
    page.get_by_role_and_label(Role::ComboBox, &format!("{last}, Model"))
        .scroll_to_me();
    page.run_steps(8);
    let at = |role: Role, words: &str| {
        page.query_by_role_and_label(role, words)
            .map(|node| node.rect())
    };
    let rows: Vec<(&String, Rect, Rect)> = names
        .iter()
        .filter_map(|name| {
            let model = at(Role::ComboBox, &format!("{name}, Model"))?;
            Some((name, at(Role::Label, name)?, model))
        })
        .collect();
    assert!(rows.len() >= 3, "{} rows are drawn", rows.len());
    assert!(
        rows.iter()
            .any(|(_, name, model)| model.top() >= name.bottom()),
        "no control stands under its name: {rows:?}"
    );
    for pair in rows.windows(2) {
        let ((above, _, model), (below, name, _)) = (pair[0], pair[1]);
        assert!(
            name.top() >= model.bottom(),
            "{below} starts at {}, the control of {above} ends at {}",
            name.top(),
            model.bottom()
        );
    }
}

fn host(name: &str, why: &str) -> GithubHost {
    GithubHost {
        host: name.into(),
        answered: true,
        why: why.into(),
        token_page: format!("https://{name}/settings/tokens/new"),
        ..GithubHost::default()
    }
}

fn two_hosts(why: &str) -> Accounts {
    let mut accounts = accounts_world();
    accounts.github.hosts = vec![host("github.com", ""), host("ghe.acme.test", why)];
    accounts
}

fn all(harness: &Harness<'static, App>, role: Role, name: &str) -> Vec<Rect> {
    harness
        .get_all_by_role_and_label(role, name)
        .map(|node| node.rect())
        .collect()
}

fn assert_under(button: Rect, field: Rect, name: &str, width: f32) {
    assert!(
        (button.left() - field.left()).abs() <= 1.0,
        "{name} at {width} starts at {}, its field at {}",
        button.left(),
        field.left()
    );
    let gap = button.top() - field.bottom();
    assert!(
        (0.0..=theme::SECTION_GAP).contains(&gap),
        "{name} at {width} stands {gap} px under its field"
    );
}

#[test]
fn the_buttons_of_a_token_stand_under_its_field() {
    for width in [LEAST, WIDE] {
        let page = whole_page_of("rows-foot.json", Section::Accounts, width, two_hosts(""));
        let saves = all(&page, Role::Button, "Save");
        let fields = all(&page, Role::PasswordInput, "Token");
        assert_eq!(fields.len(), 2);
        for (save, field) in saves.iter().zip(&fields) {
            assert_under(*save, *field, "Save", width);
        }
        for link in all(&page, Role::Link, "Create a token ↗") {
            assert!(
                fields[0].x_range().expand(1.0).contains(link.left())
                    && link.right() <= fields[0].right() + 1.0
                    && link.height() <= theme::ROW,
                "the link {link:?} stays whole under its field {:?}",
                fields[0]
            );
        }
        #[cfg(feature = "plus")]
        assert_under(
            control(&page, Role::Button, "Test"),
            control(&page, Role::PasswordInput, "API token"),
            "Test",
            width,
        );
    }
}

fn red_words(harness: &Harness<'static, App>) -> Vec<String> {
    let red = theme::tokens(&harness.ctx).red;
    let about = label(harness, Section::Accounts.about());
    let page = Rect::from_min_max(about.left_bottom(), whole().max);
    let end = harness.get_by_label("Undo last save").rect().top();
    painted(harness)
        .into_iter()
        .filter(|text| page.contains_rect(text.rect) && text.rect.bottom() <= end)
        .map(|text| text.words)
        .filter(|words| words_ink_in(harness, words, whole()) == Some(red))
        .collect()
}

#[test]
fn a_host_that_refused_its_token_says_why_in_red_and_one_with_no_token_does_not() {
    const WHY: &str = "GitHub said no: the token has expired";
    let refused = whole_page_of("rows-why.json", Section::Accounts, WIDE, two_hosts(WHY));
    assert_eq!(red_words(&refused), [WHY]);
    let status = label(&refused, "ghe.acme.test: Not signed in");
    let why = label(&refused, WHY);
    let field = control_after(&refused, Role::PasswordInput, "Token", status);
    assert!(status.bottom() <= why.top() && why.bottom() <= field.top());

    let no_token = whole_page_of("rows-no-token.json", Section::Accounts, WIDE, two_hosts(""));
    assert_eq!(red_words(&no_token), Vec::<String>::new());
}

fn control_after(harness: &Harness<'static, App>, role: Role, name: &str, after: Rect) -> Rect {
    all(harness, role, name)
        .into_iter()
        .find(|rect| rect.top() >= after.bottom())
        .expect("a control under the line")
}

#[cfg(feature = "plus")]
#[test]
fn the_first_field_stands_as_far_under_the_status_line_in_github_as_in_jira() {
    let mut accounts = accounts_world();
    accounts.jira.signed_in = true;
    accounts.jira.site = "https://acme.atlassian.net".into();
    let page = whole_page_of("rows-status.json", Section::Accounts, WIDE, accounts);
    let gap = |status: &str, field: &str| label(&page, field).top() - label(&page, status).bottom();
    let github = gap("Signed in as me on github.com", "Token");
    let jira = gap("Signed in on https://acme.atlassian.net", "Site");
    assert!(
        (github - jira).abs() <= 1.0,
        "{github} px in GitHub, {jira} px in Jira"
    );
}

#[cfg(feature = "plus")]
#[test]
fn signed_out_of_jira_the_page_says_it_in_one_line_and_names_the_token_once() {
    let page = whole_page("rows-jira-out.json", Section::Accounts, WIDE);
    let line = find(&page, "Tickets stay hidden until you sign in to Jira.");
    assert_eq!(line.lines, 1);
    let named = painted(&page)
        .iter()
        .filter(|text| text.words == "API token")
        .count();
    assert_eq!(named, 1);
}
