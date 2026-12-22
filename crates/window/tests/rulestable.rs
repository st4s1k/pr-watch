use crate::common;

use crate::common::Told;
use common::painted::{painted, Painted};
use common::watching::{posted, Seen, Watching, REPOS_WORLD};
use eframe::egui::{self, epaint::Shape, Color32, FontFamily, Key, Rangef, Rect, Role};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::themes::Scheme;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::repostool::RuleDraft;
use prw_window::settings::{ReposTab, Section};
use serde_json::{json, Value};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

type Window = Harness<'static, App>;

const ADDRESS: &str = "/api/settings/repos";

const HIGH: f32 = 900.0;
const NARROW: f32 = 800.0;
const WIDE: f32 = 1100.0;

const LEVELS: [(&str, &str); 4] = [
    ("full", "Full review"),
    ("comments", "Comments only"),
    ("ask", "Only when you ask"),
    ("none", "Not reviewed"),
];

const REPOS: [&str; 12] = [
    "api", "web", "orders", "billing", "search", "mobile", "infra", "docs", "gateway", "reports",
    "auth", "queue",
];

const ASKING: [&str; 7] = [
    "web", "infra", "docs", "gateway", "reports", "auth", "queue",
];

struct Rule {
    repo: &'static str,
    who: &'static str,
    level: &'static str,
    sw: [&'static str; 3],
    found: Vec<(&'static str, String)>,
    default_level: &'static str,
    error: &'static str,
}

fn choices(def: &str, chosen: &str, list: &[(&str, &str)]) -> Value {
    let mut all = vec![json!({"v": "", "l": def, "on": chosen.is_empty()})];
    for (v, l) in list {
        all.push(json!({"v": v, "l": l, "on": *v == chosen}));
    }
    json!(all)
}

fn level_name(v: &str) -> &'static str {
    LEVELS.iter().find(|l| l.0 == v).map_or("", |l| l.1)
}

fn row(n: usize, rule: &Rule, up: bool, down: bool, zone: usize, rank: i64) -> Value {
    let dl = format!("default ({})", level_name(rule.default_level));
    let levels = choices(&dl, rule.level, &LEVELS);
    let words = [
        (
            "auto_approve",
            "approval",
            "default (manual)",
            "auto",
            "manual",
        ),
        (
            "suggest_conflicts",
            "conflicts",
            "default (on)",
            "on",
            "off",
        ),
        ("investigate_checks", "checks", "default (on)", "on", "off"),
    ];
    let switches: Vec<Value> = words
        .iter()
        .enumerate()
        .map(|(i, (key, label, def, yes, no))| {
            json!({
                "key": key,
                "name": format!("rules.{key}"),
                "label": label,
                "choices": choices(def, rule.sw[i], &[("on", yes), ("off", no)])
            })
        })
        .collect();
    json!({
        "n": n,
        "repo": rule.repo,
        "who": rule.who,
        "level": rule.level,
        "new": false,
        "levels": levels,
        "switches": switches,
        "error": rule.error,
        "hidden": rule.level == "none",
        "zone": zone,
        "rank": rank,
        "up": up,
        "down": down,
        "found": rule.found.iter().map(|(k, t)| json!({"kind": k, "text": t})).collect::<Vec<_>>()
    })
}

fn group(key: &str, title: &str, line: &str, ranks: [i64; 2], rows: &[Value]) -> Value {
    json!({"key": key, "title": title, "line": line, "ranks": ranks, "rows": rows})
}

fn wins(t: &str, who: &str) -> (&'static str, String) {
    ("wins", format!("wins over \"{t}\" for {who}"))
}

fn world_with_error(error_on_billing: &'static str) -> Value {
    let mut w: Value = serde_json::from_str(REPOS_WORLD).unwrap();
    w["repos"] = json!(REPOS
        .iter()
        .map(|name| {
            json!({
                "folder": "",
                "host": "",
                "name": name,
                "on": !ASKING.contains(name),
                "rebase_check": "",
                "repo": format!("acme/{name}")
            })
        })
        .collect::<Vec<_>>());
    let w_api = "In api, PRs by anyone get Comments only";
    let w_web = "In web, PRs are reviewed only when you ask";
    let pair = vec![
        row(
            0,
            &Rule {
                repo: "web",
                who: "eve",
                level: "full",
                sw: ["on", "", ""],
                found: vec![wins(w_web, "eve")],
                default_level: "ask",
                error: "",
            },
            false,
            true,
            0,
            4,
        ),
        row(
            1,
            &Rule {
                repo: "api",
                who: "carl",
                level: "none",
                sw: ["", "", ""],
                found: vec![wins(w_api, "carl")],
                default_level: "comments",
                error: "",
            },
            true,
            false,
            0,
            4,
        ),
    ];
    let authors = vec![
        row(
            2,
            &Rule {
                repo: "",
                who: "dora",
                level: "full",
                sw: ["", "", ""],
                found: vec![wins(w_api, "dora"), wins(w_web, "dora")],
                default_level: "comments",
                error: "",
            },
            false,
            true,
            1,
            3,
        ),
        row(
            3,
            &Rule {
                repo: "",
                who: "carl",
                level: "none",
                sw: ["", "", ""],
                found: vec![wins(w_api, "carl"), wins(w_web, "carl")],
                default_level: "comments",
                error: "",
            },
            true,
            true,
            1,
            3,
        ),
        row(
            4,
            &Rule {
                repo: "",
                who: "core",
                level: "full",
                sw: ["on", "", "off"],
                found: vec![wins(w_api, "core"), wins(w_web, "core")],
                default_level: "comments",
                error: "",
            },
            true,
            false,
            1,
            2,
        ),
    ];
    let repo = vec![
        row(
            5,
            &Rule {
                repo: "orders",
                who: "",
                level: "",
                sw: ["", "off", ""],
                found: vec![wins("In orders, PRs get Comments only", "anyone else")],
                default_level: "comments",
                error: "",
            },
            false,
            true,
            2,
            1,
        ),
        row(
            6,
            &Rule {
                repo: "docs",
                who: "",
                level: "comments",
                sw: ["", "", "off"],
                found: vec![wins(
                    "In docs, PRs are reviewed only when you ask",
                    "anyone else",
                )],
                default_level: "ask",
                error: "",
            },
            true,
            true,
            2,
            1,
        ),
        row(
            7,
            &Rule {
                repo: "billing",
                who: "",
                level: "comments",
                sw: ["", "", ""],
                found: vec![(
                    "nothing",
                    "Changes nothing: \"In billing, PRs get Comments only\" already gives this."
                        .into(),
                )],
                default_level: "comments",
                error: error_on_billing,
            },
            true,
            false,
            2,
            1,
        ),
    ];
    let mut fixed: Vec<Value> = REPOS
        .iter()
        .map(|name| {
            let ask = ASKING.contains(name);
            json!({
                "name": name,
                "verb": if ask { "are reviewed" } else { "get" },
                "level": if ask { "Only when you ask" } else { "Comments only" },
                "source": format!("Auto review switch {} · Repos tab", if ask { "off" } else { "on" })
            })
        })
        .collect();
    fixed.sort_by_key(|f| f["level"] != json!("Comments only"));
    w["rules"]["groups"] = json!([
        group(
            "pair",
            "Repo + author",
            "wins over everything below",
            [5, 4],
            &pair,
        ),
        group(
            "authors",
            "Authors",
            "wins over Each repo and Everyone · a login above a group",
            [3, 2],
            &authors,
        ),
        group("repo", "Each repo", "wins over Everyone", [1, 1], &repo),
    ]);
    w["rules"]["fixed"]["repos"] = json!(fixed);
    w["rules"]["repos"] = json!(REPOS);
    w["rules"]["authors"] = json!(["core", "ann", "bob", "carl", "dora", "eve"]);
    w
}

struct Look {
    size: egui::Vec2,
    pixels: f32,
    dark: bool,
}

impl Look {
    fn light(width: f32, height: f32) -> Self {
        Look {
            size: egui::vec2(width, height),
            pixels: 1.0,
            dark: false,
        }
    }
}

fn answers(world: &Value) -> Vec<Told> {
    let told = || Told {
        ok: true,
        body: world.clone(),
    };
    (0..20).map(|_| told()).collect()
}

fn rules_window(name: &str, look: &Look, prw: Watching) -> Window {
    common::watching::fix_clock();
    let layout = common::watching::fresh(&format!("{name}.json"));
    let mut h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(look.size)
        .with_pixels_per_point(look.pixels)
        .with_render_cursor(false)
        .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    h.run_steps(3);
    h.state_mut().close_pane(Pane::List);
    h.state_mut().close_pane(Pane::Detail);
    h.state_mut().state.settings.section = Section::ReposRules;
    h.state_mut().state.settings.repos_tab = ReposTab::Rules;
    h.state_mut().focus_pane(Pane::Settings);
    let scheme: &Scheme = if look.dark {
        Scheme::pick("darcula", true)
    } else {
        Scheme::default_for(false)
    };
    theme::install(&h.ctx, scheme.palette);
    h.run_steps(8);
    h
}

fn open(name: &str, answers: Vec<Told>) -> Window {
    let prw = Watching::new().0.tool_read_answers(ADDRESS, answers);
    rules_window(name, &Look::light(1060.0, 1250.0), prw)
}

pub fn rules_page(name: &str, width: f32) -> Window {
    let prw = Watching::new()
        .0
        .tool_read_answers(ADDRESS, answers(&world_with_error("")));
    rules_window(name, &Look::light(width, HIGH), prw)
}

fn to_rules(h: &mut Window) {
    let page = egui::pos2(530.0, 625.0);
    common::wheel_until(h, page, "Repo of rule 8", true);
}

fn open_default(name: &str) -> Window {
    open(name, answers(&world_with_error("")))
}

#[test]
fn each_rule_group_draws_as_a_table_with_band_head_and_column_heads() {
    let mut h = open_default("rules-groups");
    to_rules(&mut h);
    for band in ["Repo + author", "Authors", "Each repo", "Everyone"] {
        assert!(h.query_by_label(band).is_some(), "missing band head {band}");
    }
    let repo_heads: Vec<_> = h.query_all_by_label("Repo").collect();
    assert_eq!(repo_heads.len(), 5, "3 rule tables, Built in, Everyone");
    let author_heads: Vec<_> = h.query_all_by_label("Author").collect();
    assert_eq!(author_heads.len(), 4, "3 rule tables, Everyone");
    for col in ["Review", "Approval", "Conflicts", "Checks"] {
        let count = h.query_all_by_label(col).count();
        assert!(count >= 4, "expected column {col} in 4 tables, got {count}");
    }
    assert_eq!(h.query_all_by_label("Order").count(), 3);
    assert_eq!(
        h.query_all_by_label("From").count(),
        2,
        "built-in + Everyone"
    );

    for n in 1..=8 {
        let repo_name = format!("Repo of rule {n}");
        let review_name = format!("How PRs of rule {n} are reviewed");
        let remove_name = format!("Remove rule {n}");
        let rr = h
            .query_by_role_and_label(Role::ComboBox, &repo_name)
            .unwrap_or_else(|| panic!("missing {repo_name}"))
            .rect();
        let vr = h
            .query_by_role_and_label(Role::ComboBox, &review_name)
            .unwrap_or_else(|| panic!("missing {review_name}"))
            .rect();
        let xr = h
            .query_by_label(&remove_name)
            .unwrap_or_else(|| panic!("missing {remove_name}"))
            .rect();
        let top = rr.top().min(vr.top()).min(xr.top());
        let bottom = rr.bottom().max(vr.bottom()).max(xr.bottom());
        assert!(
            bottom - top <= TableParts::ROW_HIGH + 2.0,
            "rule {n} spans more than one 22 px row: top={top} bottom={bottom}"
        );
    }

    let r0 = h
        .get_by_role_and_label(Role::ComboBox, "Repo of rule 1")
        .rect();
    let r1 = h
        .get_by_role_and_label(Role::ComboBox, "Repo of rule 2")
        .rect();
    assert!(
        r1.top() >= r0.bottom(),
        "rule 2 ({r1:?}) must start below rule 1 ({r0:?})"
    );
}

#[test]
fn order_arrows_keep_fixed_slots() {
    let mut h = open_default("rules-order");
    to_rules(&mut h);
    let ups: Vec<Rect> = h.query_all_by_label("Up").map(|n| n.rect()).collect();
    let downs: Vec<Rect> = h.query_all_by_label("Down").map(|n| n.rect()).collect();
    assert_eq!(ups.len(), 5, "rules 1, 3, 4, 6, 7 have Up");
    assert_eq!(downs.len(), 5, "rules 0, 2, 3, 5, 6 have Down");

    let first_up_x = ups[0].left();
    for (i, up) in ups.iter().enumerate() {
        assert!(
            (up.left() - first_up_x).abs() <= 0.5,
            "Up arrow {i} at {} differs from first Up at {first_up_x}",
            up.left()
        );
    }
    let first_down_x = downs[0].left();
    for (i, down) in downs.iter().enumerate() {
        assert!(
            (down.left() - first_down_x).abs() <= 0.5,
            "Down arrow {i} at {} differs from first Down at {first_down_x}",
            down.left()
        );
    }
    assert!(
        first_up_x + 1.0 < first_down_x,
        "Up slot ({first_up_x}) must sit to the left of Down slot ({first_down_x})"
    );
}

#[test]
fn conflicts_and_checks_heads_have_matching_gap_and_author_chevron_sits_next_to_field() {
    let h = open_default("rules-gaps");
    let approval = h.query_all_by_label("Approval").next().unwrap().rect();
    let conflicts = h.query_all_by_label("Conflicts").next().unwrap().rect();
    let checks = h.query_all_by_label("Checks").next().unwrap().rect();
    let gap_ac = conflicts.left() - approval.right();
    let gap_cc = checks.left() - conflicts.right();
    assert!(
        gap_ac > 2.0 && gap_cc >= gap_ac - 1.0,
        "expected Conflicts->Checks gap ({gap_cc}) >= Approval->Conflicts gap ({gap_ac})"
    );

    let field = h
        .get_by_role_and_label(
            Role::TextInput,
            "Author of rule 1: a login or a group; empty for anyone",
        )
        .rect();
    let chevron = h
        .get_by_role_and_label(Role::ComboBox, "Pick the author of rule 1")
        .rect();
    assert!(
        chevron.left() >= field.right() - 1.0 && chevron.left() - field.right() <= 8.0,
        "Author chevron ({chevron:?}) should sit directly after Author field ({field:?})"
    );
    assert!(
        chevron.width() <= 28.0,
        "Author chevron ({chevron:?}) should not stretch wide inside its cell"
    );
}

#[test]
fn builtin_rules_group_into_blocks_by_value_and_source() {
    let h = open_default("rules-builtin");
    assert_eq!(
        h.query_all_by_label("Repos tab").count(),
        2,
        "12 repos with two Auto review states render two blocks with From shown once each"
    );
    for repo in REPOS {
        assert!(
            h.query_all_by_label(repo).next().is_some(),
            "missing repo {repo} in built-in table"
        );
    }
    assert!(
        h.query_all_by_label("off").count() >= 1 && h.query_all_by_label("on").count() >= 1,
        "Auto review states shown once per block"
    );
}

#[test]
fn wins_over_tag_hovers_beaten_rules_and_finding_shows_amber_tag() {
    let mut h = open_default("rules-tags");
    to_rules(&mut h);
    assert!(h.query_by_label("no effect").is_some());
    assert_eq!(h.query_all_by_label("wins over 1").count(), 4);
    assert_eq!(h.query_all_by_label("wins over 2").count(), 3);

    h.query_all_by_label("wins over 2")
        .next()
        .unwrap()
        .scroll_to_me();
    h.run_steps(3);
    h.query_all_by_label("wins over 2").next().unwrap().hover();
    h.run_steps(35);
    assert!(
        h.query_by_label("wins over \"In api, PRs by anyone get Comments only\" for dora")
            .is_some(),
        "hovering wins-over tag lists beaten rules"
    );
}

#[test]
fn draft_row_draws_in_its_group_table_and_error_draws_under_its_row() {
    let answers = vec![
        Told {
            ok: true,
            body: world_with_error("bad rule"),
        },
        Told {
            ok: true,
            body: world_with_error(""),
        },
    ];
    let mut h = open("rules-draft-err", answers);
    to_rules(&mut h);
    let err = h
        .query_by_label("bad rule")
        .expect("rule error shown")
        .rect();
    let billing_combo = h
        .get_by_role_and_label(Role::ComboBox, "Repo of rule 8")
        .rect();
    let everyone_y = h
        .query_by_label("Everyone")
        .expect("Everyone band")
        .rect()
        .top();
    assert!(
        err.top() >= billing_combo.bottom() - 1.0 && err.bottom() <= everyone_y + 1.0,
        "error line sits directly under Each repo table and above Everyone"
    );

    h.get_by_label("+ Add rule").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("+ Add rule").click();
    h.run_steps(5);
    let everyone_y = h
        .query_by_label("Everyone")
        .expect("Everyone band")
        .rect()
        .top();
    let draft_repo = h
        .query_by_role_and_label(Role::ComboBox, "Repo of the new rule")
        .expect("draft Repo picker")
        .rect();
    assert!(
        draft_repo.top() < everyone_y,
        "default empty draft row sits inside the Each repo group table above Everyone"
    );
    let new_mark = h.query_by_label("New").expect("New mark on draft row");
    assert!(
        new_mark.rect().right() <= draft_repo.left() + 1.0,
        "New mark sits left of the draft Repo picker"
    );
    let hint = h
        .query_by_label("Pick what it changes")
        .expect("draft hint line")
        .rect();
    assert!(
        hint.top() >= draft_repo.bottom() - 1.0 && hint.bottom() <= everyone_y + 1.0,
        "draft hint ({hint:?}) sits directly under draft row ({draft_repo:?}) and above Everyone ({everyone_y})"
    );
    h.get_by_role_and_label(Role::TextInput, "Author of the new rule")
        .scroll_to_me();
    h.run_steps(3);
    let author_field = h.get_by_role_and_label(Role::TextInput, "Author of the new rule");
    author_field.click();
    author_field.type_text("erin");
    h.run_steps(4);
    let authors_band = h.query_by_label("Authors").expect("Authors band").rect();
    let each_repo_band = h
        .query_by_label("Each repo")
        .expect("Each repo band")
        .rect();
    let draft_author = h
        .get_by_role_and_label(Role::TextInput, "Author of the new rule")
        .rect();
    assert!(
        draft_author.top() > authors_band.bottom() && draft_author.bottom() < each_repo_band.top(),
        "draft with an author moves into the Authors table"
    );

    h.get_by_label("Authors").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("Discard").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Discard").click();
    h.run_steps(5);
    assert!(
        h.query_by_label("New").is_none(),
        "New mark clears after Discard"
    );
    assert!(
        h.query_by_label("Pick what it changes").is_none(),
        "draft hint clears after Discard"
    );

    h.get_by_label("+ Add rule").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("+ Add rule").click();
    h.run_steps(5);
    assert!(h.query_by_label("New").is_some());
    assert!(h.query_by_label("Pick what it changes").is_some());
    let level_name = "How the new rule's PRs are reviewed";
    h.get_by_role_and_label(Role::ComboBox, level_name)
        .scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::ComboBox, level_name).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Not reviewed")
        .click();
    h.run_steps(6);
    assert!(
        h.query_by_label("New").is_none(),
        "New mark clears after a pick saves the draft"
    );
    assert!(
        h.query_by_label("Pick what it changes").is_none(),
        "draft hint clears after a pick saves the draft"
    );
}

