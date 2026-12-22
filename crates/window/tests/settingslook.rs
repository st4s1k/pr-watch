use crate::common::{self, Told};
use common::watching::{Watching, CLAUDE_WORLD, REPOS_WORLD};
use eframe::egui::{
    self,
    epaint::{text::LayoutSection, Shape},
    Color32, Rect, Role,
};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme;
use prw_ui::themes::{self, Scheme};
use prw_window::accounts::{Accounts, Login};
use prw_window::addrepo::{AddRepo, SeenRepo};
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::repostool::{GroupEditor, PresetEditor};
use prw_window::settings::{NarrowView, ReposTab, Section};
use serde_json::{json, Value};

const REPOS: &str = "/api/settings/repos";
const PROVIDER: &str = "/api/settings/ai-provider";
const LONG: &str = "customer-notification-preferences-service-dotnet";
const WIDTHS: [f32; 3] = [480.0, 700.0, 1100.0];

type Window = Harness<'static, App>;

struct Painted {
    words: String,
    rect: Rect,
    clip: Rect,
    colour: Color32,
    end_colour: Color32,
}

impl Painted {
    fn is_whole(&self) -> bool {
        self.clip.expand(1.0).contains_rect(self.rect)
    }
}

fn painted(h: &Window) -> Vec<Painted> {
    fn walk(shape: &Shape, clip: Rect, all: &mut Vec<Painted>) {
        match shape {
            Shape::Text(text) => {
                let sections = &text.galley.job.sections;
                let shown = |section: Option<&LayoutSection>| {
                    section
                        .map(|section| section.format.color)
                        .filter(|colour| *colour != Color32::PLACEHOLDER)
                        .or(text.override_text_color)
                        .unwrap_or(text.fallback_color)
                };
                all.push(Painted {
                    words: text.galley.text().to_string()
                        + if text.galley.elided { "…" } else { "" },
                    rect: text.galley.rect.translate(text.pos.to_vec2()),
                    clip,
                    colour: shown(sections.first()),
                    end_colour: shown(sections.last()),
                });
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, clip, all)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut all);
    }
    all
}

fn words_at(h: &Window, words: &str) -> Painted {
    painted(h)
        .into_iter()
        .find(|one| one.words == words)
        .unwrap_or_else(|| panic!("{words:?} is not painted"))
}

fn long_name_in(h: &Window, area: Rect, start: &str) -> Painted {
    painted(h)
        .into_iter()
        .find(|one| one.words.starts_with(start) && area.contains(one.rect.left_center()))
        .unwrap_or_else(|| panic!("nothing painted in {area:?} starts with {start:?}"))
}

fn repos_world() -> Value {
    let mut world: Value = serde_json::from_str(REPOS_WORLD).unwrap();
    world["repos"][1]["name"] = json!(LONG);
    world["repos"][1]["repo"] = json!(format!("acme/{LONG}"));
    world["grid"]["repos"][1] = json!(LONG);
    let own = &mut world["rules"]["groups"][2]["rows"][0];
    own["repo"] = json!(LONG);
    own["error"] = json!("the higher rule wins");
    let mut asked = own.clone();
    asked["n"] = json!(4);
    asked["repo"] = json!("api");
    asked["error"] = json!("");
    asked["level"] = json!("ask");
    for choice in asked["levels"].as_array_mut().unwrap() {
        choice["on"] = json!(choice["v"] == "ask");
    }
    let rows = world["rules"]["groups"][2]["rows"].as_array_mut().unwrap();
    rows.push(asked);
    world
}

fn empty_world() -> Value {
    let mut world: Value = serde_json::from_str(REPOS_WORLD).unwrap();
    for list in [
        "/repos",
        "/groups",
        "/presets/items",
        "/refs/rows",
        "/grid/repos",
        "/rules/fixed/repos",
    ] {
        *world.pointer_mut(list).unwrap() = json!([]);
    }
    for group in world["rules"]["groups"].as_array_mut().unwrap() {
        group["rows"] = json!([]);
    }
    world
}

fn answers(body: &Value) -> Vec<Told> {
    let told = || Told {
        ok: true,
        body: body.clone(),
    };
    (0..20).map(|_| told()).collect()
}

