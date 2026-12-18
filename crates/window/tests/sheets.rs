mod framed;
mod guard;
mod listed;
mod painted;
mod picture;
mod sheet;
mod stages;

use egui_kittest::kittest::Queryable;
use framed::{Act, Cut, Stage};
use image::RgbaImage;
use listed::{Listed, KIND_SHEETS};
use painted::Painted;
use picture::{Cell, Picture};
use prw_ui::kit::Catalog;
use prw_ui::themes::Scheme;
use prw_window::pane::Pane;
use sheet::Sheet;
use stages::Stages;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::Path;

fn sheet_ids() -> BTreeSet<&'static str> {
    Sheet::all()
        .iter()
        .map(|sheet| sheet.id)
        .chain(Stages::ids())
        .collect()
}

fn save(folder: Option<&OsString>, id: &str, picture: &RgbaImage) {
    let Some(folder) = folder else {
        return;
    };
    let folder = Path::new(folder);
    std::fs::create_dir_all(folder).unwrap();
    picture.save(folder.join(format!("{id}.png"))).unwrap();
}

mod style_sheets {
    use super::*;

    #[test]
    fn every_listed_component_has_a_sheet() {
        let sheets = sheet_ids();
        let listed = Listed::components();
        let listed_ids: BTreeSet<&str> = listed.iter().map(String::as_str).collect();
        let missing: Vec<&str> = listed_ids.difference(&sheets).copied().collect();
        assert!(missing.is_empty(), "listed with no sheet: {missing:?}");
        let unlisted: Vec<&str> = sheets.difference(&listed_ids).copied().collect();
        assert!(
            unlisted.is_empty(),
            "a sheet the Components list of design-system.md lacks: {unlisted:?}"
        );
        let kit: Vec<&str> = Catalog::toolkit()
            .parts()
            .iter()
            .map(|part| part.id())
            .filter(|id| !listed_ids.contains(id))
            .collect();
        assert!(kit.is_empty(), "UI kit parts with no line: {kit:?}");
        for kind in Listed::control_kinds() {
            let sheet = KIND_SHEETS
                .iter()
                .find(|(named, _)| *named == kind)
                .map(|(_, sheet)| *sheet);
            assert!(
                sheet.is_some_and(|id| sheets.contains(id)),
                "the control kind ({kind}) of controls-list.md has no sheet"
            );
        }
    }

