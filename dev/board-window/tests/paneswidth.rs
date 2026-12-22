use crate::common;
use common::saved;
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Pos2, Rect, Shape};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;
use prw_dev::panes::{ActivityTab, DevCard, SettingsTab};
use prw_dev::reader::done::DoneRow;
use prw_dev::reader::estimate::{CostUnit, Estimate};
use prw_dev::reader::flight::InFlight;
use prw_dev::reader::items::Priority;
use prw_dev::reader::releases::{Blocker, BlockerState, NextRelease};
use prw_dev::reader::runner::State;
use prw_dev::reader::shipping::StageState::{Done, Running, Waits};
use prw_dev::reader::sources::Step;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::Board;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

pub fn rich_snapshot(tools_dir: Option<&PathBuf>) -> Value {
    let mut r = saved();
    r["settings"]["auto_scale_workers"] = json!(true);
    r["settings"]["used_up"] = json!({"Ok": 1700000000});
    r["settings"]["orders"]["mirror"] = json!(false);
    r["shares"] = json!({"Ok": {
        "runner": 40.0,
        "bugs": 25.0,
        "testfix": 15.0,
        "tools": 10.0,
        "refactor": 5.0,
        "others": 5.0
    }});
    r["settings"]["lanes"]["bugs"]["workers"] = json!(1);
    r["runners"]["bugs-2"] = r["runners"]["bugs"].clone();
    common::runner(&mut r, "bugs", |x| {
        x.running = true;
        x.state = State::Building;
    });
    common::runner(&mut r, "bugs-2", |x| {
        x.running = true;
        x.state = State::Building;
    });
    common::flight(&mut r, "queue", |f| {
        let stages = vec![
            Stage::new(StageName::Plan, Done, "1", "m", "ok", 1.0),
            Stage::new(StageName::Build, Running, "2", "m", "editing", 0.5),
            Stage::new(StageName::Check, Waits, "", "", "next", 0.0),
            Stage::new(StageName::Push, Waits, "", "", "later", 0.0),
        ];
        *f = InFlight::Item(Box::new(prw_dev::reader::flight::Flight {
            item: "A long queue item title for narrow layout checks".into(),
            commit: "abc1234".into(),
            pushed: None,
            size: Some(prw_dev::reader::items::Size::L),
            kind: Some(prw_dev::reader::items::Kind::Feature),
            units: Some(2.0),
            usual: Some(1.5),
            stages,
            since: "05:51".into(),
            by: None,
            release_eta: String::new(),
            check_logs: vec![],
            parts: None,
            step: None,
            priority: prw_dev::reader::items::Priority::Urgent,
            earlier: String::new(),
            source: None,
            estimate: None,
        }));
    });
    r["done"]["queue"] = json!({"Ok": [
        DoneRow {
            day: "12-19 10:00".into(),
            title: "First done item".into(),
            sha: "abc1234".into(),
            size: "M".into(),
            priority: Priority::High,
            model: Some("opus".into()),
            effort: Some("medium".into()),
            cost: Some(Estimate {
                source: Step::Api,
                unit: CostUnit::Dollars,
                value: Some(0.42),
                has_fallback: false,
            }),
            ..DoneRow::default()
        },
        DoneRow {
            day: "12-19 09:00".into(),
            title: "Second done item".into(),
            sha: "def5678".into(),
            size: "L".into(),
            priority: Priority::Urgent,
            model: Some("sonnet".into()),
            effort: Some("low".into()),
            cost: Some(Estimate {
                source: Step::Api,
                unit: CostUnit::Dollars,
                value: Some(1.25),
                has_fallback: false,
            }),
            ..DoneRow::default()
        }
    ]});
    r["errors"] = json!({"Ok": {
        "rows": [
            {
                "key": "err-1",
                "when": "10:00",
                "severity": "error",
                "message": "Something broke in a narrow pane",
                "state": "queued",
                "source": "watchdog",
                "link": "",
                "outcome": null
            },
            {
                "key": "err-2",
                "when": "09:30",
                "severity": "warning",
                "message": "Another alert that returned again",
                "state": "came back",
                "source": "watchdog",
                "link": "",
                "outcome": null
            }
        ],
        "counts": {"came_back": 1, "handled_today": 1, "in_progress": 1, "flow": 0},
        "bad": [],
        "none_yet": false,
        "no_new": false,
        "checking": false
    }});
    r["next_release"] = json!(NextRelease {
        latest_tag: "v1.270.0".into(),
        next_tag: "v1.271.0".into(),
        changes: vec!["Add narrow layout support across panes".into()],
        bugs: vec![Blocker {
            id: "b1".into(),
            title: "Blocking bug in narrow pane".into(),
            state: BlockerState::Building,
        }],
        goes_out_by: Some(4_133_694_600),
        ..NextRelease::default()
    });
    if let Some(dir) = tools_dir {
        fs::create_dir_all(dir.join("topics")).unwrap();
        fs::write(
            dir.join("topics/long-topic.md"),
            "# All builds on one real volume, not in an image file\n\nMuted topic summary.\n\nState: asking.\nOpened: 2026-12-18\n",
        )
        .unwrap();
        r["topics"] = serde_json::to_value(prw_dev::topics::open(dir)).unwrap();
    }
    r
}