fn page(name: &str, section: Section, width: f32, repos: &Value) -> Window {
    let mut claude: Value = serde_json::from_str(CLAUDE_WORLD).unwrap();
    if repos["repos"] == json!([]) {
        claude["instructions"]["skills"] = json!([]);
    }
    let unwatched = &mut claude["instructions"]["items"][1];
    unwatched["watched"] = json!(false);
    unwatched["words"]["place"] = json!("left-repo");
    let (prw, _) = Watching::new();
    let prw = prw
        .tool_read_answers(REPOS, answers(repos))
        .tool_read_answers(PROVIDER, answers(&claude));
    common::watching::fix_clock();
    let layout = common::watching::fresh(&format!("settings-look-{name}-{width}.json"));
    let mut h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(width, 1500.0))
        .with_render_cursor(false)
        .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    h.run_steps(3);
    h.state_mut().close_pane(Pane::List);
    h.state_mut().close_pane(Pane::Detail);
    h.state_mut().state.settings.section = section;
    h.state_mut().focus_pane(Pane::Settings);
    h.run_steps(2);
    h.state_mut().state.settings.narrow = NarrowView::Section;
    h.run_steps(8);
    h
}

fn repos_page(name: &str, tab: ReposTab, width: f32, world: &Value) -> Window {
    let mut h = page(name, Section::ReposRules, width, world);
    h.state_mut().state.settings.repos_tab = tab;
    h.run_steps(6);
    h
}

fn press(h: &mut Window, name: &str) {
    h.get_by_label(name).scroll_to_me();
    h.run_steps(4);
    h.get_by_label(name).click();
    h.run_steps(6);
}

fn see(h: &mut Window, name: &str) {
    h.get_by_label(name).scroll_to_me();
    h.run_steps(6);
}

fn sign_in(h: &mut Window, claude: bool, agy: bool) {
    let login = |signed_in| Login {
        signed_in,
        ..Login::default()
    };
    let mut accounts: Accounts =
        serde_json::from_str(include_str!("worlds/settings.json")).unwrap();
    accounts.provider.claude = login(claude);
    accounts.provider.agy = Some(login(agy));
    h.state_mut().state.settings.accounts = Some(accounts);
    h.run_steps(4);
}

fn provider_rules(name: &str, width: f32) -> Window {
    let mut h = page(name, Section::Claude, width, &repos_world());
    sign_in(&mut h, true, false);
    let rules = json!([
        {"session": "review", "cli": "agy", "model": "", "effort": ""},
        {"session": "fix", "cli": "claude", "model": "", "effort": ""},
    ]);
    h.state_mut()
        .state
        .settings
        .drafts
        .insert("sessions.provider_rules".into(), rules.to_string());
    h.run_steps(6);
    h
}

fn title_left(h: &Window, title: &str) -> f32 {
    painted(h)
        .into_iter()
        .filter(|one| one.words == title)
        .map(|one| one.rect.left())
        .reduce(f32::max)
        .unwrap_or_else(|| panic!("no title {title:?}"))
}

fn assert_kept_in_place(h: &Window, title: &str, home: f32, what: &str) {
    let left = title_left(h, title);
    assert!(
        (left - home).abs() <= 1.0,
        "{what}: the page moved from {home} to {left}"
    );
}

#[test]
fn a_long_name_or_a_wide_table_never_moves_the_repos_and_rules_page() {
    let title = "The repos you watch, review rules, groups, and team presets.";
    for width in WIDTHS {
        let plain = repos_page("plain", ReposTab::Repos, width, &empty_world());
        let home = title_left(&plain, title);
        for (name, tab) in [
            ("repos", ReposTab::Repos),
            ("rules", ReposTab::Rules),
            ("groups", ReposTab::GroupsPresets),
        ] {
            let h = repos_page(name, tab, width, &repos_world());
            assert_kept_in_place(&h, title, home, &format!("{name} at {width}"));
        }
        let mut h = repos_page("grid", ReposTab::Rules, width, &repos_world());
        h.get_by_label("Effective settings").scroll_to_me();
        h.run_steps(3);
        press(&mut h, "Effective settings");
        assert!(h.query_by_label("core · 2").is_some(), "the grid is open");
        h.get_by_label(title).scroll_to_me();
        h.run_steps(6);
        assert_kept_in_place(&h, title, home, &format!("grid at {width}"));
    }
}

