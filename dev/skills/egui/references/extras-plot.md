# egui_extras 0.37 and egui_plot 0.38 (verified against source on disk)

Paths relative to `egui_extras-0.37.0/` and `egui_plot-0.38.0/`. egui_plot 0.38 depends on egui 0.37.0. Neither crate ships a CHANGELOG.

## egui_extras: features and setup  (Cargo.toml, src/lib.rs)
- Default feature: `file` loader dep only (`default = ["dep:mime_guess2"]`). Table/Strip need no feature.
- Optional: `image`, `svg`, `gif`, `webp`, `http`, `file`, `all_loaders`, `syntect` (syntax highlighting), `datepicker`, `serde`.
- Images: `egui_extras::install_image_loaders(&ctx)` (once, e.g. in `cc.egui_ctx`), then `ui.image(egui::include_image!("x.png"))`.
- Exports: `TableBuilder, Column, Table, TableBody, TableRow, StripBuilder, Strip, Size, DatePickerButton (datepicker), SvgGlyph, syntax_highlighting::{code_view_ui, highlight}`.

## TableBuilder  (src/table.rs)
```rust
use egui_extras::{TableBuilder, Column};
TableBuilder::new(ui)                       // &mut Ui (not a Context)
    .id_salt("prs")                         // REQUIRED if 2+ tables in one Ui
    .striped(true)                          // default = visuals.striped
    .resizable(true)                        // fallback for columns without .resizable(..)
    .sense(egui::Sense::click())            // default Sense::hover(); applies to header AND body cells
    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
    .column(Column::auto().at_least(60.0))
    .column(Column::initial(120.0).range(80.0..=300.0).resizable(true))
    .column(Column::exact(24.0))
    .column(Column::remainder().clip(true))
    .header(22.0, |mut header| {            // header: fn(TableRow)
        header.col(|ui| { ui.strong("Title"); });
    })
    .body(|mut body| {                      // body: fn(TableBody)
        body.row(20.0, |mut row| { row.col(|ui| { ui.label("x"); }); });
    });
```
- `Column`: `auto()`, `auto_with_initial_suggestion(f)`, `initial(w)`, `exact(w)`, `remainder()`; modifiers `.resizable(bool)`, `.clip(bool)`, `.at_least(f)`, `.at_most(f)`, `.range(impl Into<Rangef>)`, `.auto_size_this_frame(bool)`.
- Declare every column with `.column(..)`/`.columns(Column, count)` BEFORE `.header()`/`.body()`. Adding more `row.col(..)` than columns logs/panics (`log_or_panic!`).
- Last `Column::remainder()` is never resizable. Several remainders share space equally. Double-click on a resize handle auto-sizes that column.
- Scroll options: `.vscroll(bool)` (default true), `.min_scrolled_height(f)` (default 200.0), `.max_scroll_height(f)`, `.auto_shrink([bool;2])` (default `[true,true]`), `.stick_to_bottom(bool)`, `.scroll_to_row(i, Some(Align::Center))`, `.vertical_scroll_offset(f)`, `.scroll_bar_visibility(..)`, `.animate_scrolling(bool)`, `.drag_to_scroll(DragScroll::{Never,OnTouch,Always})`, `.reset()` (clear stored widths).
- A table takes the full available height. To put things below it, use `StripBuilder` or set `.max_scroll_height(h)`.
- `.header(height, |mut header| ..)` returns `Table`; `.body(..)` works on both `TableBuilder` and `Table`; returns `ScrollAreaOutput<()>`.
- Body rows:
  - `body.row(height, |mut row| ..)` one row (renders all, slow for large N).
  - `body.rows(row_height, total_rows, |mut row| ..)` virtualized; uses `row.index()`.
  - `body.heterogeneous_rows(heights_iter: impl Iterator<Item=f32>, |mut row| ..)`.
- `TableRow`: `col(|ui| ..) -> (Rect, Response)`, `index() -> usize`, `col_index()`, `set_selected(bool)` (highlight; call BEFORE `col`), `set_hovered(bool)`, `set_overline(bool)`, `response() -> Response` (union of cells so far; call AFTER at least one `col`).
- `TableBody`: `row`, `rows`, `heterogeneous_rows`, `ui_mut()`, `max_rect()`, `widths()`.

