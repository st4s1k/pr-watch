use egui::{vec2, Context, Ui};
use prw_ui::kit::{
    Catalog, CatalogError, Fixture, Part, PartKind, PartState, PartStates, StateEntry,
};
use prw_ui::theme::{self, SPRING_NIGHT};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

fn set_up(ctx: &Context) {
    prw_ui::kit_harness::semibold_as_regular(ctx);
    egui_extras::install_image_loaders(ctx);
}

const REGISTERED_DRAWING_ITEMS: &[(&str, &str)] = &[
    ("area.rs::under", "area-under"),
    ("area.rs::between", "area-under"),
    ("buttonpopup.rs::under", "load-panel"),
    ("buttonpopup.rs::frame", "load-panel"),
    ("chatbutton.rs::show", "chat-button"),
    ("chatbutton.rs::show_when", "chat-button"),
    ("chatbutton.rs::allocate_bare", "chat-button"),
    ("chatbutton.rs::paint_bare", "chat-button"),
    ("codeblock.rs::show", "code-block"),
    ("draftrow.rs::show", "widget-draft-row"),
    ("factdot.rs::show", "widget-draft-row"),
    ("controls.rs::button", "plain-button"),
    ("controls.rs::field", "text-field"),
    ("controls.rs::image_button", "plain-button"),
    ("controls.rs::button_face", "plain-button"),
    ("controls.rs::plain_button", "plain-button"),
    ("controls.rs::row_button", "row-button"),
    ("controls.rs::quiet_button", "quiet-button"),
    ("controls.rs::menu_item", "menu"),
    ("controls.rs::menu_item_checked", "menu"),
    ("controls.rs::word_button", "row-button"),
    ("controls.rs::walk", "walk-button"),
    ("controls.rs::green_face", "plain-button"),
    ("controls.rs::hand_button", "plain-button"),
    ("controls.rs::toggle_face", "plain-button"),
    ("controls.rs::pill_face", "dropdown"),
    ("controls.rs::chevron_face", "dropdown"),
    ("controls.rs::flat_chevron_face", "dropdown"),
    ("controls.rs::key_face", "plain-button"),
    ("controls.rs::box_button", "box-button"),
    ("controls.rs::danger_button", "danger-button"),
    ("controls.rs::close_mark", "close-mark"),
    ("controls.rs::close_mark_in", "close-mark"),
    ("dialogfoot.rs::show", "dialog-foot"),
    ("dialogfoot.rs::show_holding_cancel", "dialog-foot"),
    ("controls.rs::switch", "board-switch"),
    ("controls.rs::checkbox", "checkbox"),
    ("controls.rs::checkbox_label", "checkbox"),
    ("controls.rs::info_icon", "icon"),
    ("widgets.rs::info_icon", "icon"),
    ("controls.rs::dropdown_with", "dropdown"),
    ("controls.rs::dropdown_face", "dropdown"),
    ("controls.rs::pick_response", "dropdown"),
    ("controls.rs::pick_face", "dropdown"),
    ("controls.rs::pick_inked", "dropdown"),
    ("controls.rs::web_link", "web-link"),
    ("controls.rs::dot", "status-dot"),
    ("controls.rs::line_dot", "status-dot"),
    ("controls.rs::raw_dot", "status-dot"),
    ("controls.rs::breathing_dot", "status-dot"),
    ("controls.rs::paint_breathing_dot", "status-dot"),
    ("icons.rs::paint", "icon"),
    ("icons.rs::image", "icon"),
    ("inline.rs::draw", "inline-pieces"),
    ("codespan.rs::label", "inline-pieces"),
    ("codespan.rs::show", "inline-pieces"),
    ("codespan.rs::paint_boxes", "inline-pieces"),
    ("parts.rs::facts", "facts"),
    ("parts.rs::pill", "pill"),
    ("parts.rs::pill_link", "pill"),
    ("parts.rs::pill_within", "pill"),
    ("parts.rs::callout", "callout"),
    ("parts.rs::quiet", "quiet-text"),
    ("parts.rs::cut", "cut-text"),
    ("parts.rs::grid", "facts-grid"),
    ("parts.rs::grid_least", "facts-grid"),
    ("parts.rs::row", "facts-grid"),
    ("parts.rs::grip", "log-box"),
    ("parts.rs::log_box", "log-box"),
    ("dialog.rs::modal", "question"),
    ("dialog.rs::sized", "question"),
    ("question.rs::body", "question"),
    ("tablist.rs::show", "chat-tab"),
    ("tabs.rs::show", "chat-tab"),
    ("tabs.rs::show_enabled", "chat-tab"),
    ("tabs.rs::show_with_extra", "chat-tab"),
    ("tabs.rs::show_with_labels", "chat-tab"),
    ("question.rs::show", "question"),
    ("spin.rs::spinner", "spinner"),
    ("spin.rs::paint", "spinner"),
    ("tables.rs::inset", "table-parts"),
    ("tables.rs::head_cell", "table-parts"),
    ("tables.rs::builder", "table-parts"),
    ("tables.rs::striped", "table-parts"),
    ("tables.rs::row_strip", "table-parts"),
    ("tables.rs::row_tint", "table-parts"),
    ("tables.rs::row_bar", "table-parts"),
    ("usage.rs::figures", "figures"),
    ("usage.rs::swatch", "swatch"),
    ("usage.rs::legend", "legend"),
    ("usage.rs::chart_pick", "chart-pick"),
    ("daychart.rs::show", "day-chart"),
    ("fivehourchart.rs::show", "five-hour-chart"),
    ("gatecontrols.rs::numeric", "gate-controls"),
    ("gatecontrols.rs::slider", "gate-controls"),
    ("gatecontrols.rs::row_control", "gate-controls"),
    ("gatecontrols.rs::grid", "gate-controls"),
    ("gatecontrols.rs::rows", "gate-controls"),
    ("weekchart.rs::dashed_line", "week-chart"),
    ("weekchart.rs::day_limits", "week-chart"),
    ("weekchart.rs::show", "week-chart"),
    ("weekchart.rs::on_axis", "week-chart"),
    ("widgets.rs::caret", "caret"),
    ("widgets.rs::caret_coloured", "caret"),
    ("widgets.rs::mark", "row-mark"),
    ("widgets.rs::raw_mark", "row-mark"),
    ("widgets.rs::dot", "dot"),
    ("widgets.rs::raw_dot", "dot"),
    ("widgets.rs::badge", "badge"),
    ("widgets.rs::badge_on", "badge"),
    ("widgets.rs::switch", "switch"),
    ("widgets.rs::switch_on_chrome", "switch"),
    ("widgets.rs::icon_button", "icon-button"),
    ("widgets.rs::icon_button_tip", "icon-button"),
    ("widgets.rs::icon_button_sized", "icon-button"),
    ("widgets.rs::icon_button_ready", "icon-button"),
    ("widgets.rs::chrome_icon_button", "icon-button"),
    ("widgets.rs::chrome_button_high", "box-button"),
    ("widgets.rs::chip", "chip"),
    ("widgets.rs::link", "link"),
    ("widgets.rs::muted_link", "link"),
    ("widgets.rs::back_link", "link"),
    ("widgets.rs::stop_link", "link"),
    ("widgets.rs::main_button", "main-button"),
    ("widgets.rs::main_button_high", "main-button"),
    ("stepbar.rs::step_bar", "step-bar"),
    ("stripebutton.rs::show", "stripe-button"),
    ("surfaceview.rs::show", "widget-buttons"),
    ("widgets.rs::fold_header", "fold-header"),
    ("widgets.rs::setting_fold", "fold-header"),
    ("widgets.rs::setting_fold_with", "fold-header"),
    ("widgets.rs::group_fold", "group-fold"),
    ("summaryfold.rs::body", "summary-fold"),
    ("summaryfold.rs::show", "summary-fold"),
    ("summaryfold.rs::summary_fold", "summary-fold"),
    ("widgets.rs::head_ground", "fold-header"),
    ("widgets.rs::story_band", "story-head"),
    ("widgets.rs::story_header", "story-head"),
    ("widgets.rs::selectable", "selectable-text"),
    ("widgets.rs::selectable_wrap", "selectable-text"),
    ("widgets.rs::chosen", "selectable-text"),
    ("widgets.rs::picked_line", "selectable-text"),
    ("widgets.rs::status_in", "status"),
    ("widgets.rs::status", "status"),
    ("widgets.rs::tooltip", "tooltip"),
    ("widgets.rs::disabled_tooltip", "tooltip"),
    ("labelplate.rs::backdrop", "label-plate"),
    ("labelplate.rs::paint", "label-plate"),
    ("loadmeter.rs::show_with", "load-meter"),
    ("loadmeter.rs::draw", "load-meter"),
    ("loadmeter.rs::draw_with", "load-meter"),
    ("loadpanel.rs::show", "load-panel"),
    ("gatecontrols.rs::custom_row", "gate-controls"),
    ("usagepanel.rs::hover_grid", "usage-panel"),
    ("usagepanel.rs::week_interactive", "usage-panel"),
    ("usagepanel.rs::show", "usage-panel"),
];

