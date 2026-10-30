// How a table's cells show their words: a row's place, its title (VIP and Building before it, an error's triage line
// under it), a pill, what explains it, when, a sha; faded under "Builds pause here". An open row (a click opened it in
// place) shows its whole title, wrapped, and what the read has about it under that; its other cells stay on its first
// line, as a closed row has them. "Builds pause here" is a slim row of its own.
use crate::icons::Icon;
use crate::parts::pill;
use crate::tables::{Cell, Col, Row};
use crate::theme::{regular, semibold, Tone, AMBER, BODY, CONTROL_HIGH, SMALL, TEXT, TEXT2, TEXT3};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use eframe::egui::{
    self, vec2, Align, Color32, Label, Layout, Rect, RichText, Stroke, Ui, UiBuilder,
};

/// A table row is as high as a control, so a row's button fills it and its words sit in the middle
pub const ROW_HIGH: f32 = CONTROL_HIGH;
pub const TWO_HIGH: f32 = 34.0; // a row with a line under its title: two lines of text and a point of air

/// A pill's tone by its words: a large size, a warning or a parked item amber; an error or a fix that came back red;
/// clean and fixed green
fn pill_tone(words: &str) -> Tone {
    match words {
        "L" | "XL" | "warning" | "parked" => Tone::Warn,
        "error" | "critical" | "came back" => Tone::Bad,
        "clean" => Tone::Good,
        w if w.starts_with("fixed") => Tone::Good,
        _ => Tone::Plain,
    }
}

fn fade(colour: Color32, faded: bool) -> Color32 {
    if faded {
        colour.gamma_multiply(0.55)
    } else {
        colour
    }
}

/// VIP and Building, before a title
fn marks(ui: &mut Ui, r: &Row) {
    if r.vip {
        pill(ui, "VIP", Tone::Vip, false);
    }
    if r.building {
        pill(ui, "Building", Tone::Good, false);
    }
}

pub fn show_cell(ui: &mut Ui, kind: Cell, words: &str, r: &Row, faded: bool) {
    match kind {
        Cell::Number => {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(words).color(fade(TEXT3, faded)));
            });
        }
        Cell::Title => {
            marks(ui, r);
            if r.under.is_empty() {
                ui.add(Label::new(RichText::new(words).color(fade(TEXT, faded))).truncate());
                return;
            }
            // the title over its line, the two centred in the row as one block
            let (top, low) = (regular(BODY), regular(SMALL));
            let high = ui
                .ctx()
                .fonts_mut(|f| f.row_height(&top) + f.row_height(&low))
                + 2.0;
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), high),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        Label::new(RichText::new(words).font(top).color(fade(TEXT, faded)))
                            .truncate(),
                    );
                    ui.add(
                        Label::new(RichText::new(&r.under).font(low).color(fade(TEXT3, faded)))
                            .truncate(),
                    );
                },
            );
        }
        Cell::Pill if !words.is_empty() => {
            pill(ui, words, pill_tone(words), false);
        }
        Cell::Pill => {}
        Cell::Quiet => {
            ui.add(Label::new(RichText::new(words).color(fade(TEXT2, faded))).truncate());
        }
        Cell::Time => {
            ui.add(Label::new(RichText::new(words).color(fade(TEXT3, faded))).truncate());
        }
        Cell::Hash => {
            ui.add(
                Label::new(RichText::new(words).monospace().color(fade(TEXT3, faded))).truncate(),
            );
        }
    }
}

/// An open row's other cells, on its first line as a closed row has them, not in the middle of the open row
pub fn first_line(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let line = Rect::from_min_size(ui.max_rect().min, vec2(ui.max_rect().width(), ROW_HIGH));
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(line)
            .layout(Layout::left_to_right(Align::Center)),
        add,
    );
}

/// The item's lines stay lines ("Why:", "Expected:", each on its own), as Markdown would join them; code stays as it is
fn line_breaks(md: &str) -> String {
    let mut code = false;
    let mut out = String::with_capacity(md.len());
    for line in md.lines() {
        code ^= line.trim_start().starts_with("```");
        out.push_str(line);
        out.push_str(if code || line.trim().is_empty() { "\n" } else { "  \n" });
    }
    out
}

/// An open row's title: whole and wrapped, its marks before it, its triage line, then what the read has about it and
/// the item's Markdown, its first line where a closed row's title is. Gives the height it takes: egui_extras wants a row's height before
/// it is drawn, so the table keeps it for the next frame
pub fn open_title(ui: &mut Ui, words: &str, r: &Row, faded: bool, cache: &mut CommonMarkCache) -> f32 {
    // the wrapped line's first row is a control's height, its words centred in it, as the first line's cells are
    let pad = ((ROW_HIGH - ui.spacing().interact_size.y) / 2.0).max(0.0);
    let all = ui.scope_builder(
        UiBuilder::new()
            .max_rect(ui.max_rect())
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add_space(pad);
            ui.horizontal_wrapped(|ui| {
                marks(ui, r);
                ui.add(Label::new(RichText::new(words).color(fade(TEXT, faded))).wrap());
            });
            if !r.under.is_empty() {
                ui.add(
                    Label::new(
                        RichText::new(&r.under)
                            .font(regular(SMALL))
                            .color(fade(TEXT3, faded)),
                    )
                    .wrap(),
                );
            }
            for line in &r.more {
                ui.add(Label::new(RichText::new(line).color(fade(TEXT2, faded))).wrap());
            }
            if let Some((words, url)) = &r.link {
                crate::controls::web_link(ui, words, url);
            }
            if !r.md.is_empty() {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap); // the table's cell truncates
                CommonMarkViewer::new().show(ui, cache, &line_breaks(&r.md));
            }
            ui.add_space(pad);
        },
    );
    all.response.rect.height()
}

/// A pause line: a slim row, its words in the title's column and egui's separator after them, in amber. With a `last`
/// (a Remove pause) the row is a control's height and `last` draws in the last column
pub fn pause_row(
    body: &mut egui_extras::TableBody<'_>,
    columns: &[Col],
    words: &str,
    mut last: Option<&mut dyn FnMut(&mut Ui)>,
) {
    let high = if last.is_some() { ROW_HIGH } else { 20.0 };
    body.row(high, |mut row| {
        row.set_hovered(false);
        for (i, c) in columns.iter().enumerate() {
            row.col(|ui| {
                if c.cell == Cell::Title {
                    ui.add(Icon::Pause.image(14.0, AMBER));
                    ui.label(RichText::new(words).font(semibold(SMALL)).color(AMBER));
                    ui.visuals_mut().widgets.noninteractive.bg_stroke =
                        Stroke::new(1.0, AMBER.gamma_multiply(0.6));
                    ui.add(egui::Separator::default().horizontal().shrink(0.0));
                } else if let (true, Some(draw)) = (i + 1 == columns.len(), last.as_mut()) {
                    draw(ui);
                }
            });
        }
    });
}
