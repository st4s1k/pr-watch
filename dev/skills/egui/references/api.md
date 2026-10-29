# egui 0.37 / eframe 0.37 API (verified against source on disk)

Paths are relative to the crate root (`egui-0.37.0/`, `eframe-0.37.0/`, `epaint-0.37.0/`, `emath-0.37.0/`).
No CHANGELOG.md ships in these crates (UNVERIFIED which release introduced a rename). All names below were read in src/.

## Renames and removals from 0.2x-era code (hit list)
- `SidePanel`, `TopBottomPanel`: GONE (no alias). Use `egui::Panel::{left,right,top,bottom}(id)`.
- `Panel::show_inside` / `CentralPanel::show_inside`: deprecated, now `.show(ui, ..)`. `show_animated_inside` -> `show_collapsible`.
- Panels take `&mut Ui`, not `&Context` (there is no `show(ctx, ..)` for panels).
- `App::update(&mut self, ctx, frame)`: GONE. Now `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame)`; optional `fn logic(&mut self, ctx, frame)`.
- `eframe::run_simple_native`: GONE. Use `eframe::run_ui_native`.
- `ctx.style()` / `ctx.style_mut()` / `ctx.set_style()`: GONE. Use `global_style()`, `global_style_mut()`, `set_global_style()`, `all_styles_mut()`, `style_mut_of(Theme, ..)`.
- `ctx.screen_rect()`: GONE. Use `ctx.content_rect()` (or `ui.ctx().input(|i| i.viewport_rect())`).
- `Id::new(x)`: deprecated -> `Id::unique(x)`. `ui.id()`: deprecated -> `ui.scope_id()`. `UiBuilder::id` -> `UiBuilder::scope_id`.
- `id_source(..)` builders -> `id_salt(..)`. Salts must be `Hash + Debug` (trait `AsIdSalt`). `Id::with(salt)`.
- `Rounding` -> `CornerRadius` (u8 fields). `Margin` fields are `i8`. `Frame::none()` -> `Frame::NONE`. `Frame::new()` is the empty frame.
- `ui.add(Label::new(..).wrap(true))` -> `.wrap()` / `.truncate()` / `.extend()` / `.wrap_mode(TextWrapMode::..)`.
- `ui.button`, `selectable_label`, `checkbox`, `radio`, `menu_button`, `Window::new`, `ComboBox::new` take `impl IntoAtoms` (str, String, RichText, Image, tuples of those, `Atom`). Not `impl Into<WidgetText>`.
- `ScrollArea::drag_to_scroll` etc: replaced by `.scroll_source(ScrollSource{..})`; `ScrollAreaOutput` state offset getter `offset()` deprecated -> `clamped_offset()`/`unclamped_offset()`.
- `TextEdit::horizontal_align/vertical_align`: deprecated -> `.align(Align2)`.
- `WidgetType` -> `egui::Role` (accesskit). `global_theme_preference_switch` deprecated -> `global_theme_preference_buttons`.
- `Visuals::clip_rect_margin`: deprecated, no effect.
- `Align::flip` -> `flipped`. `Align2::flip_x` -> `flipped_x`.
- eframe default renderer is wgpu (feature `wgpu` is in `default`); `glow` is opt-in. `persistence` is NOT default.
- `Ui` derefs to `Context`: `ui.request_repaint_after(..)`, `ui.data_mut(..)`, `ui.input(..)` all work.

## eframe: entry points  (eframe-0.37.0/src/lib.rs, src/epi.rs)
- `eframe::run_native(app_name: &str, NativeOptions, AppCreator<'_>) -> eframe::Result` (lib.rs:288). `AppCreator = Box<dyn FnOnce(&CreationContext<'_>) -> Result<Box<dyn App>, DynError>>`.
- `eframe::run_ui_native(app_name: &str, NativeOptions, impl FnMut(&mut egui::Ui, &mut Frame) + 'static) -> eframe::Result` (lib.rs:478). No persistence of custom data.
- `eframe::run_native_ext(name, opts, Option<egui::Context>, creator)`; `create_native(.., &EventLoop<UserEvent>)` for external event loop.
- Only compiled with feature `glow` or `wgpu_no_default_features` (default features include wgpu).
```rust
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PR Watch").with_inner_size([900.0, 600.0]).with_min_inner_size([400.0, 300.0]),
        ..Default::default()
    };
    eframe::run_native("pr-watch", options, Box::new(|cc| Ok(Box::new(MyApp::new(cc)))))
}
```

