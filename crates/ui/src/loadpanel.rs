use crate::loadreading::{Reading, GB};
use crate::memory::Pressure;
use crate::procs::{Group, Procs};
use crate::spin::Spin;
use crate::tables::TableParts;
use crate::theme::{
    regular, semibold, tokens, Palette, BODY, HEADING, NO_GAP, PAD_MARGIN, RADIUS, ROW_GAP,
    RULE_BAR_INDENT, SECTION_GAP, SPINNER_SMALL, STEP_BAR_HIGH,
};
use egui::{
    pos2, vec2, Align, Color32, Context, CornerRadius, FontId, Frame, Layout, Popup,
    PopupCloseBehavior, Rect, Response, RichText, Role, Sense, Stroke, Ui, WidgetInfo,
};
use egui_extras::Column;
use num_traits::ToPrimitive;
use std::fmt::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const REPAINT_AFTER: Duration = Duration::from_secs(2);
const EVERY: f64 = 2.0;
const WIDTH: f32 = 440.0;
const BAR_WIDTH: f32 = 56.0;
const COUNT_WIDTH: f32 = 36.0;
const CPU_WIDTH: f32 = 54.0;
const TOP: usize = 8;
const MB: u64 = 1024 * 1024;
const ALL_OF_OURS: &str = "All of ours";

enum Kind {
    Head,
    Program { share: f32, accent: Color32 },
    Note,
    Total,
}

struct Row {
    kind: Kind,
    name: String,
    count: String,
    cpu: String,
}

impl Row {
    fn head(name: &str) -> Row {
        Row {
            kind: Kind::Head,
            name: name.into(),
            count: "count".into(),
            cpu: "cpu".into(),
        }
    }

    fn program(g: &Group, max_cpu: f32, accent: Color32) -> Row {
        Row {
            kind: Kind::Program {
                share: (g.cpu / max_cpu).clamp(0.0, 1.0),
                accent,
            },
            name: g.name.clone(),
            count: format!("\u{d7}{}", g.count),
            cpu: LoadPanel::percent(g.cpu),
        }
    }

    fn note(text: &str) -> Row {
        Row {
            kind: Kind::Note,
            name: text.into(),
            count: String::new(),
            cpu: String::new(),
        }
    }

    fn total(name: &str, count: Option<usize>, cpu: f32) -> Row {
        Row {
            kind: Kind::Total,
            name: name.into(),
            count: count.map_or_else(String::new, |c| format!("\u{d7}{c}")),
            cpu: LoadPanel::percent(cpu),
        }
    }
}

#[derive(Default)]
struct Shared {
    reading: Option<Arc<Reading>>,
    at: Option<f64>,
    busy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadFor {
    Builds,
    Reviews,
}

#[derive(Clone)]
pub struct LoadPanel {
    shared: Arc<Mutex<Shared>>,
    read: fn() -> Reading,
    about: LoadFor,
}

impl LoadPanel {
    pub fn new(read: fn() -> Reading) -> LoadPanel {
        LoadPanel {
            shared: Arc::default(),
            read,
            about: LoadFor::Builds,
        }
    }

    pub fn without_builds(read: fn() -> Reading) -> LoadPanel {
        LoadPanel {
            shared: Arc::default(),
            read,
            about: LoadFor::Reviews,
        }
    }

    pub fn show(&self, anchor: &Response) {
        let id = Popup::default_response_id(anchor);
        if !anchor.clicked() && !Popup::is_id_open(&anchor.ctx, id) {
            return;
        }
        let t = tokens(&anchor.ctx);
        Popup::from_toggle_button_response(anchor)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .gap(f32::from(RADIUS))
            .frame(
                Frame::popup(&anchor.ctx.global_style())
                    .fill(t.panel)
                    .stroke(Stroke::new(1.0, t.hair))
                    .inner_margin(PAD_MARGIN),
            )
            .show(|ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing.y = NO_GAP;
                let region = ui.interact(
                    Rect::from_min_size(ui.min_rect().min, egui::Vec2::ZERO),
                    ui.scope_id().with("mac-load"),
                    Sense::hover(),
                );
                region.widget_info(|| WidgetInfo::labeled(Role::Dialog, true, "Mac load"));
                self.refresh(ui.ctx());
                let reading = self
                    .shared
                    .lock()
                    .map(|s| s.reading.clone())
                    .unwrap_or_default();
                match reading {
                    Some(r) => Self::draw(ui, &r, self.about),
                    None => Self::reading(ui),
                }
            });
    }

    fn refresh(&self, ctx: &Context) {
        ctx.request_repaint_after(REPAINT_AFTER);
        let now = ctx.input(|i| i.time);
        let Ok(mut s) = self.shared.lock() else {
            return;
        };
        if s.busy || s.at.is_some_and(|at| now - at < EVERY) {
            return;
        }
        s.busy = true;
        s.at = Some(now);
        let (shared, read, ctx) = (Arc::clone(&self.shared), self.read, ctx.clone());
        std::thread::spawn(move || {
            let reading = Arc::new(read());
            if let Ok(mut s) = shared.lock() {
                s.reading = Some(reading);
                s.busy = false;
            }
            ctx.request_repaint();
        });
    }

