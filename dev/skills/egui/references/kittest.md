# egui_kittest 0.37 (verified against source on disk)

Paths relative to `egui_kittest-0.37.0/` (and `kittest-0.5.0/src/` for queries). README.md has the config + snapshot notes.
Built on `kittest 0.5.0` (AccessKit queries). No CHANGELOG ships in the crate.

## Cargo  (Cargo.toml features)
```toml
[dev-dependencies]
egui_kittest = { version = "0.37", features = ["snapshot", "wgpu"] }   # + "eframe" for new_eframe
```
- No default features. `snapshot` = image compare (dify, image/png, tempfile, open). `wgpu` = built-in GPU renderer (egui-wgpu, wgpu, pollster). `eframe` = `Harness::new_eframe`. `video` = mp4 recording via ffmpeg (needs `snapshot`). `x11`.
- `Harness::render()`, `snapshot*()` exist when `wgpu` OR `snapshot` is on, BUT the default renderer only exists with `wgpu`. `snapshot` alone: `render()` returns `Err("No default renderer available. Enable the wgpu feature or set one via HarnessBuilder::renderer")` (renderer.rs).
- Query/click/key APIs need neither feature: they work on the AccessKit tree, no rendering.

## What needs a GPU, and no window
- No window or surface is opened: `egui_wgpu::WgpuSetupCreateNew::without_display_handle()`, renders into an off-screen texture and reads it back (src/wgpu.rs).
- Needs a wgpu adapter (Metal on macOS; Vulkan/DX12/GL elsewhere). Adapter pick: prefers CPU/software adapters (lavapipe), else discrete GPU, else others. wgpu `Backend::Noop` is last. Fails with `expect("Failed to create render state")` if no adapter. Wait timeout 10 s.
- Render options default `egui_wgpu::RendererOptions::PREDICTABLE` (no MSAA, no dithering) for stable images. UNVERIFIED: that the same pixels come out across machines (README says they can differ by GPU/driver).

## Build a Harness  (src/builder.rs, src/lib.rs)
There is NO `build()` or `build_state()`. The builders are:
- `Harness::new_ui(|ui: &mut egui::Ui| ..)` -> `Harness<'a>` (shortcut for `builder().build_ui`).
- `Harness::new_ui_state(|ui, state: &mut S| .., state)` -> `Harness<'a, S>`.
- `Harness::builder() -> HarnessBuilder`, then `.build_ui(app)`, `.build_ui_state(app, state)`, `.build_eframe(|cc| MyApp::new(cc))` (feature `eframe`; app must be `eframe::App + 'static`; runs `app.logic(ui, frame)` then `app.ui(ui, frame)`; `Harness::new_eframe(..)` shortcut).
- The closure gets the ROOT `&mut Ui` (no panel, no background), same as `eframe::App::ui` in 0.37.
- Builder options: `with_size(impl Into<Vec2>)` (default 800x600), `with_pixels_per_point(f32)` (default 1.0), `with_theme(egui::Theme)` (default Dark), `with_fit_contents()`, `with_max_steps(u64)` (default 4), `with_step_dt(f32)` (default 0.25), `with_accessibility_check(bool)` (default true), `allow_missing_glyphs()`, `with_os(OperatingSystem)` (default Nix), `with_options(SnapshotOptions)`, `with_render_every_step(bool)`, `with_render_cursor(bool)` (default true: a white triangle is drawn at the pointer in renders), `with_wait_for_pending_images(bool)` (default true), `with_context_setup(|ctx: &egui::Context| ..)` (install fonts/style/image loaders), `wgpu_setup(WgpuSetup)`, `with_render_options(..)`, `renderer(impl TestRenderer)`, `wgpu()`.
- The constructor already runs one frame plus `run_ok()`, so you can query immediately. It disables cursor blink, scroll animation and `animation_time` (set to 0) for all styles AFTER your `context_setup`.
```rust
let mut harness = egui_kittest::Harness::builder()
    .with_size(egui::vec2(900.0, 600.0))
    .with_pixels_per_point(2.0)
    .with_context_setup(|ctx| { /* ctx.set_fonts(..); egui_extras::install_image_loaders(ctx); */ })
    .build_ui_state(|ui, app: &mut MyState| { app.draw(ui); }, MyState::default());
```
- Gotcha: default missing-glyph policy in the harness is PANIC (a char no font draws, e.g. an arrow or emoji not in the font, panics). Use `.allow_missing_glyphs()` or install a font in `with_context_setup`.
- Gotcha: accessibility check (default on) PANICS after `run()` and before `snapshot()` if any visible input widget (button, checkbox, slider, TextEdit, ...) has no accessible name. Fix with a visible label, `resp.labelled_by(label.id)`, `resp.accessible_name("..")`, `on_hover_text("..")`, or `.with_accessibility_check(false)`. Read-only text is exempt. `harness.unnamed_widgets() -> Vec<String>` lists them.