const NON_VISUAL_HELPERS: &[&str] = &[
    "chatbutton.rs::name",
    "collision.rs::assert_no_collisions",
    "collision.rs::check",
    "collision.rs::watch",
    "controls.rs::breath_alpha",
    "controls.rs::colour",
    "controls.rs::face_width",
    "controls.rs::widest_face",
    "controls.rs::sized",
    "controls.rs::toggle_face_around",
    "density.rs::is_compact",
    "density.rs::is_wide",
    "density.rs::of",
    "density.rs::of_ui",
    "dialogfoot.rs::main",
    "dialogfoot.rs::danger",
    "dialogfoot.rs::boxed",
    "dialogfoot.rs::icon",
    "dialogfoot.rs::enabled",
    "dialogfoot.rs::newly_shown",
    "parts.rs::fact",
    "parts.rs::text_width",
    "parts.rs::pill_width",
    "parts.rs::pill_width_busy",
    "parts.rs::time_tail",
    "parts.rs::code_job",
    "codespan.rs::new",
    "codespan.rs::plain",
    "codespan.rs::code",
    "codespan.rs::text_len",
    "codespan.rs::finish",
    "codespan.rs::backticks",
    "codespan.rs::from_backticks",
    "codespan.rs::text",
    "codespan.rs::marks",
    "codespan.rs::width",
    "codespan.rs::layout",
    "widgets.rs::busy_faded",
    "widgets.rs::pending",
    "widgets.rs::refused",
    "parts.rs::fill",
    "question.rs::framed",
    "tables.rs::bar_gap",
    "tables.rs::hovered_row",
    "tables.rs::set_hovered_row",
    "usage.rs::keep_beside",
    "usage.rs::keep_beside_list",
    "usage.rs::line",
    "usage.rs::dashed",
    "usage.rs::dotted",
    "usage.rs::ring",
    "usage.rs::band",
    "usage.rs::stepped",
    "widgets.rs::truncated",
    "tabs.rs::of",
    "tabs.rs::is_dim",
    "stepbar.rs::step_parts",
    "stripebutton.rs::plain",
    "stripebutton.rs::violet",
    "stripebutton.rs::badge_rect",
    "stripebutton.rs::label_left",
    "stripebutton.rs::labelled_width",
    "surface.rs::offers_act",
    "surface.rs::words",
    "widgets.rs::badge_width",
    "widgets.rs::status_width",
    "weekchart.rs::percent",
    "weekchart.rs::inset_floor",
    "weekchart.rs::axis_width",
    "weekchart.rs::week_line_width",
    "weekchart.rs::daily_ladder",
    "usagepanel.rs::word",
    "usagepanel.rs::from_word",
    "usagepanel.rs::week_legend",
    "dayscale.rs::runs",
    "dayscale.rs::hundred",
    "dayscale.rs::plain",
    "dayscale.rs::floor",
    "dayscale.rs::y_marks",
    "dayscale.rs::step",
    "fivehourchart.rs::pace_tone",
    "gatecontrols.rs::tenth",
    "gatecontrols.rs::snap",
    "widgets.rs::record_header",
    "widgets.rs::picked_shape",
    "widgets.rs::picked_shape_in",
    "widgets.rs::radio_ink",
    "widgets.rs::rounded_path",
    "labelplate.rs::bounds",
    "loadmeter.rs::fix",
    "loadmeter.rs::from_palette",
    "loadmeter.rs::cells",
    "loadmeter.rs::colour_in",
    "loadmeter.rs::tip",
    "loadmeter.rs::top",
    "loadmeter.rs::limit_from",
    "loadmeter.rs::config",
    "loadmeter.rs::cells_width",
    "loadmeter.rs::text_width",
    "loadmeter.rs::width",
    "loadmeter.rs::cores_width",
    "loadpanel.rs::new",
    "loadpanel.rs::without_builds",
    "loadreading.rs::read_with",
    "loadreading.rs::parse",
    "loadreading.rs::cpu_of_all",
    "memory.rs::of",
    "memory.rs::words",
    "memory.rs::parse",
    "memory.rs::read_with",
    "memory.rs::free",
    "nameandnote.rs::fit",
    "dialog.rs::list",
    "dialog.rs::list_viewport",
    "dialog.rs::max_width",
    "dialog.rs::room",
    "procs.rs::parse",
    "procs.rs::parse_with_folders",
    "widgets.rs::focus_visible",
    "widgets.rs::focus_ring",
    "widgets.rs::focus_if",
    "procs.rs::cpu",
    "procs.rs::by_cpu",
    "procs.rs::rest_by_cpu",
    "procs.rs::by_memory",
    "procs.rs::ours",
    "tabs.rs::hidden_news",
    "tabs.rs::shown",
    "space.rs::parse",
    "space.rs::used",
    "splitrow.rs::align",
    "splitrow.rs::button_w",
    "splitrow.rs::gap",
    "splitrow.rs::icon_button_w",
    "splitrow.rs::label_w",
    "splitrow.rs::link_w",
    "widgets.rs::link_words",
    "splitrow.rs::main_button_w",
    "stepbar.rs::colour",
    "splitrow.rs::min_height",
    "splitrow.rs::show",
    "splitrow.rs::single",
    "splitrow.rs::small_w",
    "splitrow.rs::sum_w",
    "splitrow.rs::switch_w",
    "splitrow.rs::text_w",
    "splitrow.rs::wrap",
    "kit_harness.rs::builder",
    "kit_harness.rs::semibold_as_regular",
    "whole.rs::of",
    "whole.rs::unsigned",
    "whole.rs::count",
    "wholefacts.rs::of",
    "wholefacts.rs::first_width",
    "weburl.rs::is_allowed",
    "weburl.rs::open",
];