    pub(crate) fn reading(ui: &mut Ui) {
        let t = tokens(ui.ctx());
        ui.horizontal(|ui| {
            Spin::spinner(ui, SPINNER_SMALL, t.faint);
            ui.label(
                RichText::new("Reading\u{2026}")
                    .font(regular(BODY))
                    .color(t.faint),
            );
        });
    }

    pub(crate) fn draw(ui: &mut Ui, r: &Reading, about: LoadFor) {
        let t = tokens(ui.ctx());
        let ours = r.procs.as_ref().map(Procs::ours).unwrap_or_default();
        Self::summary(ui, r, &ours, t, about);
        ui.add_space(SECTION_GAP);
        Self::table(ui, &Self::rows(r, &ours, t), t);
        ui.add_space(SECTION_GAP);
        Self::footer(ui, r, t, about);
    }

    fn summary(ui: &mut Ui, r: &Reading, ours: &[Group], t: &Palette, about: LoadFor) {
        let (answer, colour) = Self::answer(r, t, about);
        let tip = format!(
            "1 min {:.1} \u{b7} 5 min {:.1} \u{b7} 15 min {:.1}",
            r.load[0], r.load[1], r.load[2]
        );
        ui.label(RichText::new(answer).font(semibold(HEADING)).color(colour))
            .on_hover_text(tip);
        ui.add_space(ROW_GAP);
        let mut load = format!("Load {:.1} on {} cores.", r.load[0], r.cores);
        if about == LoadFor::Builds {
            let _ = write!(load, " Runners wait above {}.", r.limit);
        }
        ui.label(RichText::new(load).font(regular(BODY)).color(t.muted));
        let top_two: Vec<&str> = ours
            .iter()
            .filter(|g| g.name != ALL_OF_OURS)
            .take(2)
            .map(|g| g.name.as_str())
            .collect();
        if !top_two.is_empty() {
            ui.label(
                RichText::new(format!("Mostly: {}", top_two.join(", ")))
                    .font(regular(BODY))
                    .color(t.muted),
            );
        }
    }

    fn answer(r: &Reading, t: &Palette, about: LoadFor) -> (&'static str, Color32) {
        let load = r.load[0];
        if load > r.limit {
            let words = match about {
                LoadFor::Builds => "Busy \u{b7} runners hold new work",
                LoadFor::Reviews => "Busy",
            };
            (words, t.red)
        } else if load > r.cores.to_f32().unwrap_or_default() {
            ("Fine", t.amber)
        } else {
            ("Quiet", t.green)
        }
    }

    fn rows(r: &Reading, ours: &[Group], t: &Palette) -> Vec<Row> {
        let max_cpu = (r.cores.max(1).to_f32().unwrap_or(1.0) * 100.0).max(1.0);
        let mut rows = vec![Row::head("What we run")];
        let (Some(procs), Some(cpu)) = (&r.procs, r.cpu_of_all()) else {
            rows.push(Row::note("Programs not read"));
            return rows;
        };
        let our_programs: Vec<&Group> = ours.iter().filter(|g| g.name != ALL_OF_OURS).collect();
        if our_programs.is_empty() {
            rows.push(Row::note("Nothing of ours runs"));
        } else {
            rows.extend(
                our_programs
                    .iter()
                    .map(|g| Row::program(g, max_cpu, t.builds)),
            );
            if let Some(all) = ours.iter().find(|g| g.name == ALL_OF_OURS) {
                rows.push(Row::total(ALL_OF_OURS, Some(all.count), all.cpu));
            }
        }
        rows.push(Row::head("Rest of the Mac"));
        rows.extend(
            procs
                .rest_by_cpu(TOP)
                .iter()
                .map(|g| Row::program(g, max_cpu, t.muted)),
        );
        rows.push(Row::total("All cores", None, cpu));
        rows
    }

    fn table(ui: &mut Ui, rows: &[Row], t: &Palette) {
        let high = (ui.ctx().content_rect().height() - 160.0).max(160.0);
        let own = rows.len().to_f32().unwrap_or_default() * TableParts::ROW_HIGH;
        ui.scope(|ui| {
            TableParts::builder(ui, "load panel")
                .sense(Sense::hover())
                .striped(false)
                .vscroll(true)
                .min_scrolled_height(own.min(high))
                .max_scroll_height(high)
                .column(Column::remainder().clip(true))
                .column(Column::exact(BAR_WIDTH))
                .column(Column::exact(COUNT_WIDTH))
                .column(Column::exact(CPU_WIDTH))
                .body(|mut body| {
                    for r in rows {
                        body.row(TableParts::ROW_HIGH, |mut row| {
                            Self::draw_row(&mut row, r, t);
                        });
                    }
                });
        });
    }