## eframe: App trait  (epi.rs:152)
- `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)` REQUIRED. Root Ui has NO margin and NO background: wrap in `egui::CentralPanel::default().show(ui, ..)` or `Frame::central_panel(ui.style())`.
- `fn logic(&mut self, ctx: &egui::Context, frame: &mut Frame)` optional. Runs before each `ui`, also while window hidden. No painting/ui allowed.
- `fn save(&mut self, storage: &mut dyn Storage)` (needs `persistence` feature); `fn auto_save_interval(&self) -> Duration` (30 s).
- `fn on_exit(&mut self)` (with `glow` feature: `on_exit(&mut self, gl: Option<&glow::Context>)`).
- `fn clear_color(&self, visuals: &Visuals) -> [f32; 4]`; `fn persist_egui_memory(&self) -> bool`; `fn raw_input_hook(&mut self, ctx, &mut RawInput)`.
- `on_close_event` is gone: check `ctx.input(|i| i.viewport().close_requested())` and send `ViewportCommand::CancelClose`.
- `CreationContext { egui_ctx, integration_info, storage: Option<&dyn Storage>, wgpu_render_state, .. }`; use `cc.egui_ctx` for fonts/style at startup.
- `Frame`: `storage()`, `storage_mut()`, `info()`, `is_web()`, `wgpu_render_state()`, `winit_window()`, `set_traffic_lights_position(..)` (macOS).
- `eframe::icon_data::from_png_bytes(&[u8]) -> Result<IconData, image::ImageError>` (src/icon_data.rs), then `ViewportBuilder::with_icon(icon)`.
- NativeOptions fields: `viewport`, `multisampling`, `depth_buffer`, `stencil_buffer`, `renderer`, `run_and_return`(true), `centered`, `persist_window`, `system_font_fallback`(true), `persistence_path`, `dithering`, `clipboard_shortcuts`, `wgpu_options`, `event_loop_builder`, `window_builder`.
- `ViewportBuilder` (egui src/viewport.rs): `with_title, with_inner_size, with_min_inner_size, with_max_inner_size, with_position, with_resizable, with_decorations, with_transparent, with_always_on_top, with_icon, with_app_id, with_visible, with_fullsize_content_view, with_title_shown, with_titlebar_shown, with_titlebar_buttons_shown, with_taskbar, with_mouse_passthrough, with_monitor`.
- `ctx.send_viewport_cmd(ViewportCommand::{Close, CancelClose, Title(String), InnerSize(Vec2), Visible(bool), Minimized(bool), Maximized(bool), ..})`.

## Panels  (egui-0.37.0/src/containers/panel.rs)
One type: `egui::Panel`. Construct with `Panel::left(id_salt)`, `right`, `top`, `bottom`. `id_salt: impl AsIdSalt`.
- Defaults: left/right resizable=true, default width 200, range 96..inf. top/bottom resizable=false, min height 20.
- Builders: `.resizable(bool)`, `.default_size(f32)`, `.min_size(f32)`, `.max_size(f32)`, `.size_range(impl Into<Rangef>)` (e.g. `180.0..=480.0`), `.exact_size(f32)`, `.frame(Frame)`, `.show_separator_line(bool)`, `.drag_to_open(bool)`.
- Show: `Panel::left("nav").show(ui, |ui| ..) -> InnerResponse<R>` where `ui` is the PARENT `&mut Ui` (in `App::ui` that is the root Ui).
- Collapsible: `.show_collapsible(ui, &mut bool, |ui| ..) -> Option<InnerResponse<R>>`; two-state: `Panel::show_switched(ui, &mut bool, collapsed_panel, expanded_panel, |ui, expanded| ..)`.
- ORDER MATTERS: add outer panels first (top, bottom, left, right), `CentralPanel` LAST. Never open a panel inside another panel's closure at the same level. Windows after panels.
- `egui::CentralPanel::default().show(ui, ..)` (has margins + panel_fill); `CentralPanel::no_frame()`; `CentralPanel::default_margins()`; `.frame(Frame)`.
- Resizable side panel only resizes if content uses available width (ScrollArea, wrapping label, `ui.take_available_space()`).
```rust
fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
    egui::Panel::top("top").show(ui, |ui| { ui.heading("PR Watch"); });
    egui::Panel::left("list").resizable(true).default_size(280.0).size_range(180.0..=520.0)
        .show(ui, |ui| { egui::ScrollArea::vertical().show(ui, |ui| { /* rows */ }); });
    egui::CentralPanel::default().show(ui, |ui| { ui.label("detail"); });
}
```
- Other containers still take a Context: `Window::new(title).open(&mut bool).default_size([w,h]).resizable(true).show(ctx, |ui| ..) -> Option<InnerResponse<Option<R>>>`; `Area::new(Id).show(ctx, ..)`; `Modal::new(Id).show(ctx, ..)`. In `App::ui` use `ui.ctx()`.
- `egui::containers::Sides::new().show(ui, |ui| left, |ui| right)` (sides.rs): left+right aligned row; `.shrink_left()/.shrink_right()/.extend()/.truncate()/.height(f32)/.spacing(f32)`.
- `egui::Aligned::new(Align2::RIGHT_BOTTOM).show(ui, |ui| ..)` (aligned.rs): place unknown-size content in a corner.