fn text_style(h: &Window, words: &str) -> Option<(FontFamily, Color32)> {
    fn find(shape: &Shape, words: &str) -> Option<(FontFamily, Color32)> {
        match shape {
            Shape::Text(text) if text.galley.text() == words => {
                let section = text.galley.job.sections.first()?;
                let color = if section.format.color == Color32::PLACEHOLDER {
                    text.override_text_color.unwrap_or(Color32::PLACEHOLDER)
                } else {
                    section.format.color
                };
                Some((section.format.font_id.family.clone(), color))
            }
            Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, words)),
            _ => None,
        }
    }
    h.output()
        .shapes
        .iter()
        .find_map(|clipped| find(&clipped.shape, words))
}

#[test]
fn column_heads_are_semibold_and_differ_from_default_value_labels() {
    let mut h = open_default("rules-head-font");
    to_rules(&mut h);
    let muted = theme::tokens(&h.ctx).muted;
    let (head_family, head_color) =
        text_style(&h, "Review").expect("Review column head text shape");
    let (default_family, default_color) =
        text_style(&h, "manual").expect("default value text shape");
    assert_eq!(head_family, FontFamily::Name(theme::SEMIBOLD.into()));
    assert_eq!(head_color, muted);
    assert_ne!(head_family, default_family);
    assert_eq!(default_color, muted);
}