#[test]
fn a_provider_rule_or_a_long_status_never_moves_the_ai_provider_page() {
    let title = "AI providers, sign-ins, your instructions, models, and skills.";
    for width in WIDTHS {
        let plain = page("ai-plain", Section::Claude, width, &empty_world());
        let home = title_left(&plain, title);
        let rules = provider_rules("ai-rules", width);
        assert_kept_in_place(&rules, title, home, &format!("rules at {width}"));

        let mut skills = page("ai-skills", Section::Claude, width, &repos_world());
        press(&mut skills, "Skills & hooks");
        skills.get_by_label(title).scroll_to_me();
        skills.run_steps(6);
        assert_kept_in_place(&skills, title, home, &format!("skills at {width}"));

        let mut none = page("ai-no-skill", Section::Claude, width, &empty_world());
        press(&mut none, "Add a skill");
        none.get_by_label(title).scroll_to_me();
        none.run_steps(6);
        assert_kept_in_place(&none, title, home, &format!("no skill at {width}"));
    }
}

#[test]
fn a_long_repo_is_cut_before_its_switch() {
    for width in WIDTHS {
        let h = repos_page("long-repo", ReposTab::Repos, width, &repos_world());
        let switch = h
            .get_by_role_and_label(Role::CheckBox, &format!("Auto review acme/{LONG}"))
            .rect();
        let row = Rect::everything_left_of(switch.left())
            .intersect(Rect::everything_above(switch.bottom()))
            .intersect(Rect::everything_below(switch.top()));
        let words = long_name_in(&h, row, "acme/customer-");
        assert!(
            words.rect.right() <= switch.left() && words.is_whole(),
            "{:?} at {width} ends at {} under the switch at {}",
            words.words,
            words.rect.right(),
            switch.left()
        );
    }
}

#[test]
fn a_cut_repo_ends_in_an_ellipsis_and_says_its_whole_name_on_hover() {
    let mut h = repos_page("cut-repo", ReposTab::Repos, 480.0, &repos_world());
    let whole = format!("acme/{LONG}");
    let cut = long_name_in(&h, Rect::EVERYTHING, "acme/customer-");
    assert!(cut.words.ends_with('…'), "{:?} is not cut", cut.words);
    assert_eq!(h.get_all_by_label(&whole).count(), 1);
    h.get_by_label(&whole).hover();
    h.run_steps(6);
    assert_eq!(h.get_all_by_label(&whole).count(), 2, "the row and its tip");
}

fn repos_named(name: &str, width: f32) -> Window {
    let mut world = repos_world();
    world["repos"][0]["name"] = json!(name);
    repos_page(name, ReposTab::Repos, width, &world)
}

fn painted_beside(h: &Window, control: Rect) -> Vec<Painted> {
    let line = Rect::everything_left_of(control.left())
        .intersect(Rect::everything_above(control.bottom()))
        .intersect(Rect::everything_below(control.top()));
    let mut all = painted(h);
    all.retain(|one| line.contains(one.rect.center()));
    all
}

#[test]
fn a_repo_says_a_short_name_beside_its_slug_only_when_the_two_differ() {
    for width in LIST_WIDTHS {
        let words_of = |h: &Window| {
            let switch = h.get_by_role_and_label(Role::CheckBox, "Auto review acme/api");
            let mut words = painted_beside(h, switch.rect());
            words.retain(|one| ["api", "pay", "acme/api"].contains(&one.words.as_str()));
            words
        };
        let same = repos_named("api", width);
        let t = theme::tokens(&same.ctx);
        let shown = words_of(&same);
        assert_eq!(shown.len(), 1, "one name at {width}");
        assert_eq!(shown[0].words, "acme/api");
        assert_eq!((shown[0].colour, shown[0].end_colour), (t.muted, t.text));

        let differ = words_of(&repos_named("pay", width));
        let differ: Vec<&str> = differ.iter().map(|one| one.words.as_str()).collect();
        assert_eq!(differ, ["pay", "acme/api"], "both names at {width}");
    }
}