fn public_fns_in_ui() -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let skip = [
        "lib.rs",
        "theme.rs",
        "themes.rs",
        "kit.rs",
        "kitparts.rs",
        "fonts.rs",
    ];
    let mut found = BTreeSet::new();
    for entry in fs::read_dir(&dir).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.path().extension().is_none_or(|e| e != "rs") || skip.contains(&name.as_str()) {
            continue;
        }
        let text = fs::read_to_string(entry.path()).unwrap();
        for line in text.lines() {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("pub fn ") {
                let fn_name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !fn_name.is_empty() {
                    found.insert(format!("{name}::{fn_name}"));
                }
            }
        }
    }
    found
}

#[test]
fn every_toolkit_part_gives_five_states_or_valid_reasons() {
    let parts = prw_ui::kitparts::all();
    let expected_count = parts.len();
    let mut catalog = Catalog::new();
    for part in parts {
        let id = part.id();
        if let Err(err) = catalog.try_register(part) {
            panic!("toolkit part `{id}` failed to register: {err:?}");
        }
    }
    assert_eq!(Catalog::toolkit().parts().len(), expected_count);
    assert!(!catalog.parts().is_empty(), "toolkit catalog has parts");

    for part in catalog.parts() {
        let id = part.id();
        assert!(!id.is_empty(), "part has non-empty id");
        assert!(!part.title().is_empty(), "{id} has a title");
        assert!(!part.note().is_empty(), "{id} has a note");
        for dep in part.made_of() {
            assert!(
                catalog.by_id(dep).is_some(),
                "{id} made_of target `{dep}` is not registered"
            );
            let users: Vec<&str> = catalog.part_of(dep).iter().map(|u| u.id()).collect();
            assert!(
                users.contains(&id),
                "part_of({dep}) must contain {id}, got {users:?}"
            );
        }
        let places = part.places();
        let unique: BTreeSet<&str> = places.iter().copied().collect();
        assert_eq!(unique.len(), places.len(), "{id} names a place twice");
        assert!(
            places.iter().all(|place| !place.is_empty()),
            "{id} has an empty place"
        );
    }

    let registered: BTreeMap<&str, &str> = REGISTERED_DRAWING_ITEMS.iter().copied().collect();
    let helpers: BTreeSet<&str> = NON_VISUAL_HELPERS.iter().copied().collect();
    for (item, part_id) in &registered {
        assert!(
            catalog.by_id(part_id).is_some(),
            "registered item `{item}` points at missing part `{part_id}`"
        );
    }

    let actual = public_fns_in_ui();
    for item in &actual {
        assert!(
            registered.contains_key(item.as_str()) || helpers.contains(item.as_str()),
            "public drawing item `{item}` is not registered in the UI kit catalog or helper list"
        );
    }
}