#[test]
fn new_rule_checks_default_picker_fits_inside_its_column() {
    fn has_default(shape: &Shape) -> bool {
        match shape {
            Shape::Text(t) => t.galley.text() == "default",
            Shape::Vec(list) => list.iter().any(has_default),
            _ => false,
        }
    }
    let mut h = open_default("rules-checks-col");
    to_rules(&mut h);
    h.get_by_label("+ Add rule").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("+ Add rule").click();
    h.run_steps(6);

    for (head_label, combo_label) in [
        ("Approval", "approval of the new rule"),
        ("Conflicts", "conflicts of the new rule"),
        ("Checks", "checks of the new rule"),
    ] {
        let combo = h.get_by_role_and_label(Role::ComboBox, combo_label).rect();
        let clip_right = h
            .output()
            .shapes
            .iter()
            .find_map(|c| {
                (has_default(&c.shape) && c.clip_rect.intersects(combo))
                    .then_some(c.clip_rect.right())
            })
            .unwrap_or_else(|| panic!("no clip rect for {head_label} default picker"));
        assert!(
            combo.right() <= clip_right + 0.5,
            "{head_label} picker right {} exceeds column clip right {clip_right}",
            combo.right()
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Table {
    Pair,
    Authors,
    Repo,
    BuiltIn,
    Everyone,
}

impl Table {
    const ALL: [Table; 5] = [
        Table::Pair,
        Table::Authors,
        Table::Repo,
        Table::BuiltIn,
        Table::Everyone,
    ];
    const OF_RULES: [Table; 3] = [Table::Pair, Table::Authors, Table::Repo];

    fn title(self) -> &'static str {
        match self {
            Table::Pair => "Repo + author",
            Table::Authors => "Authors",
            Table::Repo => "Each repo",
            Table::BuiltIn => "Built in: ",
            Table::Everyone => "Everyone",
        }
    }

    fn next_title(self) -> &'static str {
        match self {
            Table::Pair => Table::Authors.title(),
            Table::Authors => Table::Repo.title(),
            Table::Repo => Table::BuiltIn.title(),
            Table::BuiltIn => Table::Everyone.title(),
            Table::Everyone => "+ Add rule",
        }
    }

    fn rules(self) -> RangeInclusive<usize> {
        match self {
            Table::Pair => 1..=2,
            Table::Authors => 3..=5,
            Table::Repo => 6..=8,
            Table::BuiltIn | Table::Everyone => panic!("{self:?} holds no rule"),
        }
    }

    fn see(self, h: &mut Window) -> Rangef {
        let upper = HIGH / 3.0;
        let mut was = None;
        for _ in 0..40 {
            let title = title_at(h, self.title()).map(|rect| rect.top());
            if title.is_some_and(|top| top <= upper || Some(top) == was) {
                break;
            }
            was = title;
            wheel(h, egui::vec2(0.0, -160.0));
        }
        let top = title_at(h, self.title()).expect("the title").bottom();
        let end = title_at(h, self.next_title()).map_or(HIGH, |rect| rect.top());
        Rangef::new(top, end)
    }
}

fn title_at(h: &Window, title: &str) -> Option<Rect> {
    painted(h)
        .into_iter()
        .find(|text| text.words.starts_with(title))
        .map(|text| text.rect)
}

fn wheel(h: &mut Window, delta: egui::Vec2) {
    let page = h.ctx.content_rect().center() + egui::vec2(100.0, 0.0);
    h.hover_at(page);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    h.run_steps(4);
}

fn drag_the_section_list(h: &mut Window, by: f32) {
    let about = "The repos you watch, review rules, groups, and team presets.";
    let page_left = |h: &Window| h.get_by_label(about).rect().left();
    let was = page_left(h);
    let edge = egui::pos2(was - f32::from(theme::KIT_MARGIN), HIGH / 2.0);
    h.hover_at(edge);
    h.run_steps(2);
    h.drag_at(edge);
    h.run_steps(2);
    h.hover_at(edge + egui::vec2(by, 0.0));
    h.run_steps(2);
    h.drop_at(edge + egui::vec2(by, 0.0));
    h.run_steps(6);
    let moved = page_left(h) - was;
    assert!(moved * by > 0.0, "the section list did not follow the drag");
}

fn every_shape(name: &str) -> Vec<(&'static str, Window)> {
    let mut widest_list = rules_page(name, NARROW);
    drag_the_section_list(&mut widest_list, 300.0);
    let mut narrowest_list = rules_page(name, WIDE);
    drag_the_section_list(&mut narrowest_list, -300.0);
    vec![
        ("800 px, the widest section list", widest_list),
        ("800 px", rules_page(name, NARROW)),
        ("1100 px", rules_page(name, WIDE)),
        ("1100 px, the narrowest section list", narrowest_list),
    ]
}

fn drawn_in(h: &Window, table: Rangef, words: &str) -> Vec<Painted> {
    painted(h)
        .into_iter()
        .filter(|text| text.words == words && table.contains(text.rect.center().y))
        .collect()
}

fn head_in(h: &Window, table: Rangef, head: &str) -> Painted {
    let heads = drawn_in(h, table, head);
    heads
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no head {head:?}"))
}

fn clip_at(h: &Window, area: Rect) -> Rect {
    h.output()
        .shapes
        .iter()
        .filter(|one| !matches!(one.shape, Shape::Noop))
        .find(|one| {
            let drawn = one.shape.visual_bounding_rect();
            drawn.is_positive() && area.expand(1.0).contains_rect(drawn)
        })
        .map_or_else(
            || panic!("nothing is painted in {area:?}"),
            |one| one.clip_rect,
        )
}

fn controls_in(h: &Window, table: Table, across: Rangef) -> Vec<(String, Rect)> {
    let mut found: Vec<(String, Rect)> = Vec::new();
    for name in ["Up", "Down", "wins over 1", "wins over 2", "no effect"] {
        let same = h.query_all_by_label(name).map(|node| node.rect());
        let own = same.filter(|rect| across.contains(rect.center().y));
        found.extend(own.map(|rect| (name.to_owned(), rect)));
    }
    for n in table.rules() {
        let name = format!("Remove rule {n}");
        let rect = h.get_by_label(&name).rect();
        found.push((name, rect));
    }
    found
}

#[test]
fn every_arrow_cross_and_tag_of_the_rules_stays_in_view() {
    for (shape, mut h) in every_shape("rules-in-view") {
        let window = h.ctx.content_rect();
        for table in Table::OF_RULES {
            let across = table.see(&mut h);
            let before = controls_in(&h, table, across);
            let rules = table.rules().count();
            assert_eq!(
                before.len(),
                2 * (rules - 1) + 2 * rules,
                "{shape}: {table:?}"
            );
            for (name, rect) in &before {
                let clip = clip_at(&h, *rect).x_range();
                assert!(
                    window.contains_rect(*rect)
                        && clip.min <= rect.left() + 0.5
                        && rect.right() <= clip.max + 0.5,
                    "{shape}: {name} at {rect:?} is cut by {clip:?}"
                );
            }
            wheel(&mut h, egui::vec2(-200.0, 0.0));
            let after = controls_in(&h, table, across);
            assert_eq!(before, after, "{shape}: {table:?} went sideways");
        }
    }
}

#[test]
fn a_rule_is_moved_and_removed_in_a_narrow_window() {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, answers(&world_with_error("")));
    let mut h = rules_window("rules-narrow-press", &Look::light(NARROW, HIGH), prw);
    for (table, name) in [(Table::Pair, "Down"), (Table::Authors, "Remove rule 3")] {
        table.see(&mut h);
        h.query_all_by_label(name).next().unwrap().click();
        h.run_steps(6);
    }
    let seen = seen.lock().unwrap();
    let posts: Vec<&Value> = seen.tool_posts.iter().map(|(_, body)| body).collect();
    assert_eq!(
        posts,
        [
            &json!({"do": "rule.move", "n": 0, "dir": "down"}),
            &json!({"do": "rule.drop", "n": 2}),
        ]
    );
}