    #[test]
    fn every_sheet_covers_all_14_themes_in_order() {
        let dark: Vec<bool> = Scheme::ALL.iter().map(|scheme| scheme.dark).collect();
        assert_eq!(dark.len(), 14, "14 themes");
        assert!(
            dark[..8].iter().all(|d| *d) && dark[8..].iter().all(|d| !*d),
            "8 dark themes, then 6 light ones"
        );
        let folder = std::env::var_os("PRW_PICTURES");
        let mut painters: Vec<Painted> = Scheme::ALL.iter().map(Painted::new).collect();
        let mut failed = Vec::new();
        for sheet in Sheet::all() {
            match sheet.picture(&mut painters, folder.is_some()) {
                Ok(picture) => {
                    if let Some(picture) = picture {
                        save(folder.as_ref(), sheet.id, &picture);
                    }
                }
                Err(err) => failed.push(err),
            }
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }

    fn cover_stage(name: &str) {
        let folder = std::env::var_os("PRW_PICTURES");
        let stage = Stages::all()
            .into_iter()
            .find(|stage| stage.name == name)
            .unwrap_or_else(|| panic!("no stage {name}"));
        let mut cells: BTreeMap<&str, Vec<Cell>> = BTreeMap::new();
        let mut failed = Vec::new();
        for scheme in Scheme::ALL {
            match stage.shots(scheme, folder.is_some()) {
                Ok(shots) => {
                    for shot in shots {
                        let cut = cells.entry(shot.id).or_default();
                        if let Some(picture) = shot.picture {
                            cut.push(Cell {
                                dark: scheme.dark,
                                picture,
                            });
                        }
                    }
                }
                Err(err) => failed.push(format!("{name} in {}: {err}", scheme.name)),
            }
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
        for (id, cut) in &cells {
            if !cut.is_empty() {
                save(folder.as_ref(), id, &Picture::of(cut));
            }
        }
    }

    #[test]
    fn every_stage_has_its_test() {
        let names: Vec<&str> = Stages::all().iter().map(|stage| stage.name).collect();
        assert_eq!(names, ["tickets", "prs", "running", "chat", "sessions"]);
    }

    #[cfg(feature = "plus")]
    #[test]
    fn the_tickets_sheets_cover_all_14_themes() {
        cover_stage("tickets");
    }

    #[cfg(feature = "plus")]
    #[test]
    fn the_prs_sheets_cover_all_14_themes() {
        cover_stage("prs");
    }

    #[cfg(feature = "plus")]
    #[test]
    fn the_running_sheets_cover_all_14_themes() {
        cover_stage("running");
    }

    #[test]
    fn the_chat_sheets_cover_all_14_themes() {
        cover_stage("chat");
    }

    #[test]
    fn the_sessions_sheets_cover_all_14_themes() {
        cover_stage("sessions");
    }

    fn run_to_cut(
        id: &str,
    ) -> (
        Stage,
        Cut,
        egui_kittest::Harness<'static, prw_window::app::App>,
    ) {
        let stage = Stages::all()
            .into_iter()
            .find(|stage| stage.ids().contains(&id))
            .unwrap_or_else(|| panic!("no stage cuts {id}"));
        let mut harness = stage.open(&Scheme::ALL[0]);
        for act in stage.acts {
            match *act {
                Act::Cut(cut) if cut.id == id => return (stage, cut, harness),
                Act::Cut(_) => {}
                other => stage.step(&mut harness, other).unwrap(),
            }
        }
        panic!("cut {id} not reached");
    }

    #[test]
    fn sessions_row_keeps_live_and_ended_rows_inside_the_sessions_pane() {
        let (_stage, cut, harness) = run_to_cut("sessions-row");
        let pane = harness
            .state()
            .pane_rect(Pane::Sessions)
            .expect("Sessions pane is open");
        let head = harness
            .query_all_by_label_contains("3 live")
            .map(|node| node.rect())
            .find(|rect| pane.contains_rect(*rect))
            .expect("Sessions count line is shown inside Sessions pane");
        for needle in ["web #77", "End session", "Export", "api #209"] {
            let rect = harness
                .query_all_by_label_contains(needle)
                .next()
                .unwrap_or_else(|| panic!("no \"{needle}\" in Sessions"))
                .rect();
            assert!(
            pane.contains_rect(rect) && rect.top() >= head.bottom(),
            "\"{needle}\" ({rect:?}) is clipped outside Sessions body below {head:?} inside {pane:?}"
        );
        }
        let frame = cut.frame(&harness).expect("sessions-row frame");
        assert!(
            frame.top() >= head.bottom() - cut.air - 1.0,
            "sessions-row cut ({frame:?}) reaches above the Sessions rows (head bottom {})",
            head.bottom()
        );
    }

    #[cfg(feature = "plus")]
    #[test]
    fn working_step_sheet_draws_a_running_review_step() {
        let (_stage, cut, harness) = run_to_cut("working-step");
        let working = harness
            .query_all_by_label_contains("reading 4 files · working")
            .next()
            .expect("working-step stage must show a running review step")
            .rect();
        let frame = cut.frame(&harness).expect("working-step frame");
        assert!(
            frame.contains_rect(working),
            "working-step cut ({frame:?}) must contain the working step ({working:?})"
        );
    }

    #[test]
    fn painted_cell_keeps_card_padding_without_shifting_or_clipping_bottom() {
        let scheme = &Scheme::ALL[0];
        let mut painted = Painted::new(scheme);
        let status = Sheet::all()
            .into_iter()
            .find(|sheet| sheet.id == "status")
            .expect("status sheet");
        status
            .picture(std::slice::from_mut(&mut painted), false)
            .unwrap();
        let pad = f32::from(prw_ui::theme::KIT_CARD_PAD);
        let small = f32::from(prw_ui::theme::SMALL_MARGIN);
        let title = painted.label_rect(scheme.name);
        let hover = painted.label_rect("hover");
        let cell = painted.content_rect();
        assert!(
            (title.left() - pad).abs() < 1.0 && (title.top() - pad).abs() < 1.0,
            "title ({title:?}) shifted from card pad ({pad}) inside {cell:?}"
        );
        let bottom_space = cell.bottom() - (hover.bottom() + small);
        assert!(
        bottom_space >= pad - 1.0,
        "bottom space {bottom_space} below hover row ({hover:?} + {small}) in {cell:?} is less than card pad {pad}"
    );
    }

    #[test]
    fn stage_layout_path_isolates_calls_and_processes() {
        let stage = Stages::all().into_iter().next().expect("a stage");
        let scheme = &Scheme::ALL[0];
        let first = stage.layout_path(scheme);
        let second = stage.layout_path(scheme);
        assert_ne!(
            first, second,
            "two Stage::open calls must not share a layout file"
        );
        let pid = std::process::id().to_string();
        assert!(
            first.to_string_lossy().contains(&pid),
            "layout path {} must include process id {pid}",
            first.display()
        );
    }

    #[cfg(feature = "plus")]
    #[test]
    fn a_top_bar_tooltip_stays_outside_detail_header_and_inside_window() {
        let (_stage, _cut, harness) = run_to_cut("tooltip-over-detail");
        let window = harness.ctx.viewport_rect();
        let pane = harness
            .state()
            .pane_rect(Pane::Detail)
            .expect("Detail pane is open");
        let detail_band = eframe::egui::Rect::from_min_max(
            pane.min,
            eframe::egui::Pos2::new(pane.max.x, pane.min.y + prw_ui::theme::HEAD_ROW),
        );
        let tip = harness
            .query_all_by_label_contains("Notifications o")
            .next()
            .expect("the bell's tooltip")
            .rect();
        assert!(
            window.contains_rect(tip),
            "the tooltip ({tip:?}) must stay inside window ({window:?})"
        );
        assert!(
            !tip.intersects(detail_band),
            "the tooltip ({tip:?}) overlaps Detail header ({detail_band:?})"
        );
    }

    #[test]
    fn every_component_and_state_holds_contrast_in_every_theme() {
        guard::check_all_sheets();
    }

    #[cfg(feature = "plus")]
    #[test]
    fn the_tickets_cuts_hold_contrast_in_every_theme() {
        guard::check_stage("tickets");
    }

    #[cfg(feature = "plus")]
    #[test]
    fn the_prs_cuts_hold_contrast_in_every_theme() {
        guard::check_stage("prs");
    }

    #[cfg(feature = "plus")]
    #[test]
    fn the_running_cuts_hold_contrast_in_every_theme() {
        guard::check_stage("running");
    }

    #[test]
    fn the_chat_cuts_hold_contrast_in_every_theme() {
        guard::check_stage("chat");
    }

    #[test]
    fn the_sessions_cuts_hold_contrast_in_every_theme() {
        guard::check_stage("sessions");
    }

    #[test]
    fn guard_catches_low_contrast_in_busy_state_and_allows_disabled_control_inside_busy() {
        let scheme = &Scheme::ALL[0];
        let caught = guard::failures_in(
            scheme,
            "pill",
            "Busy",
            painted::Draw(Box::new(|ui| {
                let t = prw_ui::theme::tokens(ui.ctx());
                ui.label(eframe::egui::RichText::new("Low").color(t.bg));
            })),
        );
        assert!(
            !caught.is_empty(),
            "Busy state must not excuse low contrast on enabled widgets"
        );
        let allowed = guard::failures_in(
            scheme,
            "widget-draft-row",
            "Busy",
            painted::Draw(Box::new(|ui| {
                ui.add_enabled_ui(false, |ui| {
                    let _ = prw_ui::widgets::main_button(ui, "Create it");
                });
            })),
        );
        assert!(
            allowed.is_empty(),
            "disabled button inside Busy maps to Disabled: {allowed:?}"
        );
    }

    #[test]
    fn stages_map_off_path_text_holds_contrast_in_every_theme() {
        let picture: prw_window::stages::Picture = serde_json::from_str(
            r#"{"view": [0, 0, 320, 120],
                "boxes": [{"id": "a", "x": 10, "y": 20, "w": 140, "h": 80,
                           "title": "Skipped step", "notes": ["not taken"], "mark": "off"}],
                "arrows": [{"points": [[150, 60], [300, 60]], "mark": "off",
                            "label": {"x": 225, "y": 50, "anchor": "middle", "lines": ["never"]}}]}"#,
        )
        .expect("a valid picture");
        for scheme in Scheme::ALL {
            let picture = picture.clone();
            let failures = guard::failures_in(
                scheme,
                "stages-map",
                "Normal",
                painted::Draw(Box::new(move |ui| {
                    ui.allocate_ui(eframe::egui::vec2(400.0, 220.0), |ui| {
                        let mut zoom = prw_window::stages::Zoom::default();
                        prw_window::stagesdiagram::Diagram {
                            picture: &picture,
                            zoom: &mut zoom,
                        }
                        .ui(ui);
                    });
                })),
            );
            assert!(failures.is_empty(), "{}", failures.join("\n"));
            let t = &scheme.palette;
            assert!(
                prw_ui::theme::contrast(t.faint, t.bg) < prw_ui::theme::contrast(t.text, t.bg),
                "{}: off-path text stays quieter than the active steps",
                scheme.name
            );
        }
    }

    #[test]
    fn guard_checks_every_framed_button_sheet_and_lists_no_combobox() {
        assert!(
            !guard::box_button_components().contains(&"dropdown"),
            "dropdown uses Role::ComboBox, not Role::Button"
        );
        let scheme = &Scheme::ALL[0];
        for id in [
            "chip",
            "main-button",
            "plain-button",
            "box-button",
            "question",
            "widget-buttons",
            "widget-dialog",
            "widget-switch",
            "widget-jira-comment",
            "widget-draft-row",
        ] {
            let caught = guard::failures_in(
                scheme,
                id,
                "Normal",
                painted::Draw(Box::new(|ui| {
                    let t = prw_ui::theme::tokens(ui.ctx());
                    let (rect, res) = ui.allocate_exact_size(
                        eframe::egui::vec2(72.0, 22.0),
                        eframe::egui::Sense::click(),
                    );
                    res.widget_info(|| {
                        eframe::egui::WidgetInfo::labeled(eframe::egui::Role::Button, true, "Ghost")
                    });
                    ui.painter().rect(
                        rect,
                        prw_ui::theme::corner(),
                        t.bg,
                        eframe::egui::Stroke::NONE,
                        eframe::egui::StrokeKind::Inside,
                    );
                })),
            );
            assert!(
                !caught.is_empty(),
                "{id} must fail the guard when a framed button matches its surface"
            );
        }
    }

    #[test]
    fn slow_repo_row_age_holds_contrast_in_every_theme() {
        for scheme in Scheme::ALL {
            for (state, bg_pick) in [
                ("Plain", "bg"),
                ("Hovered", "hover"),
                ("Selected", "selected"),
            ] {
                let failures = guard::failures_in(
                    scheme,
                    "row-states",
                    state,
                    painted::Draw(Box::new(move |ui| {
                        let t = prw_ui::theme::tokens(ui.ctx());
                        let bg = match bg_pick {
                            "hover" => t.hover,
                            "selected" => t.selected,
                            _ => t.bg,
                        };
                        let (rect, _) = ui.allocate_exact_size(
                            eframe::egui::vec2(280.0, prw_ui::theme::ROW),
                            eframe::egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(rect, 0.0, bg);
                        ui.painter().text(
                            eframe::egui::Pos2::new(rect.left() + 8.0, rect.center().y),
                            eframe::egui::Align2::LEFT_CENTER,
                            "read 12 min ago",
                            prw_ui::theme::regular(prw_ui::theme::BODY),
                            t.muted,
                        );
                    })),
                );
                assert!(failures.is_empty(), "{}", failures.join("\n"));
            }
        }
    }
}