### Clickable rows
```rust
.sense(egui::Sense::click())            // on the builder
.body(|body| body.rows(22.0, items.len(), |mut row| {
    let i = row.index();
    row.set_selected(self.selected == Some(i));
    row.col(|ui| { ui.label(&items[i].title); });
    row.col(|ui| { ui.label(&items[i].author); });
    if row.response().clicked() { self.selected = Some(i); }
}))
```
- Without `.sense(Sense::click())` on the builder, `row.response().clicked()` never fires (default sense is hover only).
- Widgets inside a cell (buttons) get their own response and take the click first.
- Hover highlight of the row is automatic (`hovered_row_index`).

### Sorting is manual (no built-in sort)
```rust
// state: sort_col: usize, sort_asc: bool; items: Vec<Item>
.header(22.0, |mut header| {
    for (i, name) in ["Title", "Author", "Age"].iter().enumerate() {
        let (_, resp) = header.col(|ui| {
            let arrow = if self.sort_col == i { if self.sort_asc { " ^" } else { " v" } } else { "" };
            ui.strong(format!("{name}{arrow}"));
        });
        if resp.clicked() {                    // needs .sense(Sense::click()) on the builder
            if self.sort_col == i { self.sort_asc = !self.sort_asc } else { self.sort_col = i; self.sort_asc = true }
        }
    }
})
```
- Sort the `Vec` (or an index vec) before the table each frame or when the sort state changes; the table only draws what you give it.
- Header cell responses support `clicked()` because the same `sense` is passed to the header layout (table.rs ~line 482).

## StripBuilder  (src/strip.rs, src/sizing.rs)
- `StripBuilder::new(ui).size(Size::exact(100.0)).size(Size::remainder()).sizes(Size, n).clip(bool).cell_layout(Layout).horizontal(|mut strip| { strip.cell(|ui| ..); strip.empty(); strip.strip(|b| ..); }) -> Response`; also `.vertical(..)`.
- `Size::exact(pts)`, `Size::initial(pts)`, `Size::relative(0.3)`, `Size::remainder()`, `.at_least(f)`, `.at_most(f)`.
- `horizontal()` takes all available width; `vertical()` all available height (nothing may follow).

---

## egui_plot 0.38  (src/plot.rs, src/items/*, src/label.rs, src/axis.rs, src/grid.rs)
Everything is re-exported at the crate root: `use egui_plot::{Plot, Line, PlotPoints, Legend, VLine, HLine, LineStyle, Span, FilledArea, Points, Bar, BarChart, GridMark, HoverPosition, AxisHints, uniform_grid_spacer};`

### Plot builder  (plot.rs)
- `Plot::new(id_salt: impl AsIdSalt)` (needs `Hash + Debug`; unique within the Ui).
- `Plot<'a>` and `PlotUi<'a>` carry a lifetime; closures given to `show` and the formatters must live for `'a` (`show` requires `build_fn: FnOnce(&mut PlotUi<'a>) -> R + 'a`). Borrowing locals into closures is allowed; moving `&mut self` fields into both a formatter and the build closure needs care.
- `plot.show(ui, |plot_ui| { plot_ui.line(Line::new("name", points)); }) -> PlotResponse<R> { inner, response, transform, hovered_plot_item }`.
- Size: `.height(f32)`, `.width(f32)`, `.min_size(Vec2)`, `.view_aspect(f32)`, `.data_aspect(f32)`. Default min_size 64x64. Width/height not given: taken from available space or from `view_aspect` (plot.rs ~838).
- Interaction OFF: `.allow_drag(false)`, `.allow_zoom(false)`, `.allow_scroll(false)`, `.allow_boxed_zoom(false)`, `.allow_double_click_reset(false)`, `.allow_axis_zoom_drag(false)`. Each also takes `[bool; 2]` / `Vec2b`. All default true. `.sense(Sense)` default `click_and_drag`.
- Bounds: `.include_x(f64)`, `.include_y(f64)` (e.g. force y to include 0), `.default_x_bounds(min,max)`, `.default_y_bounds(min,max)`, `.auto_bounds(impl Into<Vec2b>)`, `.set_margin_fraction(Vec2)` (default 0.05), `.reset()`. In closure: `plot_ui.set_plot_bounds(PlotBounds::from_min_max([x0,y0],[x1,y1]))`, `set_plot_bounds_x(range)`, `set_plot_bounds_y(range)`.
- Chrome: `.show_axes([bool;2])`, `.show_grid([bool;2])`, `.show_background(bool)`, `.grid_color(Color32)`, `.grid_fade(f32)`, `.show_x(bool)`/`.show_y(bool)` (hover crosshair parts), `.show_crosshair(bool)`, `.cursor_color(Color32)`, `.x_axis_label(text)`, `.y_axis_label(text)`, `.x_axis_position(VPlacement::{Top,Bottom})`, `.y_axis_position(HPlacement::{Left,Right})`, `.y_axis_min_width(f32)`, `.invert_x/invert_y(bool)`, `.link_axis(Id, [bool;2])`, `.link_cursor(Id, ..)`, `.grid_spacing(Rangef)`.
- Removed/renamed: `y_axis_width(digits)` deprecated -> `y_axis_min_width(points)`; `auto_bounds_x()/auto_bounds_y()` deprecated -> `auto_bounds(..)`; `sharp_grid_lines` no-op; `AxisHints::max_digits` -> `min_thickness`.