pub fn draw_card(card: DevCard, width: f32, board: Board) -> Harness<'static, Board> {
    draw_card_high(card, width, 1600.0, board)
}

pub fn draw_card_high(
    card: DevCard,
    width: f32,
    height: f32,
    board: Board,
) -> Harness<'static, Board> {
    let mut set_up = false;
    let mut h = Harness::builder()
        .with_size(egui::vec2(width, height))
        .with_pixels_per_point(2.0)
        .allow_missing_glyphs()
        .build_ui_state(
            move |ui, b: &mut Board| {
                if !set_up {
                    prw_ui::theme::install(ui.ctx(), &prw_ui::theme::SPRING_NIGHT);
                    prw_dev::fonts::Fonts::install(ui.ctx());
                    egui_extras::install_image_loaders(ui.ctx());
                    prw_ui::collision::watch(ui.ctx());
                    set_up = true;
                }
                card.draw(ui, b);
            },
            board,
        );
    h.run_steps(4);
    h
}

pub fn make_board(tools_dir: Option<&PathBuf>, tab: ActivityTab) -> Board {
    let mut b = Board::new(rich_snapshot(tools_dir));
    b.folded.clear();
    b.activity_tab = tab;
    if let Some(dir) = tools_dir {
        b.tools = Some(dir.clone());
    }
    b
}

fn settings_board(tab: SettingsTab) -> Board {
    let mut b = make_board(None, ActivityTab::Runners);
    b.settings_tab = tab;
    b
}

#[test]
fn dev_cards_width_matrix() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("paneswidth-matrix-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for width in [320.0, 480.0, 800.0, 1200.0] {
        for card in DevCard::ALL {
            let boards: Vec<Board> = match card {
                DevCard::BuildActivity => ActivityTab::ALL
                    .map(|tab| make_board(Some(&dir), tab))
                    .into(),
                DevCard::BuildSettings => SettingsTab::ALL.map(settings_board).into(),
                _ => vec![make_board(Some(&dir), ActivityTab::Runners)],
            };
            for board in boards {
                let h = draw_card(card, width, board);
                let frame = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 1600.0));
                prw_ui::collision::assert_no_collisions(&h.ctx, &h.output().shapes, frame);
            }
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn d1_side_panes_keep_right_pad() {
    for width in [377.0, 520.0] {
        for card in [
            DevCard::BuildUsage,
            DevCard::BuildActivity,
            DevCard::BuildAlerts,
            DevCard::BuildSettings,
        ] {
            let h = draw_card(card, width, make_board(None, ActivityTab::Runners));
            let frame = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 1600.0));
            prw_ui::collision::assert_no_collisions(&h.ctx, &h.output().shapes, frame);
            let limit = width - 8.0 + 1.0;
            for (words, vis) in collect_clipped_texts(&h.output().shapes) {
                if words.trim().is_empty() || !vis.is_positive() {
                    continue;
                }
                assert!(
                    vis.right() <= limit,
                    "{card:?} at {width}: text {words:?} ({vis:?}) exceeds right pad {limit}"
                );
            }
            if card == DevCard::BuildSettings {
                for n in h.query_all(By::new().label("Remove step").role(Role::Button)) {
                    assert!(
                        n.rect().right() <= limit,
                        "Remove step at {width} exceeds {limit}: {:?}",
                        n.rect()
                    );
                }
                let foot = h
                    .get_by_label_contains("Plan and Build rows follow this.")
                    .rect();
                assert!(foot.right() <= limit, "foot exceeds {limit}: {foot:?}");
            }
            if card == DevCard::BuildUsage {
                let until = h.get_by_label("spend until").rect();
                assert!(
                    until.right() <= limit,
                    "spend until exceeds {limit}: {until:?}"
                );
            }
        }
    }
}