fn heads_and_values(table: Table) -> Vec<(&'static str, &'static str)> {
    let rule = |repo, author, level, approval, checks| {
        vec![
            ("Repo", repo),
            ("Author", author),
            ("Review", level),
            ("Approval", approval),
            ("Conflicts", "on"),
            ("Checks", checks),
        ]
    };
    let unused = [("Approval", "–"), ("Conflicts", "–"), ("Checks", "–")];
    match table {
        Table::Pair => [
            &rule("web", "eve", "Full review", "auto", "on")[..],
            &unused,
        ]
        .concat(),
        Table::Authors => {
            let dora = rule("any repo", "dora", "Full review", "manual", "off");
            [&dora[..], &unused].concat()
        }
        Table::Repo => rule("docs", "anyone", "Comments only", "–", "off"),
        Table::BuiltIn => vec![
            ("Repo", "api"),
            ("Auto review", "on"),
            ("Review", "Comments only"),
            ("From", "Repos tab"),
        ],
        Table::Everyone => {
            let mut all = rule("any repo", "anyone", "Comments only", "manual", "on");
            all.push(("From", "Settings › Reviews"));
            all
        }
    }
}

fn is_drawn_as(value: &str, drawn: &str) -> bool {
    let start = drawn.strip_suffix('…');
    drawn == value || start.is_some_and(|start| value.starts_with(start))
}

