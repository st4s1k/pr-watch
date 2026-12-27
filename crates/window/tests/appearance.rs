use crate::common::answered;
use eframe::egui::{self, Role, Theme};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use image::{imageops, RgbaImage};
use prw_ui::theme::{self, Palette};
use prw_ui::themes::{self, Mode, Scheme};
use prw_window::app::App;
use prw_window::appearance::Appearance;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use prw_window::settings::Section;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("worlds/my-prs.json");

type Held = Arc<Mutex<Vec<Sender<Result<String, String>>>>>;

struct Looking {
    read: Option<Appearance>,
    reply: Result<String, String>,
    keeps: Arc<Mutex<Vec<Appearance>>>,
    held: Option<Held>,
}

impl Prw for Looking {
    fn layout_store(&self, path: std::path::PathBuf) -> Box<dyn prw_window::layout::LayoutStore> {
        Box::new(crate::common::FileLayoutStore(path))
    }

    fn look(&self) -> Receiver<Result<Appearance, String>> {
        match &self.read {
            Some(look) => answered(Ok(look.clone())),
            None => mpsc::channel().1,
        }
    }

    fn keep_look(&self, look: Appearance) -> Receiver<Result<String, String>> {
        self.keeps.lock().unwrap().push(look);
        let Some(held) = &self.held else {
            return answered(self.reply.clone());
        };
        let (send, receive) = mpsc::channel();
        held.lock().unwrap().push(send);
        receive
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        answered(serde_json::from_str::<MyPrs>(WORLD).map_err(|err| err.to_string()))
    }
}

fn look(mode: Mode, dark: &str, light: &str) -> Appearance {
    look_with_motion(mode, dark, light, None)
}

fn look_with_motion(mode: Mode, dark: &str, light: &str, motion: Option<bool>) -> Appearance {
    Appearance {
        mode,
        dark: dark.into(),
        light: light.into(),
        motion,
    }
}

fn layout(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("appearance");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

struct Opened {
    harness: Harness<'static, App>,
    keeps: Arc<Mutex<Vec<Appearance>>>,
}

impl Opened {
    fn palette(&self) -> Palette {
        *theme::tokens(&self.harness.ctx)
    }

    fn keeps(&self) -> Vec<Appearance> {
        self.keeps.lock().unwrap().clone()
    }

    fn pick(&mut self, name: &str, words: &str) {
        self.harness
            .get_by_role_and_label(Role::ComboBox, name)
            .click();
        self.harness.run_steps(3);
        self.harness.get_by_label(words).click();
        self.harness.run_steps(4);
    }

    fn press_theme(&mut self) {
        self.harness
            .get_by_role_and_label(Role::Button, "Theme")
            .click();
        self.harness.run_steps(3);
    }

    fn press_row(&mut self, words: &str) {
        self.harness.get_by_label(words).click();
        self.harness.run_steps(4);
    }

    fn row_is_off(&self, words: &str) -> bool {
        self.harness
            .get_by_label(words)
            .accesskit_node()
            .is_disabled()
    }
}

fn open(
    name: &str,
    read: Option<Appearance>,
    reply: Result<String, String>,
    settings: bool,
) -> Opened {
    open_held(name, read, reply, settings, None)
}

fn open_held(
    name: &str,
    read: Option<Appearance>,
    reply: Result<String, String>,
    settings: bool,
    held: Option<Held>,
) -> Opened {
    let keeps = Arc::new(Mutex::new(Vec::new()));
    let prw = Looking {
        read,
        reply,
        keeps: Arc::clone(&keeps),
        held,
    };
    let layout = layout(name);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(layout, Box::new(prw));
                if settings {
                    app.focus_pane(Pane::Settings);
                    app.state.settings.section = Section::General;
                }
                app
            });
    harness.run_steps(4);
    Opened { harness, keeps }
}

fn ok() -> String {
    "Kept.".into()
}

#[test]
fn the_look_prw_keeps_recolours_the_window() {
    let window = open(
        "recolours.json",
        Some(look(Mode::Dark, "darcula", "latte")),
        Ok(ok()),
        false,
    );
    assert_eq!(window.palette(), themes::DARCULA);
}

