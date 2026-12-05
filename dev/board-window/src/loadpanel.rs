use crate::loadreading::{Reading, GB};
use crate::memory::Pressure;
use crate::procs::Group;
use crate::theme::{regular, semibold, AMBER, BODY, RED, TEXT, TEXT2, TEXT3};
use eframe::egui::{
    Align, Color32, Context, Frame, Layout, Popup, PopupCloseBehavior, Response, RichText, Sense,
    Ui,
};
use egui_extras::Column;
use num_traits::ToPrimitive;
use prw_ui::spin::Spin;
use prw_ui::tables::TableParts;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(2);
const WIDTH: f32 = 440.0;
const VALUE: f32 = 84.0;
const TOP: usize = 8;
const MB: u64 = 1024 * 1024;

#[derive(PartialEq)]
enum Kind {
    Head,
    Line,
}

struct Row {
    kind: Kind,
    name: String,
    values: Vec<String>,
    colour: Color32,
}

impl Row {
    fn head(name: &str, values: &[&str]) -> Row {
        Row {
            kind: Kind::Head,
            name: name.into(),
            values: values
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            colour: TEXT3,
        }
    }

    fn line(name: &str, values: Vec<String>) -> Row {
        Row {
            kind: Kind::Line,
            name: name.into(),
            values,
            colour: TEXT2,
        }
    }

    fn tinted(mut self, colour: Color32) -> Row {
        self.colour = colour;
        self
    }

    fn of_group(g: &Group, with_cpu: bool, with_memory: bool) -> Row {
        let mut values = vec![format!("\u{d7}{}", g.count)];
        if with_cpu {
            values.push(LoadPanel::percent(g.cpu));
        }
        if with_memory {
            values.push(LoadPanel::size(g.rss));
        }
        Row::line(&g.name, values)
    }
}

#[derive(Default)]
struct Shared {
    reading: Option<Arc<Reading>>,
    at: Option<Instant>,
    busy: bool,
}

#[derive(Clone)]
pub struct LoadPanel {
    shared: Arc<Mutex<Shared>>,
    read: fn() -> Reading,
}

impl LoadPanel {
    pub fn new(read: fn() -> Reading) -> LoadPanel {
        LoadPanel {
            shared: Arc::default(),
            read,
        }
    }