#[test]
fn a_long_short_name_and_its_slug_stand_on_one_line_and_the_slug_is_cut() {
    let short = "notification-preferences-desk";
    let slug = format!("acme/{LONG}");
    let mut world = repos_world();
    world["repos"][1]["name"] = json!(short);
    for width in [480.0, 800.0] {
        let mut h = repos_page("long-short-name", ReposTab::Repos, width, &world);
        let switch = h
            .get_by_role_and_label(Role::CheckBox, &format!("Auto review {slug}"))
            .rect();
        for label in [short, &slug] {
            let middle = h.get_by_label(label).rect().center().y;
            assert!(
                (middle - switch.center().y).abs() <= 1.0,
                "{label} at {width} is at {middle}, the switch at {}",
                switch.center().y
            );
        }
        let cut = long_name_in(&h, Rect::EVERYTHING, "acme/customer-");
        assert!(cut.words.ends_with('…'), "{:?} at {width}", cut.words);
        assert!(
            cut.rect.right() <= switch.left(),
            "under the switch at {width}"
        );
        h.get_by_label(&slug).hover();
        h.run_steps(6);
        assert_eq!(h.get_all_by_label(&slug).count(), 2, "the row and its tip");
    }
}

const LIST_WIDTHS: [f32; 2] = [800.0, 1100.0];
const NAMES: [&str; 3] = ["Core", "Platform", "Web"];
const GROUP_LINKS: [&str; 2] = ["Edit", "Remove"];
const PRESET_LINKS: [&str; 4] = ["Use", "Edit", "Duplicate", "Remove"];

fn groups_world() -> Value {
    let mut world = empty_world();
    let many: Vec<String> = (1..=24).map(|n| format!("teammate-{n}")).collect();
    world["groups"] = json!([
        {"name": NAMES[0], "logins": ["ann", "bob"], "repos": ["acme/api"], "default": false},
        {"name": NAMES[1], "logins": many, "repos": ["acme/api", "acme/web"], "default": true},
        {"name": NAMES[2], "logins": ["eve"], "repos": [], "default": false},
    ]);
    world
}

fn presets_world() -> Value {
    let mut world = empty_world();
    let many: Vec<String> = (1..=24).map(|n| format!("service-{n}")).collect();
    world["presets"]["items"] = json!([
        {"title": NAMES[0], "facts": "2 repos: api, web"},
        {"title": NAMES[1], "facts": format!("24 repos: {}", many.join(", "))},
        {"title": NAMES[2], "facts": "no repos"},
    ]);
    world
}

fn list_page(name: &str, width: f32, world: &Value) -> Window {
    repos_page(name, ReposTab::GroupsPresets, width, world)
}

fn page_right(width: f32) -> f32 {
    let repos = repos_page("list-right", ReposTab::Repos, width, &repos_world());
    let details = repos.get_all_by_label("Details").next().unwrap().rect();
    details.right()
}

fn assert_links_in_columns(h: &Window, links: &[&str], add: &str, width: f32) {
    let rows = NAMES.map(|name| h.get_by_label(name).rect());
    for link in links {
        let rects: Vec<Rect> = h.get_all_by_label(link).map(|node| node.rect()).collect();
        assert_eq!(rects.len(), rows.len(), "one {link} a row at {width}");
        for ((row, rect), name) in rows.iter().zip(&rects).zip(NAMES) {
            assert!(
                (rect.left() - rects[0].left()).abs() <= 1.0,
                "{link} of {name} at {width} stands at {}, the first at {}",
                rect.left(),
                rects[0].left()
            );
            assert!(
                (rect.center().y - row.center().y).abs() <= 1.0,
                "{link} of {name} at {width} is at {}, the name's line at {}",
                rect.center().y,
                row.center().y
            );
        }
    }
    let last = h.get_all_by_label("Remove").next().unwrap().rect();
    let edge = page_right(width);
    assert!(
        (last.right() - edge).abs() <= 1.0,
        "Remove at {width} ends at {}, the page at {edge}",
        last.right()
    );
    let first = h.get_all_by_label(links[0]).next().unwrap().rect();
    let rows_end = h.get_by_label(add).rect().top();
    for one in painted(h) {
        let in_rows = one.rect.top() >= rows[0].top() - 1.0 && one.rect.bottom() <= rows_end;
        let a_link = links.contains(&one.words.as_str());
        assert!(
            !in_rows || a_link || one.rect.right() <= first.left(),
            "{:?} at {width} runs to {} under the links at {}",
            one.words,
            one.rect.right(),
            first.left()
        );
    }
    assert!(rows_end >= rows[2].bottom(), "{add} stands under the list");
}