## Frame  (containers/frame.rs, epaint margin.rs / corner_radius.rs)
- `Frame::NONE`, `Frame::new()`, `Frame::group(style)`, `side_top_panel(style)`, `central_panel(style)`, `window(style)`, `menu(style)`, `popup(style)`, `canvas(style)`, `dark_canvas(style)`.
- Builders: `.inner_margin(impl Into<Margin>)`, `.outer_margin(..)`, `.fill(Color32)`, `.stroke(impl Into<Stroke>)`, `.corner_radius(impl Into<CornerRadius>)`, `.shadow(Shadow)`, `.multiply_with_opacity(f32)`, `.invisible()`.
- `Margin::same(i8)`, `Margin::symmetric(x: i8, y: i8)`; `.inner_margin(6)` works (From<i8>), also From<f32>. `CornerRadius::same(u8)`, From<u8>/From<f32>.
- `Frame::new().fill(c).inner_margin(8).corner_radius(6).show(ui, |ui| ..) -> InnerResponse<R>`.
- `Stroke::new(1.0, Color32::GRAY)`. `Shadow { offset: [i8;2], blur: u8, spread: u8, color }`.

## ScrollArea  (containers/scroll_area.rs)
- `ScrollArea::vertical() / horizontal() / both() / neither()`; `.show(ui, |ui| ..) -> ScrollAreaOutput<R> { inner, id, state, content_size, inner_rect }`.
- `.show_rows(ui, row_height_sans_spacing, total_rows, |ui, range: Range<usize>| ..)`; `.show_viewport(ui, |ui, viewport: Rect| ..)`.
- Builders: `.id_salt(x)`, `.auto_shrink([bool;2])` (use `[false,false]` to fill), `.max_height/max_width/min_scrolled_height/min_scrolled_width`, `.stick_to_bottom(bool)`, `.stick_to_right(bool)`, `.scroll_offset(Vec2)`, `.vertical_scroll_offset(f32)`, `.scroll_bar_visibility(ScrollBarVisibility::{AlwaysVisible, VisibleWhenNeeded, AlwaysHidden})`, `.scroll_source(ScrollSource{scroll_bar, drag: DragScroll::{Never,OnTouch,Always}, mouse_wheel})`, `.wheel_scroll_multiplier(Vec2)`, `.content_margin(impl Into<Margin>)`, `.animated(bool)`, `.on_hover_cursor/on_drag_cursor`, `.hscroll(bool)/.vscroll(bool)/.scroll([bool;2])`.
- Scroll to: `response.scroll_to_me(Some(Align::Center))`, `ui.scroll_to_cursor(..)`, `ui.scroll_to_rect(rect, align)`, `ui.scroll_with_delta(Vec2)`.
- Kinetic/rubber band (style.rs:586, 835): `ctx.global_style_mut(|s| { s.spacing.scroll.kinetic.rubber_band = false; s.spacing.scroll.kinetic.decay_time = 0.0; })`. `KineticScrollStyle { decay_time: 0.5, stop_distance: 0.5, rubber_band: true }`; decay_time 0 disables kinetic. Rubber band affects touch drag + trackpad, not wheel/scrollbar.
- `s.spacing.scroll` is `ScrollStyle`: `floating`, `bar_width`, `floating_width`, `handle_min_length`, `bar_inner_margin`, `bar_outer_margin`, `content_margin`, `foreground_color`, opacities, `fade`, `kinetic`. `s.always_scroll_the_only_direction`, `s.scroll_animation`.