#[test]
fn the_window_keeps_its_first_theme_until_the_look_has_come() {
    let window = open("waits.json", None, Ok(ok()), false);
    assert_eq!(window.palette(), theme::SPRING_NIGHT);
}

#[test]
fn system_follows_the_look_of_the_system_it_is_given() {
    let mut window = open(
        "system.json",
        Some(look(Mode::System, "mocha", "latte")),
        Ok(ok()),
        false,
    );
    window.harness.input_mut().system_theme = Some(Theme::Light);
    window.harness.run_steps(3);
    assert_eq!(window.palette(), themes::LATTE, "a light system");
    window.harness.input_mut().system_theme = Some(Theme::Dark);
    window.harness.run_steps(3);
    assert_eq!(window.palette(), themes::MOCHA, "a dark system");
}

#[test]
fn a_light_theme_makes_a_light_window() {
    let window = open(
        "light.json",
        Some(look(Mode::Light, "mocha", "gruvboxlight")),
        Ok(ok()),
        false,
    );
    assert_eq!(window.palette(), themes::GRUVBOX_LIGHT);
    assert!(!window.harness.ctx.global_style().visuals.dark_mode);
}

#[test]
fn a_dark_pick_in_settings_recolours_the_window_and_is_kept_at_once() {
    let mut window = open(
        "pick-dark.json",
        Some(look(Mode::Dark, "springnight", "spring")),
        Ok(ok()),
        true,
    );
    window.pick("Dark theme", "Gruvbox Dark");
    assert_eq!(window.palette(), themes::GRUVBOX_DARK);
    assert_eq!(
        window.keeps(),
        vec![look(Mode::Dark, "gruvboxdark", "spring")],
        "one keep, with the rest of the look as it was"
    );
    for words in ["Save", "Undo"] {
        assert!(
            window.harness.query_by_label(words).is_none(),
            "a look has no {words}"
        );
    }
}

#[test]
fn the_mode_pick_is_kept_and_shows_the_other_side() {
    let mut window = open(
        "pick-mode.json",
        Some(look(Mode::Dark, "springnight", "latte")),
        Ok(ok()),
        true,
    );
    window.pick("Mode", "Light");
    assert_eq!(window.palette(), themes::LATTE);
    assert_eq!(
        window.keeps(),
        vec![look(Mode::Light, "springnight", "latte")]
    );
}

#[test]
fn a_pick_prw_refuses_goes_back_and_says_why() {
    let mut window = open(
        "refused.json",
        Some(look(Mode::Dark, "springnight", "spring")),
        Err("not kept: darkTheme".into()),
        true,
    );
    window.pick("Dark theme", "Darcula");
    assert_eq!(window.palette(), theme::SPRING_NIGHT, "the look before");
    window.harness.get_by_label_contains("not kept: darkTheme");
}

fn open_with_a_menu_pick_in_flight(name: &str) -> (Opened, Held) {
    let held = Held::default();
    let mut window = open_held(
        name,
        Some(look(Mode::Dark, "springnight", "spring")),
        Ok(ok()),
        false,
        Some(Arc::clone(&held)),
    );
    window.press_theme();
    assert!(!window.row_is_off("Darcula"), "no pick is being saved yet");
    window.press_row("Darcula");
    assert_eq!(window.palette(), themes::DARCULA);
    window.press_theme();
    (window, held)
}

#[test]
fn the_theme_menu_is_off_while_a_pick_is_being_saved() {
    let (mut window, _held) = open_with_a_menu_pick_in_flight("menu-busy.json");
    for words in ["Dark", "Gruvbox Dark", "Catppuccin Latte"] {
        assert!(window.row_is_off(words), "{words} waits for the save");
    }
    window.press_row("Gruvbox Dark");
    assert_eq!(
        window.keeps(),
        vec![look(Mode::Dark, "darcula", "spring")],
        "the first pick alone"
    );
    assert_eq!(window.palette(), themes::DARCULA);
}

