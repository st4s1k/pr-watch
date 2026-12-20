use crate::common;
use common::{painted, saved, settle, H};

use eframe::egui::accesskit::Role;
use eframe::egui::{self, vec2, Pos2, Rect};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;
use prw_dev::panes::DevCard;
use prw_dev::{drawn, Board, Drawn};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const GAP: f32 = 4.0;
const HALF_KEYS: &[&str] = &["QUEUES", "TOPICS"];

struct TopicsDir(PathBuf);

impl TopicsDir {
    fn new(name: &str) -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("foldindent-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("topics")).unwrap();
        fs::write(
            dir.join("topics/one.md"),
            "# one\n\nNeeds a yes.\n\nState: asking. Opened: 2026-12-01\n",
        )
        .unwrap();
        fs::write(
            dir.join("topics/two.md"),
            "# two\n\nOpen investigation.\n\nState: open. Opened: 2026-12-02\n",
        )
        .unwrap();
        Self(dir)
    }
}

impl Drop for TopicsDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn world() -> Value {
    let mut r = saved();
    r["log"] = json!(["10:00 line one", "10:01 line two"]);
    r["parked"]["tools"] = json!({"rows": [
        {"id": "p1", "day": "12-08 01:00", "title": "Parked item", "why": "waits"}
    ]});
    r["later"]["tools"] = json!({"rows": [
        {"id": "l1", "day": "12-08 01:00", "title": "Later item", "valuable": "later"}
    ]});
    r
}

fn open_board(read: Value, tools: &Path) -> Board {
    let mut b = Board::new(read);
    b.tools = Some(tools.to_path_buf());
    b.log = true;
    b.folded.clear();
    for key in [
        "TOPICS",
        "TOPICS waiting",
        "TOPICS open",
        "TOPICS closed",
        "TOOLS LATER",
        "FEATURES LATER",
        "BUGS LATER",
        "TESTS LATER",
        "REFACTOR LATER",
    ] {
        b.touched.insert(key.into(), false);
    }
    b
}

fn open_all_folds(h: &mut H) {
    for _ in 0..3 {
        let folded: Vec<String> = h.state().folded.iter().cloned().collect();
        if folded.is_empty() {
            break;
        }
        {
            let b = h.state_mut();
            for key in folded {
                b.folded.remove(&key);
                b.touched.insert(key, false);
            }
        }
        settle(h);
        common::tall(h);
    }
}

fn chevrons(h: &H) -> Vec<Rect> {
    h.query_all(By::new().role(Role::DisclosureTriangle))
        .map(|n| n.rect())
        .collect()
}

fn chevron_of(d: &Drawn, all: &[Rect]) -> Rect {
    *all.iter()
        .find(|r| {
            r.min.x >= d.frame.min.x - 1.0
                && r.min.x <= d.frame.min.x + 10.0
                && r.min.y >= d.frame.min.y - 2.0
                && r.max.y <= d.frame.min.y + 30.0
        })
        .unwrap_or_else(|| panic!("no chevron for fold {} in {:?}", d.key, d.frame))
}

fn has_guide(lines: &[([Pos2; 2], f32)], chevron: Rect, body_bottom: f32) -> bool {
    lines.iter().any(|(p, w)| {
        (*w - 1.0).abs() < f32::EPSILON
            && (p[0].x - p[1].x).abs() < f32::EPSILON
            && (p[0].x - chevron.center().x).abs() < 0.5
            && (p[0].y - chevron.max.y).abs() < 1.0
            && (p[1].y - body_bottom).abs() < 2.0
    })
}

fn check_folds(h: &H, label: &str) -> usize {
    let cards: Vec<Drawn> = drawn(&h.ctx)
        .into_iter()
        .filter(|d| !d.key.ends_with(" CHART") && d.key != "NEXT RELEASE")
        .collect();
    let marks = chevrons(h);
    let (_, lines) = painted(h);
    for d in &cards {
        let chevron = chevron_of(d, &marks);
        let half = HALF_KEYS.contains(&d.key.as_str());
        let boxed = d.key.ends_with(" IN FLIGHT");
        if half {
            let want = chevron.min.x + chevron.width() / 2.0 + GAP;
            assert!(
                (d.content.min.x - want).abs() < 0.5,
                "{label} {}: half fold body left {} != {want} (chevron {:?})",
                d.key,
                d.content.min.x,
                chevron
            );
        } else {
            assert!(
                d.content.min.x >= chevron.max.x,
                "{label} {}: body left {} is left of chevron right {} (chevron {:?})",
                d.key,
                d.content.min.x,
                chevron.max.x,
                chevron
            );
            let want = chevron.max.x + GAP;
            assert!(
                (d.content.min.x - want).abs() < 0.5,
                "{label} {}: full fold body left {} != {want} (chevron {:?})",
                d.key,
                d.content.min.x,
                chevron
            );
        }
        let guide = has_guide(&lines, chevron, d.content.max.y);
        if boxed {
            assert!(
                !guide,
                "{label} {}: boxed surface fold must not paint a chevron line",
                d.key
            );
        } else {
            assert!(
                guide,
                "{label} {}: missing 1 px line under chevron {:?} to {}",
                d.key, chevron, d.content.max.y
            );
        }
    }
    cards.len()
}

#[test]
fn every_devboard_pane_fold_indents_past_chevron_with_line() {
    let dir = TopicsDir::new("panes");
    let mut total = 0;
    for pane in DevCard::ALL {
        let b = open_board(world(), &dir.0);
        let mut set_up = false;
        let mut h = Harness::builder()
            .allow_missing_glyphs()
            .with_size(vec2(1000.0, 900.0))
            .with_pixels_per_point(2.0)
            .with_render_cursor(false)
            .build_ui_state(
                move |ui, b: &mut Board| {
                    if !set_up {
                        prw_ui::theme::install(ui.ctx(), &prw_ui::theme::SPRING_NIGHT);
                        prw_dev::fonts::Fonts::install(ui.ctx());
                        egui_extras::install_image_loaders(ui.ctx());
                        set_up = true;
                    }
                    b.tick(ui.ctx(), true);
                    egui::CentralPanel::default().show(ui, |ui| pane.draw(ui, b));
                },
                b,
            );
        h.run_steps(1);
        common::tall(&mut h);
        open_all_folds(&mut h);
        total += check_folds(&h, pane.title());
    }
    assert!(
        total >= 10,
        "expected folds across devboard panes, got {total}"
    );
}

#[test]
fn standalone_board_folds_use_half_only_for_fold_only_bodies() {
    let dir = TopicsDir::new("board");
    let b = open_board(world(), &dir.0);
    let mut h = common::drawn_with_boxes(b, 1000.0);
    open_all_folds(&mut h);
    let count = check_folds(&h, "Board");
    assert!(count >= 15, "expected folds across board, got {count}");
}