    pub fn show(&self, anchor: &Response) {
        Popup::from_toggle_button_response(anchor)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .gap(3.0)
            .frame(Frame::popup(&anchor.ctx.global_style()).inner_margin(8))
            .show(|ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing.y = prw_ui::theme::NO_GAP;
                self.refresh(ui.ctx());
                let reading = self
                    .shared
                    .lock()
                    .map(|s| s.reading.clone())
                    .unwrap_or_default();
                match reading {
                    Some(r) => Self::draw(ui, &r),
                    None => Self::reading(ui),
                }
            });
    }

    fn refresh(&self, ctx: &Context) {
        ctx.request_repaint_after(EVERY);
        let Ok(mut s) = self.shared.lock() else {
            return;
        };
        if s.busy || s.at.is_some_and(|at| at.elapsed() < EVERY) {
            return;
        }
        s.busy = true;
        let (shared, read, ctx) = (Arc::clone(&self.shared), self.read, ctx.clone());
        std::thread::spawn(move || {
            let reading = Arc::new(read());
            if let Ok(mut s) = shared.lock() {
                s.reading = Some(reading);
                s.at = Some(Instant::now());
                s.busy = false;
            }
            ctx.request_repaint();
        });
    }

    fn reading(ui: &mut Ui) {
        ui.horizontal(|ui| {
            Spin::spinner(ui, prw_ui::theme::SPINNER_SMALL, TEXT3);
            ui.label(
                RichText::new("Reading\u{2026}")
                    .font(regular(BODY))
                    .color(TEXT3),
            );
        });
    }

    fn draw(ui: &mut Ui, r: &Reading) {
        Self::table(ui, &Self::rows(r));
    }

    fn rows(r: &Reading) -> Vec<Row> {
        let mut rows = vec![
            Row::head("Load", &["1 min", "5 min", "15 min"]),
            Row::line(
                "Average",
                r.load.iter().map(|l| format!("{l:.1}")).collect(),
            ),
            Row::line("Cores", vec![r.cores.to_string()]),
            Row::line("Runners' limit", vec![format!("{:.0}", r.limit)]),
            Row::head("CPU", &["count", "cpu"]),
            Row::line(
                "All cores",
                vec![String::new(), Self::percent(r.cpu_of_all())],
            ),
        ];
        rows.extend(
            r.procs
                .by_cpu(TOP)
                .iter()
                .map(|g| Row::of_group(g, true, false)),
        );
        rows.push(Row::head("Memory", &["count", "memory"]));
        match &r.memory {
            Some(m) => {
                let pressure = match m.pressure {
                    Pressure::Normal => TEXT2,
                    Pressure::Warning => AMBER,
                    Pressure::Critical => RED,
                };
                rows.push(Row::line("RAM used", vec![Self::size(m.used)]));
                rows.push(Row::line("RAM free", vec![Self::size(m.free())]));
                rows.push(Row::line("Pressure", vec![m.pressure.words().into()]).tinted(pressure));
                rows.push(Row::line("Swap used", vec![Self::size(m.swap_used)]));
                rows.push(Row::line("Swap total", vec![Self::size(m.swap_total)]));
            }
            None => rows.push(Row::line("RAM and swap", vec!["not read".into()]).tinted(AMBER)),
        }
        rows.push(
            Row::line("fseventsd memory", vec![Self::size(r.fseventsd())])
                .tinted(r.fseventsd_colour()),
        );
        rows.extend(
            r.procs
                .by_memory(TOP)
                .iter()
                .map(|g| Row::of_group(g, false, true)),
        );
        rows.push(Row::head("What we run", &["count", "cpu", "memory"]));
        let ours = r.procs.ours();
        if ours.is_empty() {
            rows.push(Row::line("Nothing of ours runs", vec![]));
        }
        rows.extend(ours.iter().map(|g| Row::of_group(g, true, true)));
        rows.push(Row::head("Disks", &["used", "free"]));
        rows.push(match r.main {
            Some(s) => Row::line("Main disk", vec![Self::size(s.used()), Self::size(s.free)]),
            None => Row::line("Main disk", vec!["not read".into()]).tinted(AMBER),
        });
        rows.push(match r.builds {
            Some(s) => Row::line(
                "Builds disk",
                vec![Self::size(s.used()), Self::size(s.free)],
            ),
            None => Row::line("Builds disk", vec!["not mounted".into()]).tinted(AMBER),
        });
        rows
    }

    fn table(ui: &mut Ui, rows: &[Row]) {
        let cols = rows.iter().map(|r| r.values.len()).max().unwrap_or(0);
        let high = (ui.ctx().content_rect().height() - 80.0).max(200.0);
        let mut table = TableParts::builder(ui, "load panel")
            .sense(Sense::hover())
            .striped(false);
        let own = rows.len().to_f32().unwrap_or_default() * TableParts::ROW_HIGH;
        table = table
            .vscroll(true)
            .min_scrolled_height(own.min(high))
            .max_scroll_height(high);
        table = table.column(Column::remainder().clip(true));
        for _ in 0..cols {
            table = table.column(Column::exact(VALUE));
        }
        table.body(|mut body| {
            for r in rows {
                body.row(TableParts::ROW_HIGH, |mut row| {
                    let font = if r.kind == Kind::Head {
                        semibold(BODY)
                    } else {
                        regular(BODY)
                    };
                    let name = if r.kind == Kind::Head { TEXT } else { r.colour };
                    row.col(|ui| {
                        ui.label(RichText::new(&r.name).font(font.clone()).color(name));
                    });
                    let skip = cols - r.values.len();
                    for c in 0..cols {
                        row.col(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if let Some(v) = c
                                    .checked_sub(skip)
                                    .and_then(|i| r.values.get(i))
                                    .filter(|v| !v.is_empty())
                                {
                                    let font = if r.kind == Kind::Head {
                                        regular(BODY)
                                    } else {
                                        font.clone()
                                    };
                                    ui.label(RichText::new(v).font(font).color(r.colour));
                                }
                            });
                        });
                    }
                });
            }
        });
    }

    fn percent(n: f32) -> String {
        format!("{n:.0}\u{a0}%")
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