#[test]
fn a_groups_links_stand_in_columns_at_the_right_on_its_first_line() {
    for width in LIST_WIDTHS {
        let h = list_page("group-columns", width, &groups_world());
        let wrapped = long_name_in(&h, Rect::EVERYTHING, "teammate-1,");
        assert!(wrapped.rect.height() > 2.0 * theme::ROW, "it wraps");
        assert_links_in_columns(&h, &GROUP_LINKS, "+ Add group", width);
    }
}

#[test]
fn a_presets_links_stand_in_columns_as_a_groups_do_with_the_adds_under_the_list() {
    for width in LIST_WIDTHS {
        let h = list_page("preset-columns", width, &presets_world());
        assert_links_in_columns(&h, &PRESET_LINKS, "+ Add preset", width);
        let added = |words: &str| h.get_by_label(words).rect().top();
        assert!((added("+ Add preset") - added("+ Add from your config")).abs() <= 1.0);
    }
}

#[test]
fn the_tab_key_goes_through_a_rows_links_in_reading_order() {
    for (name, world, links) in [
        ("group-tab", groups_world(), &GROUP_LINKS[..]),
        ("preset-tab", presets_world(), &PRESET_LINKS[..]),
    ] {
        let mut h = list_page(name, 800.0, &world);
        h.get_all_by_label(links[0]).next().unwrap().focus();
        h.run_steps(2);
        for link in links {
            let first = h.get_all_by_label(link).next().unwrap();
            assert!(first.is_focused(), "{link} of {name}");
            h.key_press(egui::Key::Tab);
            h.run_steps(2);
        }
        let next_row = h.get_all_by_label(links[0]).nth(1).unwrap();
        assert!(next_row.is_focused(), "the next row of {name}");
    }
}

#[test]
fn an_open_question_keeps_the_place_of_the_remove_it_hides() {
    for (name, world, question) in [
        (
            "group-asks",
            groups_world(),
            "Remove this group? A rule that names it must go first.",
        ),
        (
            "preset-asks",
            presets_world(),
            "Remove Core? This cannot be undone.",
        ),
    ] {
        let mut h = list_page(name, 800.0, &world);
        let first_edit = |h: &Window| h.get_all_by_label("Edit").next().unwrap().rect();
        let before = first_edit(&h);
        h.get_all_by_label("Remove").next().unwrap().click();
        h.run_steps(6);
        h.get_by_label(question);
        h.get_by_label("Remove for good");
        assert_eq!(h.get_all_by_label("Remove").count(), 2, "{name}");
        assert_eq!(first_edit(&h).left(), before.left(), "{name}");
    }
}

#[test]
fn an_editor_whose_group_or_preset_is_gone_stays_on_the_page() {
    let mut h = list_page("gone-editors", 800.0, &empty_world());
    let repos = &mut h.state_mut().state.settings.tools.repos;
    repos.group = Some(GroupEditor {
        was: "gone".into(),
        ..GroupEditor::default()
    });
    repos.preset = Some(PresetEditor {
        was: "gone".into(),
        ..PresetEditor::default()
    });
    h.run_steps(4);
    h.get_by_label("Save group");
    h.get_by_label("Save preset");
}

#[test]
fn the_default_groups_pill_is_quiet_as_it_takes_no_press() {
    let mut h = list_page("group-pill", 1100.0, &groups_world());
    for palette in [&theme::SPRING_NIGHT, &themes::LIGHT] {
        theme::install(&h.ctx, palette);
        h.run_steps(3);
        let pill = words_at(&h, "Default");
        assert_eq!(pill.colour, palette.muted);
        let edit = h.get_all_by_label("Edit").nth(1).unwrap().rect();
        assert!(pill.rect.right() <= edit.left(), "it stands before Edit");
    }
}

#[test]
fn a_file_that_is_gone_is_red_in_its_reason_and_not_in_its_path() {
    let mut h: Window = page("gone-file", Section::Claude, 1100.0, &repos_world());
    see(&mut h, "Your instructions");
    for palette in [&theme::SPRING_NIGHT, &themes::LIGHT] {
        theme::install(&h.ctx, palette);
        h.run_steps(3);
        assert_eq!(words_at(&h, "file gone").colour, palette.red);
        let path = words_at(&h, "~/Notes/coding-rules.md");
        assert_eq!(path.colour, palette.text);
    }
}