### Series data
- `Line::new(name: impl Into<String>, series: impl Into<PlotPoints<'a>>)`. NAME COMES FIRST (empty "" name = hidden from legend, still draws).
- `PlotPoints` from: `Vec<[f64; 2]>`, `[f64; 2]`, `&'a [PlotPoint]`, iterator via `.collect::<PlotPoints>()` of `[f64;2]`, `PlotPoints::new(Vec<[f64;2]>)`, `from_ys_f64(&[f64])`, `from_ys_f32`, `from_explicit_callback(|x| y, x_range, n_points)`, `from_parametric_callback(|t| (x, y), t_range, n_points)`.
- `PlotPoint { x: f64, y: f64 }` (y goes up, unlike screen coords).
- Line modifiers: `.color(c)`, `.width(f32)`, `.stroke(impl Into<Stroke>)`, `.style(LineStyle)`, `.fill(y_reference: f32)`, `.fill_alpha(f32)` (default 0.05), `.name(..)`, `.highlight(bool)`, `.allow_hover(bool)`, `.id(hashable)`, `.gradient_color(..)`.
- `Points::new(name, series).shape(MarkerShape::Circle).radius(f32).filled(bool).color(c).stems(y_ref)`.
- `Bar::new(x, height).width(f64).fill(c).name(..)`; `BarChart::new(name, Vec<Bar>).color(c).width(f64).vertical()/horizontal().stack_on(&[&other])`; add with `plot_ui.bar_chart(chart)`.
- Add to plot: `plot_ui.line(Line)`, `.points(Points)`, `.polygon`, `.text(Text)`, `.arrows`, `.hline(HLine)`, `.vline(VLine)`, `.span(Span)`, `.bar_chart`, `.box_plot`, `.heatmap`, `.image`, `.add(impl PlotItem)`.

### VLine / HLine / Span / shaded area / dashed
- `VLine::new(name, x)`, `HLine::new(name, y)` (full-height/width rulers): `.color(c)`, `.width(f32)`, `.stroke(s)`, `.style(LineStyle)`, `.name(..)`, `.highlight(bool)`, `.allow_hover(bool)`.
- Dashed/dotted: `LineStyle::Solid`, `LineStyle::Dashed { length: f32 }`, `LineStyle::Dotted { spacing: f32 }`, helpers `LineStyle::dashed_loose()`, `dashed_dense()`, `dotted_loose()`, `dotted_dense()`. Works on Line, HLine, VLine, Span border.
- Shade under a line: `Line::new(..).fill(0.0).fill_alpha(0.2)` (fills between line and y=0).
- Shade between two curves: `FilledArea::new(name, &xs, &ys_min, &ys_max).fill_color(c).stroke(s)` (equal lengths or panic); add with `plot_ui.add(area)`.
- Shade a band: `Span::new(name, 2.0..=3.0).axis(Axis::X).fill(c).border_color(c).border_style(LineStyle::..).label_align(Align2::..)`; `plot_ui.span(span)`. Axis from `egui_plot::Axis::{X, Y}`.