#[test]
fn the_theme_menu_takes_the_next_pick_once_the_first_is_saved() {
    let (mut window, held) = open_with_a_menu_pick_in_flight("menu-saved.json");
    let answer = held.lock().unwrap().remove(0);
    answer.send(Ok(ok())).unwrap();
    window.harness.run_steps(3);
    assert!(!window.row_is_off("Gruvbox Dark"), "the save is over");
    window.press_row("Gruvbox Dark");
    assert_eq!(
        window.keeps(),
        vec![
            look(Mode::Dark, "darcula", "spring"),
            look(Mode::Dark, "gruvboxdark", "spring"),
        ]
    );
    assert_eq!(window.palette(), themes::GRUVBOX_DARK);
}

#[test]
fn each_list_holds_its_own_sides_themes_only() {
    let mut window = open(
        "lists.json",
        Some(look(Mode::Dark, "springnight", "spring")),
        Ok(ok()),
        true,
    );
    window
        .harness
        .get_by_role_and_label(Role::ComboBox, "Light theme")
        .click();
    window.harness.run_steps(3);
    assert!(window.harness.query_by_label("Catppuccin Latte").is_some());
    assert!(window.harness.query_by_label("Darcula").is_none());
}

fn frame_in(scheme: &Scheme) -> RgbaImage {
    let mode = if scheme.dark { Mode::Dark } else { Mode::Light };
    let name = format!("frame-{}.json", scheme.id);
    let look = look(mode, scheme.id, scheme.id);
    let mut window = open(&name, Some(look), Ok(ok()), false);
    window.harness.render().expect("draw the window")
}

fn theme_tile(scheme: &Scheme, raw: &RgbaImage, wide: u32, high: u32, bar: u32) -> RgbaImage {
    let label = format!(
        "{} \u{b7} {}",
        scheme.name,
        if scheme.dark { "Dark" } else { "Light" }
    );
    let palette = scheme.palette;
    let bar_w = f32::from(u16::try_from(wide).unwrap_or(u16::MAX));
    let bar_h = f32::from(u16::try_from(bar).unwrap_or(u16::MAX));
    let mut header = prw_ui::kit_harness::builder(palette, crate::common::setup)
        .with_size(egui::vec2(bar_w, bar_h))
        .with_render_cursor(false)
        .build_ui(move |ui| {
            let rect = ui.max_rect();
            ui.painter().rect_filled(rect, 0.0, palette.chrome);
            ui.painter().text(
                egui::pos2(rect.left() + 12.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                &label,
                theme::semibold(theme::BODY),
                palette.text,
            );
            let bottom = rect.bottom() - 0.5;
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left(), bottom),
                    egui::pos2(rect.right(), bottom),
                ],
                egui::Stroke::new(1.0, palette.edge),
            );
        });
    header.run_steps(2);
    let strip = header.render().expect("draw theme label");
    let small = imageops::resize(raw, wide, high, imageops::FilterType::Triangle);
    let mut tile = RgbaImage::from_pixel(wide, bar + high, image::Rgba([0x14, 0x17, 0x1e, 255]));
    imageops::overlay(&mut tile, &strip, 0, 0);
    imageops::overlay(&mut tile, &small, 0, i64::from(bar));
    tile
}

pub(crate) fn sheet_of_themes(draw: impl Fn(&Scheme) -> RgbaImage) -> RgbaImage {
    let total = u32::try_from(Scheme::ALL.len()).unwrap_or(u32::MAX);
    let cols = if total.is_multiple_of(3) {
        3u32
    } else if total.is_multiple_of(2) {
        2u32
    } else {
        3u32
    };
    let (wide, high, bar) = (800u32, 450u32, 34u32);
    let tile_h = high + bar;
    let rows = total.div_ceil(cols);
    let bg = image::Rgba([0x14, 0x17, 0x1e, 255]);
    let mut sheet = RgbaImage::from_pixel(cols * wide, rows * tile_h, bg);
    for (i, scheme) in Scheme::ALL.iter().enumerate() {
        let tile = theme_tile(scheme, &draw(scheme), wide, high, bar);
        let i = u32::try_from(i).unwrap_or(u32::MAX);
        let (x, y) = (i % cols * wide, i / cols * tile_h);
        imageops::overlay(&mut sheet, &tile, i64::from(x), i64::from(y));
    }
    sheet
}