#[test]
fn every_head_of_the_rules_page_stands_over_its_values() {
    for (shape, mut h) in every_shape("rules-heads") {
        for table in Table::ALL {
            let across = table.see(&mut h);
            for (head, value) in heads_and_values(table) {
                let left = head_in(&h, across, head).ink_left;
                let found: Vec<f32> = painted(&h)
                    .iter()
                    .filter(|text| across.contains(text.rect.center().y))
                    .filter(|text| is_drawn_as(value, &text.words))
                    .map(|text| text.ink_left)
                    .collect();
                assert!(
                    found.iter().any(|x| (x - left).abs() <= 1.0),
                    "{shape}: {table:?}, {head} at {left}, {value:?} at {found:?}"
                );
            }
            if Table::OF_RULES.contains(&table) {
                let order = head_in(&h, across, "Order").ink_left;
                let up = h.query_all_by_label("Up").next().unwrap().rect();
                assert!(up.x_range().contains(order), "{shape}: Order at {order}");
            }
        }
    }
}

#[test]
fn the_tables_of_the_rules_page_share_one_set_of_columns() {
    for (shape, mut h) in every_shape("rules-columns") {
        let across = Table::Pair.see(&mut h);
        let first = ["Review", "Approval", "Conflicts", "Checks"]
            .map(|head| (head, head_in(&h, across, head)));
        let is_one_line = (first[0].1.rect.top() - first[1].1.rect.top()).abs() < 1.0;
        if shape.starts_with("800 px") {
            assert!(!is_one_line, "{shape}: a rule has two lines");
        }
        if shape.ends_with("narrowest section list") {
            assert!(is_one_line, "{shape}: a rule has one line");
        }
        for table in Table::ALL {
            let across = table.see(&mut h);
            let shared = if table == Table::BuiltIn { 1 } else { 4 };
            for (head, own) in &first[..shared] {
                let left = head_in(&h, across, head).ink_left;
                assert!(
                    (left - own.ink_left).abs() <= 0.5,
                    "{shape}: {head} at {} and in {table:?} at {left}",
                    own.ink_left
                );
            }
        }
    }
}