## Grid, columns, Sides  (grid.rs, ui.rs)
- `egui::Grid::new(id_salt).num_columns(n).striped(true).spacing([8.0, 4.0]).min_col_width(f).max_col_width(f).min_row_height(f).start_row(n).with_row_color(|row, style| Option<Color32>).show(ui, |ui| { ui.label("a"); ui.label("b"); ui.end_row(); })`.
- `ui.columns(n, |cols: &mut [Ui]| { cols[0].label("a"); })`; `ui.columns_const::<2, _>(|[c0, c1]| ..)`.
- `egui_extras::StripBuilder` / `TableBuilder` for sized cells: see extras-plot.md.

## CollapsingHeader / collapsing  (containers/collapsing_header.rs)
- `ui.collapsing("title", |ui| ..) -> CollapsingResponse<R>` (header_response, body_response, body_returned, openness).
- `CollapsingHeader::new(text).default_open(true).open(Some(bool)).id_salt(x).enabled(bool).show_background(bool).icon(fn).show(ui, |ui| ..)`; `.show_unindented(..)`.
- Id comes from the label text; set `.id_salt(..)` if the text changes or repeats.
- State: `CollapsingState::load_with_default_open(ctx, id, bool)`, `.show_header(ui, |ui| ..).body(|ui| ..)`.

## Tooltips and Response  (response.rs, containers/tooltip.rs)
- `resp.on_hover_text(impl Into<WidgetText>)`; `resp.on_hover_ui(|ui| ..)`; `on_hover_ui_at_pointer`; `on_hover_text_at_pointer`.
- Disabled widgets: `resp.on_disabled_hover_text(..)` / `on_disabled_hover_ui(..)`. (`on_hover_*` does not show for disabled widgets.)
- `resp.show_tooltip_ui(|ui| ..)`, `show_tooltip_text(..)`, `is_tooltip_open()`; `Tooltip::for_widget(&resp)`, `.at_pointer()`, `.width(f32)`.
- Delay: `style.interaction.tooltip_delay` (0.5 s), `tooltip_grace_time`, `show_tooltips_only_when_still`. Max width `style.spacing.tooltip_width`.
- Truncated `Label` shows the full text as tooltip automatically (`Label::show_tooltip_when_elided(true)` default). Turn off with `.show_tooltip_when_elided(false)`.
- Clicks: `clicked()`, `clicked_by(PointerButton)`, `secondary_clicked()`, `middle_clicked()`, `double_clicked()`, `triple_clicked()`, `long_touched()`, `clicked_elsewhere()`.
- State: `hovered()` (false when disabled), `contains_pointer()`, `highlighted()`, `has_focus()`, `gained_focus()`, `lost_focus()`, `request_focus()`, `changed()`, `mark_changed()`.
- Drag: `dragged()`, `drag_started()`, `drag_stopped()`, `drag_delta()`, `total_drag_delta()`, `interact_pointer_pos()`, `hover_pos()`.
- Cursor: `on_hover_cursor(CursorIcon::PointingHand)`, `on_hover_and_drag_cursor`.
- `resp.interact(Sense::click())` adds sense to a label response. `resp.union(other)`. `resp.rect`, `resp.id`.
- Context menu: `resp.context_menu(|ui| { if ui.button("x").clicked() { ui.close(); } })` (widget must sense clicks; `Label` does not unless `.sense(Sense::click())`). Menu bar: `egui::MenuBar::new().ui(ui, |ui| { ui.menu_button("File", |ui| ..); })`. Close a menu with `ui.close()`.
- Accessibility names (matter for kittest): `resp.labelled_by(label.id)`, `resp.accessible_name("..")`.
- `Sense::{hover(), click(), drag(), click_and_drag(), focusable_noninteractive()}`.