    fn draw_row(row: &mut egui_extras::TableRow<'_, '_>, r: &Row, t: &Palette) {
        let (font, name_colour, value_colour, indent) = match r.kind {
            Kind::Head => (semibold(BODY), t.text, t.faint, 0.0),
            Kind::Program { .. } | Kind::Note => (regular(BODY), t.muted, t.muted, RULE_BAR_INDENT),
            Kind::Total => (semibold(BODY), t.text, t.text, 0.0),
        };
        row.col(|ui| {
            ui.horizontal(|ui| {
                if indent > 0.0 {
                    ui.add_space(indent);
                }
                ui.label(RichText::new(&r.name).font(font.clone()).color(name_colour));
            });
        });
        row.col(|ui| {
            if let Kind::Program { share, accent } = r.kind {
                Self::bar(ui, share, accent, t.well);
            }
        });
        let value_font = if matches!(r.kind, Kind::Head) {
            regular(BODY)
        } else {
            font
        };
        row.col(|ui| {
            Self::right_value(ui, &r.count, &value_font, value_colour);
        });
        row.col(|ui| {
            Self::right_value(ui, &r.cpu, &value_font, value_colour);
        });
    }

    fn right_value(ui: &mut Ui, text: &str, font: &FontId, colour: Color32) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !text.is_empty() {
                ui.label(RichText::new(text).font(font.clone()).color(colour));
            }
        });
    }

    fn bar(ui: &mut Ui, share: f32, fill: Color32, track: Color32) {
        let (rect, _) =
            ui.allocate_exact_size(vec2(BAR_WIDTH, TableParts::ROW_HIGH), Sense::hover());
        let y = rect.center().y - STEP_BAR_HIGH / 2.0;
        let full = Rect::from_min_size(pos2(rect.min.x, y), vec2(rect.width(), STEP_BAR_HIGH));
        let corner = CornerRadius::same(RADIUS);
        ui.painter().rect_filled(full, corner, track);
        let filled = (rect.width() * share).max(0.0);
        if filled > 0.0 {
            let part = Rect::from_min_size(full.min, vec2(filled, STEP_BAR_HIGH));
            ui.painter().rect_filled(part, corner, fill);
        }
    }

    fn footer(ui: &mut Ui, r: &Reading, t: &Palette, about: LoadFor) {
        let (mem_text, mem_colour) = Self::memory_line(r, t);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Memory").font(semibold(BODY)).color(t.text));
            ui.label(
                RichText::new(mem_text)
                    .font(regular(BODY))
                    .color(mem_colour),
            );
        });
        ui.add_space(ROW_GAP);
        let (disk_text, disk_colour) = Self::disks_line(r, t, about);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Disks").font(semibold(BODY)).color(t.text));
            ui.label(
                RichText::new(disk_text)
                    .font(regular(BODY))
                    .color(disk_colour),
            );
        });
    }

    fn memory_line(r: &Reading, t: &Palette) -> (String, Color32) {
        match &r.memory {
            Some(m) => {
                let colour = match m.pressure {
                    Pressure::Normal => t.muted,
                    Pressure::Warning => t.amber,
                    Pressure::Critical => t.red,
                };
                let text = format!(
                    "{} of {} used \u{b7} pressure {} \u{b7} swap {} of {}",
                    Self::size(m.used),
                    Self::size(m.total),
                    m.pressure.words(),
                    Self::size(m.swap_used),
                    Self::size(m.swap_total),
                );
                (text, colour)
            }
            None => ("not read".into(), t.amber),
        }
    }

    fn disks_line(r: &Reading, t: &Palette, about: LoadFor) -> (String, Color32) {
        let main = match r.main {
            Some(s) => format!("Main {} free", Self::size(s.free)),
            None => "Main not read".into(),
        };
        if about == LoadFor::Reviews {
            let colour = if r.main.is_none() { t.amber } else { t.muted };
            return (main, colour);
        }
        let builds = match r.builds {
            Some(s) => format!("Builds {} free", Self::size(s.free)),
            None => "Builds not mounted".into(),
        };
        let colour = if r.main.is_none() || r.builds.is_none() {
            t.amber
        } else {
            t.muted
        };
        (format!("{main} \u{b7} {builds}"), colour)
    }

    fn percent(n: f32) -> String {
        format!("{:.0}\u{a0}%", n.abs())
    }

    fn size(bytes: u64) -> String {
        let float = |n: u64| n.to_f64().unwrap_or_default();
        match bytes {
            b if b >= 10 * GB => format!("{:.0}\u{a0}GB", float(b) / float(GB)),
            b if b >= GB => format!("{:.1}\u{a0}GB", float(b) / float(GB)),
            b => format!("{}\u{a0}MB", b / MB),
        }
    }
}