#[cfg(target_os = "macos")]
#[test]
fn theme_sheet_labels_every_theme_with_no_transparent_slot() {
    let stub = RgbaImage::from_pixel(40, 20, image::Rgba([80, 90, 100, 255]));
    let sheet = sheet_of_themes(|_| stub.clone());
    let total = u32::try_from(Scheme::ALL.len()).unwrap();
    let cols = if total.is_multiple_of(3) {
        3u32
    } else if total.is_multiple_of(2) {
        2u32
    } else {
        3u32
    };
    let rows = total.div_ceil(cols);
    assert_eq!(cols * rows, total, "every grid slot holds a theme");
    assert_eq!(sheet.dimensions(), (cols * 800, rows * (450 + 34)));
    assert!(
        sheet.pixels().all(|p| p[3] == 255),
        "no transparent pixels or empty slots"
    );
    let first_pixel = *sheet.get_pixel(0, 0);
    let has_label_ink = (0..260).any(|x| (4..30).any(|y| *sheet.get_pixel(x, y) != first_pixel));
    assert!(has_label_ink, "theme header strip renders visible label");
}

#[test]
fn themes_all_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    sheet_of_themes(frame_in)
        .save(Path::new(&folder).join("themes-all.png"))
        .unwrap();
}

#[test]
fn theme_picker_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut window = open(
        "picker.json",
        Some(look(Mode::Dark, "darcula", "latte")),
        Ok(ok()),
        true,
    );
    window
        .harness
        .get_by_role_and_label(Role::ComboBox, "Dark theme")
        .click();
    window.harness.run_steps(3);
    let image = window.harness.render().expect("draw the window");
    std::fs::create_dir_all(&folder).unwrap();
    image
        .save(Path::new(&folder).join("theme-picker.png"))
        .unwrap();
}

#[test]
fn an_answer_of_the_look_reads_with_its_missing_and_unknown_words_as_the_default() {
    let parse = |raw: &str| {
        serde_json::from_str::<prw_answers::look::LookAnswer>(raw)
            .map(|answer| Appearance::from_look(&answer.ui))
    };
    let kept = parse(
        r#"{"ui": {"mode": "light", "darkTheme": "darcula", "lightTheme": "gruvboxlight", "motion": "reduce"}}"#,
    )
    .unwrap();
    assert_eq!(
        kept,
        Appearance {
            motion: Some(true),
            ..look(Mode::Light, "darcula", "gruvboxlight")
        }
    );

    let full = parse(r#"{"ui": {"motion": "full"}}"#).unwrap();
    assert_eq!(full.motion, Some(false));
    assert_eq!(full.with_theme(true, "darcula").motion, Some(false));
    assert_eq!(kept.with_theme(false, "latte").motion, Some(true));

    let nothing = parse(r#"{"ui": {}}"#).unwrap();
    assert_eq!(nothing, Appearance::default());
    assert_eq!(nothing, look(Mode::System, "springnight", "spring"));

    let odd = parse(
        r#"{"ui": {"mode": "auto", "darkTheme": "latte", "lightTheme": "cosmic", "motion": "fast"}}"#,
    )
    .unwrap();
    assert_eq!(
        odd,
        Appearance::default(),
        "a mode, a theme of the other side or a theme this window lacks is the default's"
    );
    assert!(parse("<html>").is_err());
}

fn assert_reduce_animations_toggles(window: &mut Opened) {
    window
        .harness
        .get_by_role_and_label(Role::CheckBox, "Reduce animations")
        .click();
    window.harness.run_steps(3);
    assert_eq!(
        window
            .keeps()
            .last()
            .map(|look| serde_json::to_value(look.to_look()).unwrap()),
        Some(serde_json::json!({
            "mode": "dark",
            "darkTheme": "springnight",
            "lightTheme": "spring",
            "motion": "reduce",
        }))
    );

    window
        .harness
        .get_by_role_and_label(Role::CheckBox, "Reduce animations")
        .click();
    window.harness.run_steps(3);
    assert_eq!(
        window
            .keeps()
            .last()
            .map(|look| serde_json::to_value(look.to_look()).unwrap()),
        Some(serde_json::json!({
            "mode": "dark",
            "darkTheme": "springnight",
            "lightTheme": "spring",
            "motion": "full",
        }))
    );
}

#[test]
fn reduce_animations_checkbox_keeps_reduce_then_full() {
    let mut window = open(
        "reduce-animations.json",
        Some(look_with_motion(
            Mode::Dark,
            "springnight",
            "spring",
            Some(false),
        )),
        Ok(ok()),
        true,
    );
    assert_reduce_animations_toggles(&mut window);
}

#[test]
fn reduce_animations_checkbox_ignores_the_systems_motion() {
    let mut window = open(
        "reduce-animations-system.json",
        Some(look_with_motion(
            Mode::Dark,
            "springnight",
            "spring",
            Some(false),
        )),
        Ok(ok()),
        true,
    );
    window
        .harness
        .state_mut()
        .state
        .settings
        .appearance
        .system_reduced_motion = true;
    window.harness.run_steps(2);
    assert_reduce_animations_toggles(&mut window);
}

#[test]
fn apply_sets_reduced_motion_from_kept_value_or_system() {
    let ctx = egui::Context::default();
    theme::install(&ctx, &theme::SPRING_NIGHT);
    let mut state = prw_window::appearance::AppearanceState::default();

    state.look.motion = Some(true);
    state.system_reduced_motion = false;
    state.apply(&ctx);
    assert!(theme::reduced_motion(&ctx));
    assert_eq!(ctx.style_of(Theme::Dark).animation_time, 0.0);

    state.look.motion = None;
    state.system_reduced_motion = true;
    state.apply(&ctx);
    assert!(theme::reduced_motion(&ctx));

    state.look.motion = Some(false);
    state.system_reduced_motion = true;
    state.apply(&ctx);
    assert!(!theme::reduced_motion(&ctx));
    assert!(ctx.style_of(Theme::Dark).animation_time > 0.0);
}

#[test]
fn reduce_animations_general_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    std::fs::create_dir_all(&folder).unwrap();
    for (name, mode) in [
        ("general-dark.png", Mode::Dark),
        ("general-light.png", Mode::Light),
    ] {
        let mut window = open(
            name,
            Some(look(mode, "springnight", "spring")),
            Ok(ok()),
            true,
        );
        let image = window.harness.render().expect("draw the window");
        image.save(Path::new(&folder).join(name)).unwrap();
    }
}

#[test]
fn a_look_is_kept_as_the_three_words_prw_checks() {
    let body = serde_json::to_value(look(Mode::System, "mocha", "latte").to_look()).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"mode": "system", "darkTheme": "mocha", "lightTheme": "latte"})
    );
}