## Buttons and basic widgets  (ui.rs, widgets/button.rs)
- `ui.button(atoms) -> Response`; `ui.small_button(..)`; `ui.add(Button::new(atoms).fill(c).stroke(s).min_size(v).frame(bool).corner_radius(r).small().wrap_mode(..).truncate().sense(..).selected(bool).shortcut_text(..).right_text(..))`.
- `Button::selectable(selected, atoms)`; `ui.selectable_label(bool, atoms)`; `ui.selectable_value(&mut cur, val, atoms)`; `ui.toggle_value(&mut bool, atoms)`.
- `ui.checkbox(&mut bool, atoms)`; `Checkbox::new(&mut bool, atoms).indeterminate(bool)`; `ui.radio(bool, atoms)`; `ui.radio_value(&mut v, val, atoms)`.
- `ui.label(impl Into<WidgetText>)`, `heading`, `monospace`, `code`, `small`, `strong`, `weak`, `colored_label(color, text)`, `link(text)`, `hyperlink(url)`, `hyperlink_to(label, url)`, `separator()`, `spinner()`, `add_space(f32)`.
- `ui.text_edit_singleline(&mut String)`, `text_edit_multiline`, `code_editor`; `TextEdit::singleline(&mut s).hint_text("..").desired_width(f32).id_salt(x).password(bool).font(..)`; `.show(ui) -> TextEditOutput`.
- `ui.add_enabled(bool, widget)`; `ui.add_enabled_ui(bool, |ui| ..)`; `ui.disable()`; `ui.set_invisible()`; `ui.add_visible(bool, widget)`; `ui.set_opacity(f32)`.
- `ui.add_sized([w, h], widget)`; `ui.image(source)` needs `egui_extras::install_image_loaders(ctx)`.
- Icon-only button: give an accessible name, e.g. `ui.button("x").on_hover_text("Close")`.

## ComboBox  (containers/combo_box.rs)
- `ComboBox::from_label("Label")` / `from_id_salt(x)` / `new(id_salt, label_atoms)`; `.selected_text(atoms)`, `.width(f32)`, `.height(f32)`, `.truncate()`, `.wrap_mode(..)`, `.close_behavior(PopupCloseBehavior)`.
- `.show_ui(ui, |ui| { ui.selectable_value(&mut v, A, "a"); }) -> InnerResponse<Option<R>>`; `.show_index(ui, &mut usize, len, |i| text) -> Response`.

## Label truncation / wrapping  (widgets/label.rs, epaint text_layout_types.rs)
- `enum TextWrapMode { Extend, Wrap, Truncate }`.
- `Label::new(text).truncate()` / `.wrap()` / `.extend()` / `.wrap_mode(TextWrapMode::Truncate)`; `.selectable(bool)`, `.sense(Sense)`, `.halign(Align)`.
- Default (Ui::wrap_mode, ui.rs:615): `style.wrap_mode` if set; else Grid -> Wrap/Extend by grid; vertical layouts and wrapping horizontal -> Wrap; plain `horizontal` -> Extend.
- Set for a scope: `ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);`. Truncation needs a bounded width (e.g. inside a fixed-width cell or `allocate_ui`).
- `Button::new(..).truncate()`, `ComboBox::truncate()`, `Sides::truncate()` also exist.

## RichText / colors  (widget_text.rs, ecolor)
- `RichText::new(s).color(c).size(f32).strong().weak().italics().underline().strikethrough().monospace().code().heading().small().raised().background_color(c).font(FontId).text_style(TextStyle::X).family(FontFamily::Monospace).extra_letter_spacing(f32).line_height(Some(f32))`.
- `Color32::from_rgb(r,g,b)`, `from_rgba_unmultiplied(r,g,b,a)` (non-const), `from_rgba_unmultiplied_const`, `from_rgba_premultiplied`, `from_gray(u8)`, `from_black_alpha(u8)`, `from_white_alpha(u8)`, `gamma_multiply(f32)`, `linear_multiply`, `lerp_to_gamma`, `to_opaque()`. Consts: `TRANSPARENT BLACK DARK_GRAY GRAY LIGHT_GRAY WHITE RED GREEN BLUE YELLOW ..`.
- Painter (painter.rs): `rect_filled(rect, corner_radius, color)`, `rect_stroke(rect, corner_radius, stroke, StrokeKind::Inside)` (4 args), `rect(rect, cr, fill, stroke, StrokeKind)`, `circle_filled(center, r, color)`, `line_segment([a,b], stroke)`, `hline(x_range, y, stroke)`, `vline(x, y_range, stroke)`, `text(pos, Align2, text, FontId, Color32) -> Rect`.