### Legend
- `Plot::new(..).legend(Legend::default())`; Legend: `.position(Corner::{LeftTop,RightTop,LeftBottom,RightBottom})` (default RightTop), `.text_style(TextStyle)`, `.background_alpha(f32)` (0.75), `.title(&str)`, `.follow_insertion_order(bool)`, `.grouping(LegendGrouping)`, `.color_conflict_handling(..)`, `.hidden_items(iter)`.
- No `.legend(..)` call = no legend. Items with an empty name never appear in it.

### Axis formatters, custom x labels (weekdays)  (axis.rs, grid.rs)
- `Plot::x_axis_formatter(impl Fn(GridMark, &RangeInclusive<f64>) -> String + 'a)`; same for `y_axis_formatter`. `GridMark { value: f64, step_size: f64 }`. Return `""` to hide a label.
- Ticks default to a log-10 grid, so you get labels at fractional values. For one tick per integer day force the grid and filter in the formatter:
```rust
const DAYS: [&str; 7] = ["Mon","Tue","Wed","Thu","Fri","Sat","Sun"];
Plot::new("week").height(160.0)
    .x_grid_spacer(egui_plot::uniform_grid_spacer(|_input| [1.0, 7.0, 7.0]))   // [fine, mid, coarse] step sizes
    .x_axis_formatter(|mark, _range| {
        let v = mark.value;
        if v.fract() == 0.0 && (0.0..7.0).contains(&v) { DAYS[v as usize].to_string() } else { String::new() }
    })
    .include_x(-0.5).include_x(6.5).include_y(0.0)
    .allow_drag(false).allow_zoom(false).allow_scroll(false)
    .show(ui, |p| p.line(Line::new("PRs", vec![[0.0, 3.0], [1.0, 5.0], [2.0, 2.0]])));
```
- `uniform_grid_spacer(impl Fn(GridInput) -> [f64; 3])`, `log_grid_spacer(base: i64)`; raw `x_grid_spacer(impl Fn(GridInput) -> Vec<GridMark>)`. `GridInput { bounds: (f64,f64), base_step_size: f64 }`.
- Multiple/custom axes: `.custom_x_axes(vec![AxisHints::new_x().formatter(..).label("day").placement(VPlacement::Bottom).min_thickness(f32).label_spacing(Rangef).tick_label_color(c).tick_label_font(FontId)])`; `custom_y_axes`.
- Hide ticks entirely: `.show_axes([false, true])`.

### Hover label  (label.rs, plot.rs:427)
- Old `label_formatter(|name: &str, value: &PlotPoint| String)` is GONE. Now `Plot::label_formatter(impl Fn(&HoverPosition<'_>) -> Option<String> + 'a)`.
- `enum HoverPosition<'a> { NearDataPoint { plot_name: &'a str, position: PlotPoint, index: usize }, Elsewhere { position: PlotPoint } }`. Return `None` to show nothing.
- NO tooltip appears unless you set a `label_formatter` (items/mod.rs:300: "Only show tooltip if label_formatter is provided"). `egui_plot::default_label_formatter` is the stock one: `.label_formatter(|p| egui_plot::default_label_formatter(p))`.
```rust
.label_formatter(|pos| match pos {
    HoverPosition::NearDataPoint { plot_name, position, .. } => Some(format!("{plot_name}: {:.0}", position.y)),
    HoverPosition::Elsewhere { .. } => None,
})
```
- Crosshair is separate: `.show_crosshair(false)` / `.show_x(false)` / `.show_y(false)`.
- Bar labels: `BarChart::element_formatter(Box<dyn Fn(&Bar, &BarChart) -> String>)`.
- Pointer in closure: `plot_ui.pointer_coordinate() -> Option<PlotPoint>`, `plot_ui.response()`, `plot_ui.transform()`, `screen_from_plot`, `plot_from_screen`; `PlotResponse::hovered_plot_item: Option<ItemId>`.
- Coordinates overlay: `.coordinates_formatter(Corner::LeftBottom, CoordinatesFormatter::default())`.

### Colors / theme
- Plot uses egui visuals (text color for grid). `.grid_color(c)` overrides. Line default color is auto-assigned unless `.color(c)`.

UNVERIFIED: runtime look of auto tick density on very short plots; whether `Line::fill` uses an f32 y in log-scale axes.