#[test]
fn no_plain_fact_of_the_fixed_rules_has_the_colour_of_a_link() {
    for dark in [false, true] {
        let look = Look {
            dark,
            ..Look::light(WIDE, HIGH)
        };
        let prw = Watching::new()
            .0
            .tool_read_answers(ADDRESS, answers(&world_with_error("")));
        let mut h = rules_window("rules-colours", &look, prw);
        for (table, facts) in [(Table::BuiltIn, REPOS.len()), (Table::Everyone, 7)] {
            let across = table.see(&mut h);
            let page_left = h.get_by_label("+ Add rule").rect().left();
            let link = title_at(&h, "+ Add rule").expect("the link");
            let blue = common::words_ink_in(&h, "+ Add rule", link).expect("its colour");
            let own: Vec<Painted> = painted(&h)
                .into_iter()
                .filter(|text| across.contains(text.rect.center().y))
                .filter(|text| text.rect.left() >= page_left)
                .collect();
            assert!(own.len() >= facts, "{table:?} is drawn");
            for text in own {
                let ink = common::words_ink_in(&h, &text.words, text.rect);
                assert_ne!(ink, Some(blue), "{:?} looks like a link", text.words);
            }
        }
    }
}

#[test]
fn everyones_source_names_its_place_and_shows_whole_on_hover() {
    let mut h = rules_page("rules-source", NARROW);
    let across = Table::Everyone.see(&mut h);
    let place = head_in(&h, across, "Settings › Reviews");
    assert!(!place.cut, "the place is cut at 800 px");
    let whole = "Automatic review switch · Settings › Reviews";
    assert!(h.query_by_label(whole).is_none());
    h.hover_at(place.rect.center());
    h.run_steps(35);
    assert!(h.query_by_label(whole).is_some());
}