#[test]
fn d2_activity_share_column_visible() {
    for (width, bars) in [(377.0, false), (520.0, true)] {
        let b = make_board(None, ActivityTab::Runners);
        let h = draw_card(DevCard::BuildActivity, width, b);
        let edge = width - 8.0 + 1.0;
        let head = h
            .query_all_by_label("Share of use")
            .chain(h.query_all_by_label("Share"))
            .next()
            .unwrap_or_else(|| panic!("no share column at {width}"))
            .rect();
        assert!(
            head.right() <= edge,
            "the share head is clipped at {width}: {head:?}"
        );
        let pct_labels: Vec<Rect> = h
            .query_all_by_label_contains("%")
            .map(|n| n.rect())
            .collect();
        assert!(
            pct_labels.len() >= 5,
            "missing share % labels at {width}: {pct_labels:?}"
        );
        let far_right = pct_labels.iter().fold(0.0_f32, |m, r| m.max(r.right()));
        assert!(
            far_right <= edge,
            "Share % overflows the pane of {width}: {far_right}"
        );
        if bars {
            assert!(
                far_right - head.left() >= 100.0,
                "Share column narrower than 100 px at {width}: {} .. {far_right}",
                head.left()
            );
        }
    }
}

#[test]
fn d14_builds_may_use_on_own_row_below_tabs() {
    let h = draw_card(
        DevCard::BuildUsage,
        377.0,
        make_board(None, ActivityTab::Runners),
    );
    let week_tab = h.get_by_role_and_label(Role::Button, "Week").rect();
    let label = h.get_by_label("Builds may use").rect();
    let combo = h.get_by_label("builds may use").rect();
    assert!(
        (label.center().y - combo.center().y).abs() <= 4.0,
        "Builds may use label {label:?} and combo {combo:?} not on same row"
    );
    assert!(
        label.min.y >= week_tab.max.y - 1.0,
        "Builds may use {label:?} not below tabs {week_tab:?}"
    );
}

#[test]
fn d16_settings_billing_link_inside_note_cell() {
    let h = draw_card(
        DevCard::BuildSettings,
        377.0,
        make_board(None, ActivityTab::Runners),
    );
    let billing = h.get_by_label("Billing").rect();
    assert!(billing.left() >= 0.0, "Billing cut at left: {billing:?}");
    assert!(
        billing.right() <= 377.0 - 8.0 + 1.0,
        "Billing overflows right pad: {billing:?}"
    );
    let (texts, _) = common::texts_and_dots(&h);
    let billing_text = texts
        .iter()
        .find(|t| t.words == "Billing")
        .expect("Billing text");
    assert!(
        billing_text.rect.left() >= billing.left() - 1.0
            && billing_text.rect.right() <= billing.right() + 1.0,
        "Billing text clipped: {:?}",
        billing_text.rect
    );
}

fn settings_tab(width: f32, tab: &str) -> Harness<'static, Board> {
    let mut h = draw_card(
        DevCard::BuildSettings,
        width,
        make_board(None, ActivityTab::Runners),
    );
    h.get_by_role_and_label(Role::Tab, tab).click();
    h.run_steps(6);
    h
}

fn pick_face(h: &Harness<'static, Board>, name: &str) -> Rect {
    h.get_by_role_and_label(Role::ComboBox, name).rect()
}