struct EmptyPart;

impl Part for EmptyPart {
    fn id(&self) -> &'static str {
        "empty-part"
    }

    fn title(&self) -> &'static str {
        "Empty part"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Has no shown states."
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Lacks("None. Test."),
            hover: StateEntry::Lacks("None. Test."),
            disabled: StateEntry::Lacks("None. Test."),
            busy: StateEntry::Lacks("None. Test."),
            error: StateEntry::Lacks("None. Test."),
        }
    }

    fn draw(&self, _ui: &mut Ui, _state: PartState, _fixture: &mut Fixture) {}
}

struct BadReasonPart;

impl Part for BadReasonPart {
    fn id(&self) -> &'static str {
        "bad-reason"
    }

    fn title(&self) -> &'static str {
        "Bad reason"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Missing None prefix."
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("No hover."),
            disabled: StateEntry::Lacks("None. Static."),
            busy: StateEntry::Lacks("None. Static."),
            error: StateEntry::Lacks("None. Static."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, _fixture: &mut Fixture) {
        ui.label("ok");
    }
}

#[test]
fn a_part_with_no_states_cannot_be_listed() {
    let mut catalog = Catalog::new();
    let err = catalog.try_register(Box::new(EmptyPart)).unwrap_err();
    assert_eq!(err, CatalogError::NoShownStates("empty-part"));
    assert!(
        catalog.parts().is_empty(),
        "rejected part is not listed in catalog"
    );

    let err = catalog.try_register(Box::new(BadReasonPart)).unwrap_err();
    assert_eq!(
        err,
        CatalogError::InvalidLacksReason {
            id: "bad-reason",
            state: PartState::Hover,
            reason: "No hover.",
        }
    );
    assert!(catalog.parts().is_empty());
}