fn line_over(h: &Window, field: Rect, page_left: f32) -> f32 {
    fn lines(shape: &Shape, found: &mut Vec<(Rangef, f32)>) {
        match shape {
            Shape::LineSegment { points, stroke } if (points[0].y - points[1].y).abs() < 0.1 => {
                let across = Rangef::new(points[0].x, points[1].x);
                found.push((across, points[0].y + stroke.width / 2.0));
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| lines(shape, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &h.output().shapes {
        lines(&clipped.shape, &mut found);
    }
    found
        .into_iter()
        .filter(|(across, y)| (across.min - page_left).abs() <= 1.0 && *y <= field.top() + 1.0)
        .map(|(_, y)| y)
        .reduce(f32::max)
        .expect("a line over the first rule")
}

#[test]
fn the_author_fields_of_two_rules_stand_apart() {
    for (shape, mut h) in every_shape("rules-apart") {
        for table in Table::OF_RULES {
            table.see(&mut h);
            let fields: Vec<Rect> = table
                .rules()
                .map(|n| format!("Author of rule {n}: a login or a group; empty for anyone"))
                .map(|name| h.get_by_role_and_label(Role::TextInput, &name).rect())
                .collect();
            let page_left = title_at(&h, table.title()).expect("the title").left() - theme::PAD;
            let first = fields[0].top() - line_over(&h, fields[0], page_left);
            assert!(first >= 3.0, "{shape}: {table:?}, the head: {first} px");
            for pair in fields.windows(2) {
                let gap = pair[1].top() - pair[0].bottom();
                assert!(gap >= 3.0, "{shape}: {table:?}, two rules: {gap} px");
            }
        }
    }
}

#[test]
fn a_new_rule_stands_in_the_columns_and_its_hint_belongs_to_it() {
    for (shape, mut h) in every_shape("rules-new") {
        h.state_mut().state.settings.tools.repos.new_rule = Some(RuleDraft::default());
        h.run_steps(6);
        let across = Table::Repo.see(&mut h);
        let one = |words: &str| {
            let found = drawn_in(&h, across, words);
            assert_eq!(found.len(), 1, "{shape}: {words:?}");
            found.into_iter().next().unwrap()
        };
        let (new, orders) = (one("New"), one("orders"));
        assert!(
            (new.ink_left - orders.ink_left).abs() <= 1.0,
            "{shape}: New at {}, orders at {}",
            new.ink_left,
            orders.ink_left
        );
        one("any repo");
        let hint = one("Pick what it changes");
        assert_eq!(
            common::words_ink_in(&h, &hint.words, hint.rect),
            common::words_ink_in(&h, &new.words, new.rect),
        );
        let row = h
            .get_by_role_and_label(Role::ComboBox, "checks of the new rule")
            .rect();
        let builtin = title_at(&h, Table::BuiltIn.title()).expect("the line of Built in");
        let above = hint.rect.top() - row.bottom();
        let below = builtin.top() - hint.rect.bottom();
        assert!(
            below > above,
            "{shape}: {above} px to its row, {below} to Built in"
        );
    }
}

const AUTHOR_2: &str = "Author of rule 2: a login or a group; empty for anyone";
const AUTHOR_NEW: &str = "Author of the new rule";

fn rules_that_change(name: &str, later: Value) -> (Window, Arc<Mutex<Seen>>) {
    let told = |body| Told { ok: true, body };
    let (prw, seen) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, vec![told(world_with_error("")), told(later)]);
    (rules_window(name, &Look::light(1060.0, 1250.0), prw), seen)
}

fn read_again(h: &mut Window) {
    h.state_mut().send_card_action(CardAction::RepoAutoReview {
        repo: "acme/api".into(),
        on: false,
    });
    h.run_steps(6);
}

fn type_in(h: &mut Window, field: &str, words: &str) {
    h.get_by_role_and_label(Role::TextInput, field)
        .scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::TextInput, field).click();
    h.run_steps(2);
    type_on(h, words);
}

fn type_on(h: &mut Window, words: &str) {
    h.event(egui::Event::Text(words.into()));
    h.run_steps(2);
}

fn shown_in(h: &Window, field: &str) -> Option<String> {
    h.get_by_role_and_label(Role::TextInput, field)
        .accesskit_node()
        .value()
}

fn swap_the_first_two_rules(world: &mut Value) {
    let rows = world["rules"]["groups"][0]["rows"].as_array_mut().unwrap();
    rows.swap(0, 1);
    for (n, row) in rows.iter_mut().enumerate() {
        row["n"] = json!(n);
    }
}

#[test]
fn an_author_typed_before_the_rules_moved_goes_to_no_other_rule() {
    let mut swapped = world_with_error("");
    swap_the_first_two_rules(&mut swapped);
    let (mut h, seen) = rules_that_change("rules-moved-while-typing", swapped);
    type_in(&mut h, AUTHOR_2, "a");
    assert_eq!(shown_in(&h, AUTHOR_2).as_deref(), Some("carla"));

    read_again(&mut h);
    assert_eq!(shown_in(&h, AUTHOR_2).as_deref(), Some("eve"));
    type_on(&mut h, "b");
    h.key_press(Key::Tab);
    h.run_steps(4);
    assert_eq!(posted(&seen, ADDRESS), Vec::<Value>::new());
    assert_eq!(shown_in(&h, AUTHOR_2).as_deref(), Some("eve"));

    type_in(&mut h, AUTHOR_2, "c");
    h.key_press(Key::Tab);
    h.run_steps(4);
    let sent = posted(&seen, ADDRESS);
    assert_eq!(sent.len(), 1, "the box takes words again");
    assert_eq!(
        (&sent[0]["n"], &sent[0]["who"]),
        (&json!(1), &json!("evec"))
    );
}

#[test]
fn an_author_typed_while_the_rules_stay_in_place_is_kept_and_saved() {
    let mut api_off = world_with_error("");
    api_off["repos"][0]["on"] = json!(false);
    let (mut h, seen) = rules_that_change("rules-stay-while-typing", api_off);
    type_in(&mut h, AUTHOR_2, "a");

    read_again(&mut h);
    let repos = &h.state().state.settings.tools.repos;
    assert!(!repos.feed.answer.as_ref().unwrap().repos[0].on);
    assert_eq!(shown_in(&h, AUTHOR_2).as_deref(), Some("carla"));
    type_on(&mut h, "b");
    h.key_press(Key::Tab);
    h.run_steps(4);
    let sent = posted(&seen, ADDRESS);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (&sent[0]["n"], &sent[0]["who"]),
        (&json!(1), &json!("carlab"))
    );
}

#[test]
fn escape_in_the_author_of_a_new_rule_puts_the_author_back_and_a_second_one_closes_settings() {
    for (name, author, typed) in [
        ("rules-new-escape-empty", "", "erin"),
        ("rules-new-escape-again", "erin", "a"),
    ] {
        let (mut h, seen) = rules_that_change(name, world_with_error(""));
        let draft = RuleDraft {
            who: author.into(),
            level: "comments".into(),
            ..RuleDraft::default()
        };
        h.state_mut().state.settings.tools.repos.new_rule = Some(draft.clone());
        h.run_steps(4);
        type_in(&mut h, AUTHOR_NEW, typed);
        let shown = shown_in(&h, AUTHOR_NEW);
        assert_eq!(shown, Some(format!("{author}{typed}")), "{name}");

        h.key_press(Key::Escape);
        h.run_steps(4);
        assert!(h.state().on_screen(Pane::Settings), "{name}");
        let new_rule = &h.state().state.settings.tools.repos.new_rule;
        assert_eq!(new_rule.as_ref(), Some(&draft), "{name}");

        h.key_press(Key::Escape);
        h.run_steps(4);
        assert!(!h.state().on_screen(Pane::Settings), "{name}");
        assert_eq!(posted(&seen, ADDRESS), Vec::<Value>::new(), "{name}");
    }
}

#[test]
fn an_author_emptied_in_a_new_rule_comes_back_on_escape_in_the_group_it_had() {
    let (mut h, seen) = rules_that_change("rules-new-escape-emptied", world_with_error(""));
    h.state_mut().state.settings.tools.repos.new_rule = Some(RuleDraft {
        who: "a".into(),
        ..RuleDraft::default()
    });
    h.run_steps(4);
    type_in(&mut h, AUTHOR_NEW, "b");
    for _ in 0..2 {
        h.key_press(Key::Backspace);
        h.run_steps(2);
    }
    assert_eq!(shown_in(&h, AUTHOR_NEW).unwrap_or_default(), "");
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert_eq!(shown_in(&h, AUTHOR_NEW).as_deref(), Some("a"));
    assert_eq!(posted(&seen, ADDRESS), Vec::<Value>::new());
}

struct Scene {
    name: &'static str,
    world: Value,
    new_rule: Option<[&'static str; 2]>,
    table: Table,
}

impl Scene {
    fn all() -> Vec<Scene> {
        let of = |name, table, world| Scene {
            name,
            world,
            new_rule: None,
            table,
        };
        let new = |name, table, repo, who| Scene {
            new_rule: Some([repo, who]),
            ..of(name, table, world_with_error(""))
        };
        vec![
            of("none", Table::Everyone, Self::with_rules(0)),
            of("one", Table::Repo, Self::with_rules(1)),
            of("sixty", Table::Repo, Self::with_rules(60)),
            of("error", Table::Repo, world_with_error("rule 8: billing is not a repo you watch. Add it under Repos, or pick another repo for this rule, so that it can decide something.")),
            of("long", Table::Pair, Self::with_long_names()),
            new("new-repo", Table::Repo, "", ""),
            new("new-author", Table::Authors, "", "erin"),
            new("new-pair", Table::Pair, "web", "erin"),
        ]
    }

    fn with_rules(count: usize) -> Value {
        let mut world = world_with_error("");
        let groups = world["rules"]["groups"].as_array_mut().unwrap();
        let one = groups[2]["rows"][1].clone();
        for group in groups.iter_mut() {
            group["rows"] = json!([]);
        }
        groups[2]["rows"] = (0..count)
            .map(|n| {
                let mut row = one.clone();
                row["n"] = json!(n);
                row["up"] = json!(n > 0);
                row["down"] = json!(n + 1 < count);
                row
            })
            .collect();
        world
    }

    fn with_long_names() -> Value {
        let mut world = world_with_error("");
        let row = &mut world["rules"]["groups"][0]["rows"][0];
        row["repo"] = json!("customer-notification-preferences-service");
        row["who"] = json!("a-group-with-a-very-long-name-of-its-own");
        world["rules"]["fixed"]["repos"][0]["name"] =
            json!("customer-notification-preferences-service");
        world
    }

    fn save(&self, dir: &Path, width: f32, dark: bool) {
        let prw = Watching::new()
            .0
            .tool_read_answers(ADDRESS, answers(&self.world));
        let look = Look {
            size: egui::vec2(width, HIGH),
            pixels: 2.0,
            dark,
        };
        let theme = if dark { "dark" } else { "light" };
        let name = format!("rules-{}-{width}-{theme}", self.name);
        let mut h = rules_window(&name, &look, prw);
        if let Some([repo, who]) = self.new_rule {
            h.state_mut().state.settings.tools.repos.new_rule = Some(RuleDraft {
                repo: repo.into(),
                who: who.into(),
                ..RuleDraft::default()
            });
            h.run_steps(6);
        }
        self.table.see(&mut h);
        let image = h.render().expect("a picture of the rules");
        image.save(dir.join(format!("{name}.png"))).unwrap();
    }
}

fn save_pictures(width: f32, dark: bool) {
    let Some(dir) = std::env::var_os("PRW_PICTURES").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    for scene in Scene::all() {
        scene.save(&dir, width, dark);
    }
}

#[test]
fn rules_table_pictures_narrow_light() {
    save_pictures(NARROW, false);
}

#[test]
fn rules_table_pictures_narrow_dark() {
    save_pictures(NARROW, true);
}

#[test]
fn rules_table_pictures_wide_light() {
    save_pictures(WIDE, false);
}

#[test]
fn rules_table_pictures_wide_dark() {
    save_pictures(WIDE, true);
}