## Layout helpers  (ui.rs, layout.rs)
- `ui.horizontal(|ui| ..)`, `horizontal_centered`, `horizontal_top`, `horizontal_wrapped`, `vertical`, `vertical_centered`, `vertical_centered_justified`, `centered_and_justified`. All return `InnerResponse<R>`.
- `ui.with_layout(Layout::right_to_left(Align::Center), |ui| ..)` (widgets added right to left; first added is rightmost). Also `Layout::left_to_right(Align)`, `top_down(Align)`, `top_down_justified(Align)`, `bottom_up(Align)`, `.with_main_wrap(bool)`, `.with_main_justify(bool)`, `.with_cross_justify(bool)`.
- `ui.allocate_ui(desired_size: Vec2, |ui| ..)`; `ui.allocate_ui_with_layout(size, Layout, |ui| ..)`. (`allocate_ui_at_rect` gone: use `ui.scope_builder(UiBuilder::new().max_rect(rect), ..)`.)
- `ui.allocate_exact_size(Vec2, Sense) -> (Rect, Response)`; `allocate_response(size, sense)`; `allocate_painter(size, sense) -> (Response, Painter)`; `allocate_rect(rect, sense)`.
- `ui.scope(|ui| ..)`; `ui.scope_builder(UiBuilder::new().layout(..).max_rect(..).sense(..).id_salt(..), |ui| ..)`; `ui.new_child(UiBuilder)` replaces `child_ui`.
- `ui.set_min_width/height/size`, `set_max_width/height/size`, `set_width/height`, `take_available_width/height/space`, `available_width()`, `available_size()`, `ui.indent(id_salt, |ui| ..)`, `ui.group(|ui| ..)`, `ui.push_id(salt, |ui| ..)`, `ui.set_row_height(f)`.
- Right-aligned item in a row: `egui::containers::Sides` (simplest) or `with_layout(right_to_left)`.
- Button with text split left/right: `ui.button(("Left", egui::Atom::grow(), "Right"))` (atom `grow` pushes later atoms right).

## Id and state  (id.rs, id_salt.rs, util/id_type_map.rs, context.rs)
- `Id::unique(src)` global; `id.with(salt)`; `IdSalt::new(src)`; `ui.make_persistent_id(salt)`; `ui.scope_id()`; `ui.unique_id()`; `ui.next_auto_id()`.
- Temp state: `ctx.data_mut(|d| d.insert_temp(id, v))`, `ctx.data(|d| d.get_temp::<T>(id))` (T: Clone+Send+Sync), `d.get_temp_mut_or_default::<T>(id) -> &mut T`, `d.get_temp_mut_or_insert_with`, `d.remove::<T>(id)`, `d.remove_temp::<T>(id)`.
- Persisted (needs `persistence` feature, T: serde): `d.insert_persisted(id, v)`, `d.get_persisted::<T>(id)`, `d.get_persisted_mut_or_default`.
- `ctx.memory(|m| ..)` / `memory_mut`: focus (`m.request_focus(id)`, `m.has_focus(id)`), `m.options`, popups.
- Anim: `ctx.animate_bool(id, bool) -> f32`, `animate_bool_with_time(id, bool, secs)`, `animate_value_with_time(id, f32, secs)`.
- Input: `ctx.input(|i| i.key_pressed(Key::K))`, `i.modifiers`, `i.pointer.hover_pos()`, `i.viewport()`, `i.content_rect()`, `i.pixels_per_point`, `i.smooth_scroll_delta()`, `i.stable_dt`; `ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K))`, `consume_shortcut(&KeyboardShortcut)`.

## Repaint  (context.rs:2128-2222)
- `ctx.request_repaint()`; `ctx.request_repaint_after(Duration)`; `ctx.request_repaint_after_secs(f32)` (new); `request_repaint_of(ViewportId)`. Thread-safe: clone `Context` into worker threads and call `request_repaint()`.
- Idle app only repaints on input; call `request_repaint_after(Duration::from_secs(1))` in `ui` for a clock/poll refresh.
- `ctx.request_discard(reason)` re-runs the pass (used by Aligned).