fn render_part_with(part_id: &'static str, state: PartState, fixture: Fixture) -> Vec<u8> {
    let catalog = Catalog::toolkit();
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(460.0, 260.0))
        .with_render_cursor(false)
        .with_accessibility_check(true)
        .build_ui_state(
            move |ui, (cat, fix): &mut (Catalog, Fixture)| {
                let p = cat.by_id(part_id).unwrap();
                egui::CentralPanel::default().show(ui, |ui| {
                    Catalog::draw_state(p, ui, state, fix);
                });
            },
            (catalog, fixture),
        );
    harness.run_steps(2);
    let unnamed = harness.unnamed_widgets();
    assert!(
        unnamed.is_empty(),
        "{part_id} ({state:?}) has unnamed widgets: {unnamed:?}"
    );
    harness
        .render()
        .unwrap_or_else(|e| panic!("render {part_id} ({state:?}): {e}"))
        .into_raw()
}

fn render_part_state(part_id: &'static str, state: PartState) -> Vec<u8> {
    let catalog = Catalog::toolkit();
    let part = catalog.by_id(part_id).expect("part exists");
    render_part_with(part_id, state, Fixture::from_settings(&part.settings()))
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn area_under_between_setting_switches_fill_mode() {
    let catalog = Catalog::toolkit();
    let part = catalog.by_id("area-under").expect("area-under exists");
    let under_pixels = render_part_state("area-under", PartState::Normal);
    let mut between_fixture = Fixture::from_settings(&part.settings());
    between_fixture.set_bool("between", true);
    let between_pixels = render_part_with("area-under", PartState::Normal, between_fixture);
    assert_ne!(
        under_pixels, between_pixels,
        "toggling `between` on area-under must switch from Area::under to Area::between"
    );
}

struct ActivePart {
    id: &'static str,
    state: PartState,
    fixture: Fixture,
}

struct KitRenderState {
    catalog: Catalog,
    active: Option<ActivePart>,
}

struct ShownPart {
    id: &'static str,
    states: Vec<(PartState, Fixture)>,
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn every_shown_state_renders_and_forced_hover_changes_pixels() {
    let catalog = Catalog::toolkit();
    let shown_parts: Vec<ShownPart> = catalog
        .parts()
        .iter()
        .map(|part| {
            let settings = part.settings();
            let states = part
                .states()
                .entries()
                .into_iter()
                .filter(|&(_, entry)| entry == StateEntry::Shown)
                .map(|(state, _)| (state, Fixture::from_settings(&settings)))
                .collect();
            ShownPart {
                id: part.id(),
                states,
            }
        })
        .collect();
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(460.0, 260.0))
        .with_render_cursor(false)
        .with_accessibility_check(true)
        .build_ui_state(
            |ui, render: &mut KitRenderState| {
                let Some(active) = render.active.as_mut() else {
                    return;
                };
                let part = render.catalog.by_id(active.id).unwrap();
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.push_id((active.id, active.state), |ui| {
                        Catalog::draw_state(part, ui, active.state, &mut active.fixture);
                    });
                });
            },
            KitRenderState {
                catalog,
                active: None,
            },
        );
    let mut unchanged_hover = Vec::new();
    for shown in shown_parts {
        let mut normal = None;
        let mut hover = None;
        for (state, fixture) in shown.states {
            harness.state_mut().active = Some(ActivePart {
                id: shown.id,
                state,
                fixture,
            });
            harness.run_steps(2);
            let unnamed = harness.unnamed_widgets();
            assert!(
                unnamed.is_empty(),
                "{} ({state:?}) has unnamed widgets: {unnamed:?}",
                shown.id
            );
            let pixels = harness
                .render()
                .unwrap_or_else(|e| panic!("render {} ({state:?}): {e}", shown.id))
                .into_raw();
            match state {
                PartState::Normal => normal = Some(pixels),
                PartState::Hover => hover = Some(pixels),
                PartState::Disabled | PartState::Busy | PartState::Error => {}
            }
        }
        if let (Some(normal_pixels), Some(hover_pixels)) = (normal, hover) {
            if normal_pixels == hover_pixels {
                unchanged_hover.push(shown.id);
            }
        }
    }
    assert!(
        unchanged_hover.is_empty(),
        "forced hover must change rendered pixels for every part with Hover shown; unchanged: {unchanged_hover:?}"
    );
}