#[test]
fn both_tabbed_panes_show_all_four_tabs_when_narrow() {
    for width in [240.0, 320.0] {
        for (card, tabs) in [
            (
                DevCard::BuildActivity,
                ["Runners", "Jobs", "Sessions", "Released"],
            ),
            (
                DevCard::BuildSettings,
                ["Sources", "Runners", "By size", "Jobs"],
            ),
        ] {
            let h = draw_card(card, width, make_board(None, ActivityTab::Runners));
            let texts = collect_clipped_texts(&h.output().shapes);
            for name in tabs {
                let tab = h.get_by_role_and_label(Role::Tab, name).rect();
                assert!(
                    tab.left() >= 8.0 && tab.right() <= width - 8.0,
                    "{card:?} at {width}: tab {name} is cut: {tab:?}"
                );
                assert!(
                    texts
                        .iter()
                        .any(|(words, seen)| words == name && tab.contains_rect(*seen)),
                    "{card:?} at {width}: tab {name} has no words"
                );
            }
        }
    }
}

#[test]
fn runners_tab_sizes_its_columns_before_by_size_was_open() {
    let h = settings_tab(1200.0, "Runners");
    let name = h.get_by_label("App features").rect();
    let faces = [
        "runner plan model",
        "runner plan effort",
        "runner build model",
        "runner build effort",
        "source runner",
        "runs on runner",
    ]
    .map(|n| pick_face(&h, n));
    assert!(name.right() <= faces[0].left(), "{name:?} under {faces:?}");
    for pair in faces.windows(2) {
        assert!(
            pair[0].right() <= pair[1].left()
                && (pair[0].center().y - pair[1].center().y).abs() < 0.5,
            "one line of a runner holds its menus side by side: {pair:?}"
        );
    }
}

#[test]
fn by_size_tab_sizes_its_columns_before_runners_was_open() {
    let h = settings_tab(640.0, "By size");
    let texts = collect_clipped_texts(&h.output().shapes);
    let review = texts.iter().find(|(words, _)| words == "Review");
    assert!(review.is_some(), "Review is cut: {texts:?}");
    let faces = ["s", "m", "l", "xl"].map(|n| pick_face(&h, &format!("by size plan {n} model")));
    for pair in faces.windows(2) {
        assert!(
            pair[0].right() <= pair[1].left(),
            "the sizes stand side by side: {pair:?}"
        );
    }
    assert!(faces[3].right() <= 640.0 - 8.0, "XL is cut: {faces:?}");
}

fn lanes_done_board() -> Board {
    let mut b = make_board(None, ActivityTab::Runners);
    for key in ["NEXT RELEASE", "ESTIMATES", "FEATURES IN FLIGHT"] {
        b.folded.insert(key.into());
    }
    b
}

#[test]
fn d21_done_used_and_commit_have_8px_gap() {
    let h = draw_card_high(DevCard::Lanes, 1600.0, 2400.0, lanes_done_board());
    let done_frame = common::card(&h, "FEATURES DONE").frame;
    let used_head = h
        .query_all(By::new().label("Used").role(Role::Button))
        .find(|n| done_frame.contains(n.rect().center()))
        .expect("Used header")
        .rect();
    let commit_head = h
        .query_all(By::new().label("Commit").role(Role::Button))
        .find(|n| done_frame.contains(n.rect().center()))
        .expect("Commit header")
        .rect();
    assert!(
        commit_head.left() - used_head.right() >= 7.5,
        "Used {used_head:?} and Commit {commit_head:?} header gap < 8 px"
    );
    let used_cell = h
        .query_all_by_label("$0.42")
        .find(|n| done_frame.contains(n.rect().center()))
        .expect("$0.42 cell")
        .rect();
    let commit_cell = h
        .query_all_by_label("abc1234")
        .find(|n| done_frame.contains(n.rect().center()))
        .expect("abc1234 cell")
        .rect();
    assert!(
        commit_cell.left() - used_cell.right() >= 7.5,
        "Used cell {used_cell:?} and Commit cell {commit_cell:?} gap < 8 px"
    );
}