#[cfg(feature = "plus")]
fn shape_fill(shape: &egui::Shape, inner: egui::Rect, width: f32) -> Option<egui::Color32> {
    match shape {
        egui::Shape::Vec(items) => items
            .iter()
            .rev()
            .find_map(|item| shape_fill(item, inner, width)),
        egui::Shape::Rect(rect)
            if rect.fill.a() == 255
                && rect.rect.contains_rect(inner)
                && (rect.rect.width() - width).abs() <= 2.0 =>
        {
            Some(rect.fill)
        }
        _ => None,
    }
}

#[cfg(feature = "plus")]
fn panel_fill(harness: &Harness<'static, App>, pane: Pane) -> egui::Color32 {
    let rect = harness
        .state()
        .pane_rect(pane)
        .unwrap_or_else(|| panic!("{pane:?} is not open"));
    let inner = rect.shrink(2.0);
    harness
        .output()
        .shapes
        .iter()
        .rev()
        .find_map(|clipped| shape_fill(&clipped.shape, inner, rect.width()))
        .unwrap_or_else(|| panic!("no fill rect for {pane:?} ({rect:?})"))
}

#[cfg(feature = "plus")]
#[test]
fn repos_list_and_detail_paint_distinct_surfaces_in_light_and_dark_themes() {
    for (id, mode, dark) in [
        ("light", Mode::Light, false),
        ("oceanbreezelight", Mode::Light, false),
        ("darcula", Mode::Dark, true),
    ] {
        let scheme = Scheme::pick(id, dark);
        let palette = scheme.palette;
        let mut window = open(
            &format!("surfaces-{id}.json"),
            Some(look(mode, id, id)),
            Ok(ok()),
            false,
        );
        window.harness.state_mut().frame.move_tool(
            prw_window::tool::Tool::Repos,
            prw_window::slot::Slot::LeftTop,
            0,
        );
        window
            .harness
            .state_mut()
            .frame
            .open_tool(prw_window::tool::Tool::Repos);
        window
            .harness
            .state_mut()
            .frame
            .open_tool(prw_window::tool::Tool::Detail);
        window.harness.run_steps(4);
        assert_eq!(
            panel_fill(&window.harness, Pane::Sidebar),
            palette.side,
            "{}: Repos uses side",
            scheme.name
        );
        assert_eq!(
            panel_fill(&window.harness, Pane::List),
            palette.bg,
            "{}: My PRs list uses bg",
            scheme.name
        );
        assert_eq!(
            panel_fill(&window.harness, Pane::Detail),
            palette.panel,
            "{}: Detail uses panel",
            scheme.name
        );
        if !dark {
            assert_ne!(palette.side, palette.bg);
            assert_ne!(palette.bg, palette.panel);
            assert_ne!(palette.side, palette.panel);
        }
        if id == "oceanbreezelight" {
            assert_eq!(palette.bg, egui::Color32::from_rgb(0xf4, 0xf9, 0xfd));
            window.harness.state_mut().state.jira_signed_in = true;
            window
                .harness
                .state_mut()
                .set_view(prw_window::mainview::MainView::MyTickets);
            window.harness.run_steps(4);
            assert_eq!(
                panel_fill(&window.harness, Pane::Tickets),
                palette.bg,
                "Ocean Breeze Light My tickets uses #f4f9fd page ground"
            );
        }
    }
}