fn has_rgba(pixels: &[u8], colour: egui::Color32) -> bool {
    pixels.as_chunks::<4>().0.contains(&colour.to_array())
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn table_parts_hover_uses_forced_hover_and_keeps_accent_bar() {
    let hover_pixels = render_part_state("table-parts", PartState::Hover);
    assert!(
        has_rgba(&hover_pixels, SPRING_NIGHT.hovered_fill),
        "TableParts Hover must paint hovered_fill via TableRow::set_hovered"
    );
    assert!(
        has_rgba(&hover_pixels, SPRING_NIGHT.green),
        "TableParts Hover must keep its green left accent bar"
    );

    let catalog = Catalog::toolkit();
    let part = catalog.by_id("table-parts").expect("table-parts exists");
    let fixture = Fixture::from_settings(&part.settings());
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
        .with_size(vec2(460.0, 260.0))
        .with_render_cursor(false)
        .with_accessibility_check(true)
        .build_ui_state(
            move |ui, (cat, fix): &mut (Catalog, Fixture)| {
                let p = cat.by_id("table-parts").unwrap();
                egui::CentralPanel::default().show(ui, |ui| {
                    theme::with_forced_hover(ui, |ui| p.draw(ui, PartState::Normal, fix));
                });
            },
            (catalog, fixture),
        );
    harness.run_steps(2);
    let forced_pixels = harness.render().expect("render forced hover").into_raw();
    assert!(
        has_rgba(&forced_pixels, SPRING_NIGHT.hovered_fill),
        "TableParts must react to theme::forced_hover(ctx) even when state is Normal"
    );
    assert!(
        has_rgba(&forced_pixels, SPRING_NIGHT.green),
        "TableParts under forced hover must keep its green left accent bar"
    );
}

#[test]
fn plot_parts_clamp_width_to_available_width() {
    let cap = 240.0_f32;
    for part_id in ["week-chart", "day-chart", "five-hour-chart", "area-under"] {
        let catalog = Catalog::toolkit();
        let part = catalog.by_id(part_id).expect("part exists");
        let fixture = Fixture::from_settings(&part.settings());
        let mut measured = 0.0_f32;
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, set_up)
            .with_size(vec2(500.0, 320.0))
            .with_render_cursor(false)
            .build_ui_state(
                move |ui, (cat, fix, out): &mut (Catalog, Fixture, f32)| {
                    let p = cat.by_id(part_id).unwrap();
                    egui::CentralPanel::default().show(ui, |ui| {
                        let used = ui.vertical(|ui| {
                            ui.set_max_width(cap);
                            Catalog::draw_state(p, ui, PartState::Normal, fix);
                        });
                        *out = used.response.rect.width();
                    });
                },
                (catalog, fixture, measured),
            );
        harness.run_steps(2);
        measured = harness.state().2;
        assert!(
            measured <= cap + 1.0,
            "{part_id} expanded past available width cap ({measured} > {cap})"
        );
    }
}

