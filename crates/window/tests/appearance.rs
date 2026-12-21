use eframe::egui::{self, Role, Theme};
use egui_kittest::{kittest::Queryable, Harness};
use image::{imageops, RgbaImage};
use prw_ui::theme::{self, Palette};
use prw_ui::themes::{self, Mode, Scheme};
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::appearance::Appearance;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::settings::Section;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("worlds/my-prs.json");

fn answered<T>(answer: T) -> Receiver<T> {
    let (send, receive) = mpsc::channel();
    let _ = send.send(answer);
    receive
}

struct Looking {
    read: Option<Appearance>,
    reply: Result<String, String>,
    keeps: Arc<Mutex<Vec<Appearance>>>,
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
        answered(self.reply.clone())
    }

    fn check_now(&self) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        answered(serde_json::from_str::<MyPrs>(WORLD).map_err(|err| err.to_string()))
    }

    fn reviews(&self) -> Receiver<Result<prw_window::reviews::Reviews, String>> {
        mpsc::channel().1
    }

    fn card_action(&self, _action: CardAction) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        mpsc::channel().1
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        mpsc::channel().1
    }

    fn set_setting(&self, _key: String, _value: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        mpsc::channel().1
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn keys(&self) -> Receiver<Result<std::collections::BTreeMap<String, String>, String>> {
        mpsc::channel().1
    }

    fn keep_keys(
        &self,
        _keys: std::collections::BTreeMap<String, String>,
    ) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn welcome(&self) -> Receiver<Result<prw_window::welcome::Welcome, String>> {
        mpsc::channel().1
    }

    fn tickets(
        &self,
        _read: prw_window::tickets::TicketsRead,
    ) -> Receiver<Result<prw_window::tickets::Tickets, String>> {
        mpsc::channel().1
    }

    fn errors(&self) -> Receiver<Result<prw_window::errors::ErrorsAnswer, String>> {
        mpsc::channel().1
    }

    fn acknowledge_errors(
        &self,
        _which: prw_window::errors::Acknowledge,
    ) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn health(&self, _fresh: bool) -> Receiver<Result<prw_window::health::Health, String>> {
        mpsc::channel().1
    }

    fn activity(
        &self,
        _ask: prw_window::activity::ActivityAsk,
    ) -> Receiver<Result<prw_window::activity::ActivityAnswer, String>> {
        mpsc::channel().1
    }

    fn logs(
        &self,
        _ask: prw_window::logs::LogsAsk,
    ) -> Receiver<Result<prw_window::logs::LogsAnswer, String>> {
        mpsc::channel().1
    }

    fn sessions(
        &self,
        _page: usize,
    ) -> Receiver<Result<prw_window::sessions::SessionsAnswer, String>> {
        mpsc::channel().1
    }

    fn session_screen(
        &self,
        _id: String,
        _since: String,
    ) -> Receiver<Result<prw_window::sessions::Screen, String>> {
        mpsc::channel().1
    }

    fn reveal(&self, _reveal: prw_window::errors::Reveal) -> Receiver<Result<String, String>> {
        mpsc::channel().1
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
}

fn open(
    name: &str,
    read: Option<Appearance>,
    reply: Result<String, String>,
    settings: bool,
) -> Opened {
    let keeps = Arc::new(Mutex::new(Vec::new()));
    let prw = Looking {
        read,
        reply,
        keeps: Arc::clone(&keeps),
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

pub(crate) fn sheet_of_themes(draw: impl Fn(&Scheme) -> RgbaImage) -> RgbaImage {
    let (cols, wide, high) = (3u32, 800u32, 450u32);
    let rows = u32::try_from(Scheme::ALL.len())
        .unwrap_or(u32::MAX)
        .div_ceil(cols);
    let mut sheet = RgbaImage::new(cols * wide, rows * high);
    for (i, scheme) in Scheme::ALL.iter().enumerate() {
        let small = imageops::resize(&draw(scheme), wide, high, imageops::FilterType::Triangle);
        let i = u32::try_from(i).unwrap_or(u32::MAX);
        let (x, y) = (i % cols * wide, i / cols * high);
        imageops::overlay(&mut sheet, &small, i64::from(x), i64::from(y));
    }
    sheet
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
