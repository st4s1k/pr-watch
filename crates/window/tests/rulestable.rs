use crate::common;

use crate::common::Told;
use common::watching::{Watching, REPOS_WORLD};
use eframe::egui::{self, epaint::Shape, Color32, FontFamily, Rect, Role};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::themes::Scheme;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::settings::Section;
use serde_json::{json, Value};
use std::path::PathBuf;

const ADDRESS: &str = "/api/settings/repos";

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

fn open(name: &str, dark: bool, answers: Vec<Told>) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, answers);
    common::watching::fix_clock();
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.json"));
    let _ = std::fs::remove_file(&layout);
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(1060.0, 1250.0))
        .with_render_cursor(false)
        .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    h.run_steps(3);
    h.state_mut().close_pane(Pane::List);
    h.state_mut().close_pane(Pane::Detail);
    h.state_mut().state.settings.section = Section::ReposRules;
    h.state_mut().state.settings.repos_tab = prw_window::settings::ReposTab::Rules;
    h.state_mut().focus_pane(Pane::Settings);
    let scheme: &Scheme = if dark {
        Scheme::pick("darcula", true)
    } else {
        Scheme::default_for(false)
    };
    theme::install(&h.ctx, scheme.palette);
    h.run_steps(8);
    h
}

fn to_rules(h: &mut Harness<'static, App>) {
    let page = egui::pos2(530.0, 625.0);
    common::wheel_until(h, page, "Repo of rule 8", true);
}

fn open_default(name: &str) -> Harness<'static, App> {
    let answers = (0..20)
        .map(|_| Told {
            ok: true,
            body: world_with_error(""),
        })
        .collect();
    open(name, false, answers)
}

#[test]
fn each_rule_group_draws_as_a_table_with_band_head_and_column_heads() {
    let mut h = open_default("rules-groups.json");
    to_rules(&mut h);
    for band in ["Repo + author", "Authors", "Each repo", "Everyone"] {
        assert!(h.query_by_label(band).is_some(), "missing band head {band}");
    }
    let repo_heads: Vec<_> = h.query_all_by_label("Repo").collect();
    assert_eq!(repo_heads.len(), 4, "3 rule tables + built-in table");
    let author_heads: Vec<_> = h.query_all_by_label("Author").collect();
    assert_eq!(author_heads.len(), 3, "3 rule tables");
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
    let mut h = open_default("rules-order.json");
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
    let h = open_default("rules-gaps.json");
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
    let h = open_default("rules-builtin.json");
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
    let mut h = open_default("rules-tags.json");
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
    let mut h = open("rules-draft-err.json", false, answers);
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

fn text_style(h: &Harness<'static, App>, words: &str) -> Option<(FontFamily, Color32)> {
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
    let mut h = open_default("rules-head-font.json");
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
    let mut h = open_default("rules-checks-col.json");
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

fn save_picture(dir: &PathBuf, name: &str, dark: bool) {
    let answers = (0..20)
        .map(|_| Told {
            ok: true,
            body: world_with_error(""),
        })
        .collect();
    let (prw, _) = Watching::new();
    let prw = prw.tool_read_answers(ADDRESS, answers);
    common::watching::fix_clock();
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.json"));
    let _ = std::fs::remove_file(&layout);
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(1000.0, 1210.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    h.run_steps(3);
    h.state_mut().close_pane(Pane::List);
    h.state_mut().close_pane(Pane::Detail);
    h.state_mut().state.settings.section = Section::ReposRules;
    h.state_mut().state.settings.repos_tab = prw_window::settings::ReposTab::Rules;
    h.state_mut().focus_pane(Pane::Settings);
    let scheme: &Scheme = if dark {
        Scheme::pick("darcula", true)
    } else {
        Scheme::default_for(false)
    };
    theme::install(&h.ctx, scheme.palette);
    h.run_steps(8);
    h.drag_at(egui::pos2(968.0, 687.0));
    h.run_steps(2);
    h.hover_at(egui::pos2(968.0, 1150.0));
    h.run_steps(2);
    h.drop_at(egui::pos2(968.0, 1150.0));
    h.run_steps(4);
    h.hover_at(egui::pos2(600.0, 500.0));
    h.run_steps(2);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -600.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    h.run_steps(4);
    h.get_by_label("+ Add rule").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("+ Add rule").click();
    h.run_steps(5);
    let image = h.render().expect("draw rules table picture");
    std::fs::create_dir_all(dir).unwrap();
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

#[test]
fn rules_table_pictures() {
    let Some(dir) = std::env::var_os("PRW_PICTURES").map(PathBuf::from) else {
        return;
    };
    save_picture(&dir, "rules-table-light", false);
    save_picture(&dir, "rules-table-darcula", true);
}