## Run / step  (src/lib.rs)
- `harness.run() -> u64` steps until no repaint is requested; PANICS if more than `max_steps` (default 4) are needed. `try_run() -> Result<u64, ExceededMaxStepsError>`, `run_ok() -> Option<u64>` (never panics), `run_steps(n)`, `step()` (one frame per queued event), `try_run_realtime()` (sleeps `step_dt` between steps; use for async work/images).
- Events are QUEUED: `click()`, `hover()`, `key_press()` do nothing visible until `harness.run()` / `step()`.
- `harness.set_size(Vec2)` (`&mut Self`), `set_pixels_per_point(f32)`, `fit_contents()` (shrinks to content incl. popups/tooltips; only for build_ui*/new_ui*).
- State: `harness.state()`, `state_mut()`, `into_state()`, `input()`, `input_mut()`, `output()`, `ui_id()`, `kittest_state()`, public field `harness.ctx: egui::Context`.
- A frame that requests `ViewportCommand::InnerSize` resizes the harness.

## Query nodes by label  (kittest-0.5.0/src/query.rs; needs `use egui_kittest::kittest::Queryable;`)
`Harness` and `Node` both implement `Queryable`. Pattern: `get_*` (panics if 0 or 2+), `query_*` (Option, panics if 2+), `get_all_*`, `query_all_*` (iterators).
- `get_by_label("Exact text")`, `get_by_label_contains("part")`, `get_by_role(Role::Button)`, `get_by_role_and_label(Role::Button, "OK")`, `get_by_value("text in field")`, `get_by(|node: &AccessKitNode| bool)`, `get(by().label("x").role(..).recursive(false))`.
- `Role` is `egui::accesskit::Role` (re-exported `egui::Role`). Examples: `Button, CheckBox, TextInput, Slider, SpinButton, Label, RadioButton, ComboBox`.
- A widget labelled by another label (`labelled_by`) is returned instead of the label node.
- Existence check: `harness.query_by_label("x").is_none()`.
- A node is only found if egui exposes it: icon-only button needs an accessible name; plain `ui.label` is found by its text.

## Node actions  (src/node.rs)
- Pointer: `node.click()`, `click_secondary()`, `click_button(PointerButton)`, `click_modifiers(Modifiers)`, `click_button_modifiers(..)`, `hover()` (moves pointer to node center). Tooltip test in tests/tests.rs: `get_by_label(..).hover(); harness.run_ok();` then `fit_contents()`/snapshot.
- AccessKit actions (no pointer): `click_accesskit()`, `increment_accesskit()`, `decrement_accesskit()`, `set_value_accesskit(f64)`, `set_text_value_accesskit(&str)`, `replace_selected_text_accesskit(&str)`.
- Keyboard/text: `node.focus()`, `node.type_text("abc")` (queues `Event::Text`; focus the field first), `node.is_focused()`, `node.value() -> Option<String>`.
- Scroll: `node.scroll_to_me()`, `scroll_down()`, `scroll_up()`, `scroll_left()`, `scroll_right()`.
- Geometry: `node.rect() -> egui::Rect` in logical points. `node.accesskit_node()` for `toggled()`, `label()`, `role()`.
- Harness-level input: `harness.key_press(Key)`, `key_press_modifiers(Modifiers, Key)`, `key_down(Key)`, `key_up(Key)`, `key_combination(&[Key])`, `key_combination_modifiers(mods, &[Key])`, `event(egui::Event)`, `event_modifiers(..)`, `hover_at(Pos2)`, `drag_at(Pos2)`, `drop_at(Pos2)`, `remove_cursor()`, `harness.root() -> Node`.
```rust
use egui_kittest::{Harness, kittest::Queryable};
let mut h = Harness::new_ui_state(|ui, n: &mut i32| { if ui.button("Add").clicked() { *n += 1; } }, 0);
h.get_by_label("Add").click();
h.run();
assert_eq!(*h.state(), 1);
let field = h.get_by_role(egui::accesskit::Role::TextInput);
field.focus(); field.type_text("hello"); h.run();
h.key_press(egui::Key::Enter); h.run();
```