## Visuals and style  (style.rs, context.rs:2576-2720)
- Theme: `ctx.set_theme(egui::Theme::Dark | Light)` or `ThemePreference::{Dark, Light, System}`; `ctx.theme()`; `ctx.system_theme()`; `egui::widgets::global_theme_preference_buttons(ui)`.
- Dark and light have SEPARATE styles. `global_style_mut` edits the ACTIVE theme only; `all_styles_mut(|s| ..)` edits both; `style_mut_of(Theme::Dark, ..)`.
- `ctx.global_style_mut(|s| { s.visuals.panel_fill = Color32::from_rgb(24,24,28); s.spacing.item_spacing = vec2(8.0, 6.0); })`.
- `ctx.set_visuals(Visuals::dark())` (active theme) / `set_visuals_of(Theme, Visuals)`; `Visuals::dark()`, `Visuals::light()`.
- Visuals fields: `dark_mode, override_text_color, weak_text_color, widgets{noninteractive,inactive,hovered,active,open}, selection, hyperlink_color, faint_bg_color, extreme_bg_color, text_edit_bg_color, code_bg_color, warn_fg_color, error_fg_color, window_fill, window_stroke, window_corner_radius, window_shadow, menu_corner_radius, panel_fill, popup_shadow, striped, button_frame, collapsing_header_frame, indent_has_left_vline, slider_trailing_fill, interact_cursor, text_cursor`.
- Per Ui: `ui.style_mut()` (`&mut Style`, copy-on-write), `ui.spacing_mut()`, `ui.visuals_mut()`, `ui.set_style(Style)`. Scope it: `ui.scope(|ui| { ui.style_mut().visuals.override_text_color = Some(c); .. })`.
- Style fields: `override_text_style, override_font_id, override_text_valign, text_styles: BTreeMap<TextStyle, FontId>, drag_value_text_style, wrap_mode: Option<TextWrapMode>, spacing, interaction, visuals, animation_time, explanation_tooltips, url_in_tooltip, always_scroll_the_only_direction, scroll_animation, compact_menu_style`.
- Spacing fields: `item_spacing, window_margin, button_padding, menu_margin, indent, interact_size, slider_width, combo_width, text_edit_width, icon_width, icon_spacing, tooltip_width, menu_width, combo_height, scroll: ScrollStyle`.
- `TextStyle::{Small, Body, Monospace, Button, Heading, Name(..)}`; `s.text_styles.insert(TextStyle::Body, FontId::proportional(15.0))`; `FontId::monospace(13.0)`.
- Zoom/DPI: `ctx.set_pixels_per_point(f32)`, `ctx.set_zoom_factor(f32)`.

## Fonts  (context.rs:2505-2570, epaint src/text/font_definitions.rs, font_data.rs)
- Replace set: `cc.egui_ctx.set_fonts(FontDefinitions)`. Add one (keeps defaults): `ctx.add_font(FontInsert::new("name", FontData::from_static(BYTES), vec![InsertFontFamily{ family: FontFamily::Monospace, priority: FontPriority::Highest }]))`.
- `FontData::from_static(&'static [u8])`, `from_owned(Vec<u8>)`, `from_blob(blob, index)`, `.tweak(FontTweak{..})`.
```rust
let mut fonts = egui::FontDefinitions::default();
fonts.font_data.insert("mono".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("Mono.ttf"))));
fonts.families.get_mut(&egui::FontFamily::Monospace).unwrap().insert(0, "mono".into());
cc.egui_ctx.set_fonts(fonts);
```
- `font_data` values are `Arc<FontData>`. `FontFamily::Name(Arc<str>)` for custom families (need an entry in `families`).
- Default fonts need egui feature `default_fonts` (eframe default includes it). `monochrome_emoji_fonts` is a separate feature. eframe `system_fonts` feature + `NativeOptions::system_font_fallback` (true) adds OS fallback fonts (CJK etc).
- `ctx.set_missing_glyph_policy(MissingGlyphPolicy::Tofu | Panic)`; default Tofu.

## Menus, popups, windows (short)
- `ui.menu_button("File", |ui| ..) -> InnerResponse<Option<R>>`; `Popup::from_response(&resp).show(|ui| ..)`; `Popup::menu(&resp)`; `Popup::context_menu(&resp)`; `.open_bool(&mut b)`, `.align(RectAlign)`, `.gap(f)`, `.width(f)`, `.close_behavior(..)`.
- Viewports: `ctx.show_viewport_deferred(id, ViewportBuilder, |ctx, class| ..)`, `show_viewport_immediate`.