#[test]
fn an_add_line_is_the_field_then_add_then_the_pick_from_github() {
    for width in LIST_WIDTHS {
        let mut h = repos_page("add-line", ReposTab::Repos, width, &repos_world());
        for (tab, field) in [
            ("Repos", "Add a repo: owner/name"),
            (
                "Reference repos",
                "Add a reference: folder or Confluence page",
            ),
        ] {
            if tab == "Reference repos" {
                press(&mut h, tab);
            }
            let field = h.get_by_role_and_label(Role::TextInput, field).rect();
            let after = |words: &str| {
                h.get_all_by_label(words)
                    .map(|node| node.rect())
                    .find(|rect| (rect.center().y - field.center().y).abs() <= 1.0)
                    .unwrap_or_else(|| panic!("no {words} beside the field of {tab} at {width}"))
            };
            let (add, pick) = (after("Add"), after("Pick from GitHub…"));
            assert!(field.right() <= add.left(), "{tab} at {width}");
            assert!(
                add.right() + theme::KIT_SECTION_GAP <= pick.left(),
                "{tab} at {width}"
            );
        }
    }
}

#[test]
fn a_rules_heads_stand_over_their_values_and_every_value_is_whole_or_ends_in_an_ellipsis() {
    let h = repos_page("rule-heads", ReposTab::Rules, 1100.0, &repos_world());
    for (head, picker) in [
        ("Repo", "Repo of rule 1"),
        ("Review", "How PRs of rule 1 are reviewed"),
        ("Approval", "approval of rule 1"),
        ("Conflicts", "conflicts of rule 1"),
        ("Checks", "checks of rule 1"),
    ] {
        let area = h.get_by_role_and_label(Role::ComboBox, picker).rect();
        let value = long_name_in(&h, area, "");
        let left = words_at(&h, head).rect.left();
        assert!(
            (value.rect.left() - left).abs() <= 1.0,
            "{head} at {left}, its value {:?} at {}",
            value.words,
            value.rect.left()
        );
    }
    let area = |name: &str| h.get_by_role_and_label(Role::ComboBox, name).rect();
    let level = long_name_in(&h, area("How PRs of rule 5 are reviewed"), "Only");
    assert_eq!(level.words, "Only when you ask");
    assert!(level.is_whole(), "the level is cut");
    let repo = long_name_in(&h, area("Repo of rule 4"), "customer");
    assert!(
        repo.words.ends_with('…'),
        "{:?} has no ellipsis",
        repo.words
    );
    assert!(repo.is_whole(), "{:?} is cut", repo.words);
    assert!(words_at(&h, "no effect").is_whole(), "the tag is cut");
}

#[test]
fn a_rules_error_stands_between_its_row_and_the_next() {
    let h = repos_page("rule-error", ReposTab::Rules, 1100.0, &repos_world());
    let error = h.get_by_label("the higher rule wins").rect();
    let row = |name: &str| h.get_by_role_and_label(Role::ComboBox, name).rect();
    let (own, next) = (row("Repo of rule 4"), row("Repo of rule 5"));
    assert!(
        error.top() >= own.bottom() - 1.0 && error.bottom() <= next.top() + 1.0,
        "the error {error:?} is not between {own:?} and {next:?}"
    );
}

#[test]
fn an_empty_list_says_how_to_make_its_first_one() {
    let empty = empty_world();
    let mut repos = repos_page("no-repos", ReposTab::Repos, 700.0, &empty);
    repos.get_by_label("No repos yet: add the first one below.");
    assert!(repos.query_by_label("Auto review").is_none());
    press(&mut repos, "Reference repos");
    repos.get_by_label("No reference repos yet: add a repo, a folder or a Confluence page below.");

    let mut rules = repos_page("no-rules", ReposTab::Rules, 700.0, &empty);
    let first_rule = "No rules yet: + Add rule, below, makes the first one.";
    let grey_values =
        "Grey values are the default: they come from the rule below. Press one to set it.";
    rules.get_by_label(first_rule);
    assert!(rules.query_by_label(grey_values).is_none());
    assert!(rules.query_by_label("Auto review").is_none());
    press(&mut rules, "+ Add rule");
    rules.get_by_label(grey_values);
    assert!(rules.query_by_label(first_rule).is_none());

    let groups = repos_page("no-groups", ReposTab::GroupsPresets, 700.0, &empty);
    groups.get_by_label("No groups yet: + Add group makes the first one.");
    groups.get_by_label("No team presets yet: + Add preset, below, makes the first one.");
}