#[test]
fn a_tab_marks_amber_before_blue_before_the_dots_and_dims_a_stopped_and_an_ended_chat() {
    use prw_ui::tabs::TabMark;
    assert_eq!(TabMark::of(true, true, true, "started"), TabMark::Waits);
    assert_eq!(TabMark::of(false, true, true, "started"), TabMark::Unread);
    assert_eq!(TabMark::of(false, false, true, "started"), TabMark::Working);
    assert_eq!(TabMark::of(false, false, false, "started"), TabMark::None);
    let stopped = TabMark::of(false, false, false, "stopped");
    let ended = TabMark::of(false, false, false, "ended");
    assert_eq!((stopped, ended), (TabMark::Stopped, TabMark::Ended));
    assert!(stopped.is_dim() && ended.is_dim());
    assert!(!TabMark::Unread.is_dim());
}

#[test]
fn each_widget_part_shows_its_five_states() {
    let catalog = Catalog::toolkit();
    for id in [
        "widget-buttons",
        "widget-dialog",
        "widget-switch",
        "widget-jira-comment",
        "widget-draft-row",
    ] {
        let part = catalog.by_id(id).unwrap_or_else(|| panic!("no part {id}"));
        assert_eq!(part.kind(), PartKind::Card, "{id}");
        for (state, entry) in part.states().entries() {
            assert_eq!(entry, StateEntry::Shown, "{id} {state:?}");
        }
    }
}

fn collect_visible_rects(shapes: &[egui::epaint::ClippedShape]) -> usize {
    fn count(shape: &egui::Shape) -> usize {
        match shape {
            egui::Shape::Rect(rect) => usize::from(rect.fill.a() > 0),
            egui::Shape::Vec(list) => list.iter().map(count).sum(),
            _ => 0,
        }
    }
    shapes.iter().map(|clipped| count(&clipped.shape)).sum()
}

#[test]
fn scroll_bar_part_paints_a_visible_bar() {
    let catalog = Catalog::toolkit();
    let part = catalog.by_id("scroll-bar").expect("scroll-bar exists");
    for (state, entry) in part.states().entries() {
        if entry != StateEntry::Shown {
            continue;
        }
        let mut fixture = Fixture::from_settings(&part.settings());
        let ctx = Context::default();
        set_up(&ctx);
        theme::install(&ctx, &SPRING_NIGHT);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(460.0, 260.0),
            )),
            ..Default::default()
        };
        let mut visible = 0;
        let area_id = egui::Id::unique(("scroll-bar-test", state));
        for _ in 0..3 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                egui::Area::new(area_id).show(ui.ctx(), |ui| {
                    Catalog::draw_state(part, ui, state, &mut fixture);
                });
            });
            visible = collect_visible_rects(&output.shapes);
            output.textures_delta.clear();
        }
        assert!(
            visible >= 2,
            "scroll-bar ({state:?}) must paint a visible track and handle, got {visible} filled rects"
        );
    }
}

fn text_colour(shapes: &[egui::epaint::ClippedShape], words: &str) -> Option<egui::Color32> {
    fn find(shape: &egui::Shape, words: &str) -> Option<egui::Color32> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == words => {
                let section = text.galley.job.sections.first()?;
                Some(if section.format.color == egui::Color32::PLACEHOLDER {
                    text.override_text_color
                        .unwrap_or(egui::Color32::PLACEHOLDER)
                } else {
                    section.format.color
                })
            }
            egui::Shape::Vec(list) => list.iter().find_map(|s| find(s, words)),
            _ => None,
        }
    }
    shapes
        .iter()
        .find_map(|clipped| find(&clipped.shape, words))
}

#[test]
fn web_link_paints_in_link_blue_in_light_and_dark_themes() {
    for (palette, name) in [(&SPRING_NIGHT, "dark"), (&prw_ui::themes::LIGHT, "light")] {
        let ctx = Context::default();
        set_up(&ctx);
        theme::install(&ctx, &SPRING_NIGHT);
        theme::install(&ctx, palette);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(320.0, 100.0),
            )),
            ..Default::default()
        };
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                egui::Area::new(egui::Id::unique(("web-link-blue", name))).show(ui.ctx(), |ui| {
                    prw_ui::controls::web_link(ui, "Create a token ↗", "https://example.invalid");
                });
            });
            shapes = output.shapes;
            output.textures_delta.clear();
        }
        let colour = text_colour(&shapes, "Create a token ↗").expect("web_link text shape");
        assert_eq!(colour, palette.blue, "web_link must be link blue in {name}");
    }
}