## Render to an image  (src/lib.rs:859, features wgpu)
- `harness.render() -> Result<image::RgbaImage, String>`. Image size = `content_rect * pixels_per_point`, rounded. Caches per pass: a second call in the same pass returns the cached image. Draws a pointer triangle unless `with_render_cursor(false)`.
- `harness.mask(Rect)` paints a magenta box over a region before rendering (hide nondeterministic parts).
- Pixels are premultiplied alpha as produced by the renderer.

### Save a PNG at 144 dpi
- 144 dpi on macOS = 2 pixels per point: `.with_pixels_per_point(2.0)` (or `harness.set_pixels_per_point(2.0)` then `run()`), then:
```rust
let img = harness.render().expect("render");   // image::RgbaImage, e.g. 1800x1200 for 900x600 points
img.save("target/shot.png").unwrap();           // inherent ImageBuffer::save; png enabled by the `snapshot` feature
```
- `RgbaImage::save` writes NO dpi/pHYs chunk (image-0.25.10 `save`; kittest never sets it). The 144 dpi is the pixel density only. To embed pHYs, encode with the `png` crate: `Encoder::set_pixel_dims(Some(PixelDimensions{ xppu: 5669, yppu: 5669, unit: Unit::Meter }))` (png-0.18.1/src/encoder.rs:412; 144 dpi = 5669 px/m). UNVERIFIED: not compiled here.
- Alternative without kittest snapshots: `render()` needs only the `wgpu` feature, not `snapshot`; but `image` must be able to encode PNG, so add `image = { version = "0.25", default-features = false, features = ["png"] }` to be safe (UNVERIFIED if needed).

## Snapshot tests  (src/snapshot.rs, README.md; features snapshot + wgpu)
- `harness.snapshot("name")` : render, compare to `{output_path}/name.png`. Does NOT panic at the call: it records a result; the Harness PANICS WHEN DROPPED if any snapshot failed (`SnapshotResults`). `try_snapshot(name) -> SnapshotResult` returns the error. `snapshot_options(name, &SnapshotOptions)`, `try_snapshot_options(..)`.
- Free functions on a plain `RgbaImage`: `image_snapshot(&img, name)`, `try_image_snapshot`, `image_snapshot_options`, `try_image_snapshot_options`.
- Runs the accessibility check first (unless disabled).
- Files (default `output_path` = `tests/snapshots`, relative to the cwd = crate root under `cargo test`; `name` may contain `/` for subfolders):
  - `name.png` checked in; `name.new.png` latest failing render; `name.diff.png` diff; `name.old.png` backup on update. Gitignore `**/tests/snapshots/**/*.diff.png` and `*.new.png`.
- FIRST RUN: no `name.png` -> writes `name.new.png` and FAILS with `OpenSnapshot`. Create it with `UPDATE_SNAPSHOTS=true cargo test`.
- Env `UPDATE_SNAPSHOTS`: unset/`false`/`0`/`no`/`off` = test; `true`/`1`/`yes`/`on` = rewrite only failing or missing snapshots (tests then pass); `force` = rewrite all. Any other value panics. Size mismatch also fails unless updating.
- Options: `SnapshotOptions::new().threshold(f32 | OsThreshold).max_failed_pixels(usize | OsThreshold).output_path(path)`; `OsThreshold::new(0.0).windows(10.0).macos(..).linux(..)`; attach to harness via `HarnessBuilder::with_options`. `failed_pixel_count_threshold` is deprecated (renamed `max_failed_pixels`, since 0.36).
- Defaults: `threshold = 0.6` (per-pixel YIQ distance), `max_failed_pixels = 0`. Config file `kittest.toml` in workspace root: `output_path`, `threshold`, `max_failed_pixels`, `diagnostic_max_steps`, plus `[windows]/[macos]/[linux]` sections.
- Multiple snapshots in one test: collect with `SnapshotResults` (`add`, `extend_harness`, `unwrap`, `into_result`, `has_errors`); `harness.take_snapshot_results()`.
- `debug_open_snapshot()` is `#[deprecated]` on purpose (fails CI if committed).
- Snapshot at 2x for sharper files: `.with_pixels_per_point(2.0)`; files get larger. Keep `with_os(..)` fixed (default `Nix`) so shortcut text does not vary by OS.
- Video: feature `video`, env `KITTEST_RECORD=1` (mp4 to `tests/snapshots/recordings`) or `open`; needs ffmpeg.

## Minimal snapshot test
```rust
#[test]
fn list_view() {
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(400.0, 300.0)).build_ui(|ui| {
        ui.label("PR Watch");
        ui.button("Refresh");        // gets name "Refresh" automatically
    });
    harness.run();
    harness.snapshot("list_view");   // tests/snapshots/list_view.png
}
```