#[test]
fn a_skill_cannot_be_saved_while_none_is_installed() {
    let mut h = page("no-skill", Section::Claude, 700.0, &empty_world());
    press(&mut h, "Add a skill");
    h.get_by_label("No skill installed: put one in ~/.claude/skills first.");
    let save = h.get_by_role_and_label(Role::Button, "Save");
    assert!(save.accesskit_node().is_disabled());
}

#[test]
fn provider_rules_line_up_under_their_heads_and_their_crosses_in_one_column() {
    let h = provider_rules("provider-columns", 1100.0);
    for (head, value) in [("Session", "Review"), ("Runs on", "Antigravity")] {
        let left = words_at(&h, head).rect.left();
        let table = Rect::everything_below(words_at(&h, head).rect.bottom());
        let value = long_name_in(&h, table, value);
        assert!(
            (value.rect.left() - left).abs() <= 1.0,
            "{head} at {left}, {:?} at {}",
            value.words,
            value.rect.left()
        );
    }
    let cross = |n: usize| {
        let name = format!("Remove provider rule {n}");
        h.get_by_label(&name).rect().left()
    };
    assert!(
        (cross(1) - cross(2)).abs() <= 0.5,
        "the crosses stand at {} and {}",
        cross(1),
        cross(2)
    );
}

#[test]
fn a_presets_fields_start_in_one_column_and_a_wrong_repo_is_counted_from_one() {
    let mut h = repos_page("preset", ReposTab::GroupsPresets, 700.0, &repos_world());
    let repos = &mut h.state_mut().state.settings.tools.repos;
    repos.preset = Some(PresetEditor {
        heading: "Edit Core".into(),
        ..PresetEditor::default()
    });
    repos
        .preset_errors
        .insert("repos.0".into(), "acme/api is there twice".into());
    h.run_steps(4);
    see(&mut h, "Save preset");
    let left = |name: &str| h.get_by_role_and_label(Role::TextInput, name).rect().left();
    let first = left("Title");
    for name in ["GitHub host", "Jira team", "Check PRs every (seconds)"] {
        assert!(
            (left(name) - first).abs() <= 1.0,
            "{name} starts at {}, Title at {first}",
            left(name)
        );
    }
    h.get_by_label("Repo 1: acme/api is there twice");
}

#[test]
fn quiet_words_are_readable_in_every_theme() {
    let mut rules = repos_page("quiet-rules", ReposTab::Rules, 1100.0, &repos_world());
    let mut claude: Window = page("quiet-ai", Section::Claude, 1100.0, &repos_world());
    see(&mut claude, "Your instructions");
    for scheme in Scheme::ALL {
        for (h, words) in [(&mut rules, "Not reviewed"), (&mut claude, "left-repo")] {
            theme::install(&h.ctx, scheme.palette);
            h.run_steps(3);
            let contrast = theme::contrast(words_at(h, words).colour, scheme.palette.bg);
            assert!(contrast >= 4.5, "{words} in {}: {contrast:.1}", scheme.id);
        }
    }
}

#[test]
fn a_long_repo_keeps_its_name_beside_the_reason_it_cannot_be_picked() {
    let mut h = repos_page("add-reference", ReposTab::Repos, 480.0, &repos_world());
    h.state_mut().state.add_repo = Some(AddRepo::reference(vec![]));
    h.run_steps(4);
    let name = format!("another-long-organisation-name/{LONG}");
    if let Some(dialog) = &mut h.state_mut().state.add_repo {
        dialog.list = vec![SeenRepo {
            repo: name,
            private: false,
            watched: false,
            folder: String::new(),
        }];
    }
    h.run_steps(4);
    let name = long_name_in(&h, Rect::EVERYTHING, "another-");
    let why = long_name_in(&h, Rect::EVERYTHING, "no clone at");
    assert!(
        name.is_whole() && name.rect.right() <= why.rect.left(),
        "{:?} runs into {:?}",
        name.words,
        why.words
    );
}