fn part_harness(
    part_id: &'static str,
    state: PartState,
    fixture: Fixture,
) -> egui_kittest::Harness<'static, (Catalog, Fixture)> {
    prw_ui::kit_harness::builder(&SPRING_NIGHT, set_up)
        .with_size(vec2(460.0, 320.0))
        .build_ui_state(
            move |ui, (cat, fix): &mut (Catalog, Fixture)| {
                let p = cat.by_id(part_id).unwrap();
                egui::CentralPanel::default().show(ui, |ui| {
                    Catalog::draw_state(p, ui, state, fix);
                });
            },
            (Catalog::toolkit(), fixture),
        )
}

fn five_hour_words(state: PartState, used: f32) -> String {
    use egui_kittest::kittest::{NodeT, Queryable};
    let catalog = Catalog::toolkit();
    let part = catalog
        .by_id("five-hour-chart")
        .expect("five-hour-chart exists");
    let mut fixture = Fixture::from_settings(&part.settings());
    fixture.set("used", prw_ui::kit::SettingValue::Number(used));
    let mut h = part_harness("five-hour-chart", state, fixture);
    h.run_steps(2);
    let node = h.get_by_label_contains("of 5h window used");
    node.accesskit_node()
        .label()
        .filter(|words| !words.is_empty())
        .or_else(|| node.accesskit_node().value())
        .unwrap_or_default()
}

#[test]
fn the_kit_gate_keeps_the_value_its_up_arrow_set() {
    use egui_kittest::kittest::Queryable;
    let catalog = Catalog::toolkit();
    let part = catalog
        .by_id("gate-controls")
        .expect("gate-controls exists");
    let mut h = part_harness(
        "gate-controls",
        PartState::Normal,
        Fixture::from_settings(&part.settings()),
    );
    h.run_steps(2);
    h.get_by_role_and_label(egui::Role::Button, "Ahead at most up")
        .click();
    h.run_steps(3);
    assert_eq!(h.state().1.number("points"), 11.0);
}

#[test]
fn the_kit_gate_corner_shows_the_value_it_is_set_to() {
    use egui_kittest::kittest::Queryable;
    let catalog = Catalog::toolkit();
    let part = catalog
        .by_id("gate-controls")
        .expect("gate-controls exists");
    let mut fixture = Fixture::from_settings(&part.settings());
    fixture.set("corner", prw_ui::kit::SettingValue::Number(3.0));
    let mut h = part_harness("gate-controls", PartState::Normal, fixture);
    h.run_steps(3);
    assert_eq!(h.state().1.number("corner"), 3.0);
    assert!(h.query_by_label("3").is_some());
}

#[test]
fn the_kit_five_hour_chart_says_the_share_it_draws() {
    assert_eq!(
        five_hour_words(PartState::Normal, 20.0),
        "20 % of 5h window used · Resets 14:00"
    );
}

#[test]
fn the_kit_five_hour_error_card_says_96() {
    assert_eq!(
        five_hour_words(PartState::Error, 20.0),
        "96 % of 5h window used · Resets 14:00"
    );
}

#[test]
fn scroll_bar_handle_holds_3_to_1_in_all_themes_at_rest_hover_and_drag() {
    let opacities = [
        ("rest", theme::SCROLL_HANDLE_REST),
        ("hover", theme::SCROLL_HANDLE_ACTIVE),
        ("drag", theme::SCROLL_HANDLE_DRAG),
    ];
    for scheme in prw_ui::themes::Scheme::ALL {
        let p = scheme.palette;
        for (state, opacity) in opacities {
            let handle = theme::over(p.text.gamma_multiply(opacity), p.bg);
            for (ground, name) in [(p.bg, "bg"), (p.panel, "panel")] {
                let ratio = theme::contrast(theme::over(handle, ground), ground);
                assert!(
                    ratio >= 3.0,
                    "{} {state} handle on {name}: {ratio:.2}",
                    scheme.name
                );
            }
        }
    }
}

#[test]
fn bundled_fonts_are_cached_with_semibold_and_symbols() {
    let first: &egui::FontDefinitions = prw_ui::fonts::SystemFont::bundled();
    let second: &egui::FontDefinitions = prw_ui::fonts::SystemFont::bundled();
    assert!(std::ptr::eq(first, second));
    assert!(first
        .families
        .contains_key(&egui::FontFamily::Name(theme::SEMIBOLD.into())));
    assert!(first.font_data.contains_key("symbols"));
    assert!(first.font_data.contains_key("symbols 2"));
}