fn collect_clipped_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
    fn walk(shape: &Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(t) => {
                let rect = t.galley.rect.translate(t.pos.to_vec2());
                out.push((t.galley.text().to_string(), rect.intersect(clip)));
            }
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut out);
    }
    out
}

fn collect_text_positions(
    shapes: &[egui::epaint::ClippedShape],
    out: &mut Vec<(String, f32, Rect)>,
) {
    fn walk(shape: &Shape, out: &mut Vec<(String, f32, Rect)>) {
        match shape {
            Shape::Text(t) => {
                out.push((
                    t.galley.text().to_string(),
                    t.pos.x,
                    t.galley.rect.translate(t.pos.to_vec2()),
                ));
            }
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    for clipped in shapes {
        walk(&clipped.shape, out);
    }
}

#[test]
fn d4_lanes_cells_aligned_to_whole_pixels() {
    let h = draw_card_high(DevCard::Lanes, 1200.0, 2400.0, lanes_done_board());
    let mut texts = Vec::new();
    collect_text_positions(&h.output().shapes, &mut texts);
    let done_frame = common::card(&h, "FEATURES DONE").frame;
    let mut checked = 0usize;
    for (words, pos_x, rect) in texts {
        if done_frame.contains(rect.center())
            && matches!(words.as_str(), "opus" | "medium" | "High" | "M" | "L")
        {
            checked += 1;
            assert!(
                (pos_x - pos_x.round()).abs() < 0.01,
                "cell {words:?} unaligned x={pos_x} ({rect:?})"
            );
        }
    }
    assert!(checked >= 4, "checked too few cells: {checked}");
}

#[test]
fn d12_lanes_and_runners_row_pitch_is_22px() {
    let h_lanes = draw_card_high(DevCard::Lanes, 1200.0, 2400.0, lanes_done_board());
    let r0 = h_lanes.get_by_label_contains("First done item").rect();
    let r1 = h_lanes.get_by_label_contains("Second done item").rect();
    let done_pitch = r1.center().y - r0.center().y;
    assert!(
        (done_pitch - 22.0).abs() <= 0.5,
        "Done table row pitch is {done_pitch}, expected 22.0"
    );

    let h_runners = draw_card(
        DevCard::BuildActivity,
        1200.0,
        make_board(None, ActivityTab::Runners),
    );
    let feat = h_runners.get_by_label("App features").rect();
    let bugs = h_runners.get_by_label("App bugs").rect();
    let runners_pitch = bugs.center().y - feat.center().y;
    assert!(
        (runners_pitch - 22.0).abs() <= 0.5,
        "Runners table row pitch is {runners_pitch}, expected 22.0"
    );
}

#[test]
fn d9_narrow_lanes_drops_minor_columns_and_keeps_title_readable() {
    let b_narrow = lanes_done_board();
    let h_narrow = draw_card_high(DevCard::Lanes, 520.0, 2400.0, b_narrow);
    for gone in ["Model", "Effort", "Est.", "Used"] {
        assert!(
            h_narrow.query_all_by_label(gone).next().is_none(),
            "narrow lanes must drop minor column {gone}"
        );
    }
    assert!(h_narrow.query_all_by_label("Title").next().is_some());
    assert!(h_narrow.query_all_by_label("Priority").next().is_some());
    let queue_frame = common::card(&h_narrow, "FEATURES QUEUE").frame;
    let done_frame = common::card(&h_narrow, "FEATURES DONE").frame;
    for (words, rect) in collect_clipped_texts(&h_narrow.output().shapes) {
        if queue_frame.contains(rect.center()) || done_frame.contains(rect.center()) {
            let body = words.trim_end_matches('…');
            assert!(
                !(words.ends_with('…') && body.chars().count() <= 5),
                "unexpected 3-5 char clipped cell {words:?} in narrow lanes"
            );
        }
    }

    let h_wide = draw_card_high(DevCard::Lanes, 1600.0, 2400.0, lanes_done_board());
    for kept in ["Model", "Effort", "Est.", "Used", "Title", "Priority"] {
        assert!(
            h_wide.query_all_by_label(kept).next().is_some(),
            "wide lanes must keep column {kept}"
        );
    }
}