fn bars(harness: &Harness<'static, App>, modal: egui::Rect) -> Vec<egui::Rect> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill != egui::Color32::TRANSPARENT
                    && shape.rect.width() <= 12.0
                    && shape.rect.height() >= 40.0
                    && shape.rect.right() <= modal.right() + 1.0
                    && shape.rect.left() >= modal.right() - 24.0 =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_scroll_bar_keeps_its_lane_clear_of_the_controls_and_the_close_mark() {
    let keeps = Arc::new(Mutex::new(Vec::new()));
    let prw = Looking {
        read: Some(look(Mode::Dark, "springnight", "spring")),
        reply: Ok(ok()),
        keeps,
        held: None,
    };
    let layout = layout("scroll-lane.json");
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1000.0, 400.0))
            .with_render_cursor(false)
            .build_eframe(move |_cc| {
                let mut app = App::new(layout, Box::new(prw));
                app.focus_pane(Pane::Settings);
                app.state.settings.section = Section::General;
                app
            });
    harness.run_steps(6);
    let modal = harness.state().pane_rect(Pane::Settings).unwrap();
    let close = harness.get_by_role_and_label(Role::Button, "Close").rect();
    let resting = bars(&harness, modal);
    assert!(!resting.is_empty(), "no bar at rest in {modal:?}");
    let spot = resting[0].center();
    harness.hover_at(spot);
    harness.run_steps(8);
    let hovered = bars(&harness, modal);
    assert!(
        hovered.iter().any(|bar| bar.width() > resting[0].width()),
        "the bar widens on hover: {resting:?} then {hovered:?}"
    );
    let left = hovered
        .iter()
        .map(egui::Rect::left)
        .fold(f32::MAX, f32::min);
    let top = hovered.iter().map(egui::Rect::top).fold(f32::MAX, f32::min);
    assert!(
        top >= close.bottom(),
        "bar {top} starts under the close mark {close:?}"
    );
    let pad = harness.ctx.global_style().spacing.button_padding.x;
    let controls = [Role::CheckBox, Role::TextInput, Role::ComboBox]
        .into_iter()
        .flat_map(|role| {
            harness
                .query_all_by_role(role)
                .map(move |node| (role, node.rect()))
        })
        .filter(|(_, rect)| {
            modal.contains_rect(*rect)
                && rect.top() >= close.bottom()
                && rect.top() < modal.bottom()
        });
    for (role, rect) in controls {
        let right = if role == Role::ComboBox {
            rect.right() - pad
        } else {
            rect.right()
        };
        assert!(
            right <= left + 0.5,
            "control {role:?} {rect:?} (edge {right}) runs under the bar at {left}"
        );
    }
}
