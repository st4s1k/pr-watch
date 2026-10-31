// The Mac's load in the header bar, left of Live (the maintainer, 2026-10-30: "I wanna see mac load here", "I want some
// text + visuals", "B, cells up to 20"): "Load 12.0 · 10 cores" and 10 cells that fill up to the runners' limit. The
// runners hold new work above that limit: twice the cores, or the setting `testfix.load` in the config when it is set.
// The cores go when the header says so (header.rs: it measures its room). It reads the system at most every 5 s while the header is drawn and never asks for a frame of its own.
use crate::theme::{regular, semibold, AMBER, BODY, RAISED, RED, TEXT2, TEXT3};
use crate::widths;
use eframe::egui::{pos2, vec2, Color32, Context, Id, Rect, Response, RichText, Sense, Ui};
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CELLS: usize = 10;
const EVERY: Duration = Duration::from_secs(5);

/// The 1-minute load, the cores, and the load the runners hold above
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Meter {
    pub load: f32,
    pub cores: usize,
    pub limit: f32,
}

impl Meter {
    /// How many of the 10 cells are full: the limit is spread over them, a part of a cell fills it
    pub fn cells(&self) -> usize {
        if self.limit <= 0.0 {
            return 0;
        }
        ((self.load / (self.limit / CELLS as f32)).ceil().max(0.0) as usize).min(CELLS)
    }

    /// Grey up to the cores, amber above them, red above the limit
    pub fn colour(&self) -> Color32 {
        if self.load > self.limit {
            RED
        } else if self.load > self.cores as f32 {
            AMBER
        } else {
            TEXT3
        }
    }

    pub fn tip(&self) -> String {
        let twice = if self.limit == 2.0 * self.cores as f32 { " (twice the cores)" } else { "" };
        format!(
            "Mac load: the 1-minute load average, now {:.1}.\nThis Mac has {} cores; one per core is full.\nThe runners hold new work above {}{twice}.",
            self.load, self.cores, self.limit
        )
    }
}

/// The limit the runners use: `testfix.load` of the config, else twice the cores
pub fn limit_from(config: &Value, cores: usize) -> f32 {
    let set = config.pointer("/testfix/load").or_else(|| config.get("testfix.load"));
    set.and_then(Value::as_f64).filter(|n| *n > 0.0).map_or(2.0 * cores as f32, |n| n as f32)
}

fn config() -> Value {
    let path = std::env::var_os("PR_WATCH_CONFIG")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".pr-watch/config.json")));
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// The system's load and cores now; none when either cannot be read
fn read() -> Option<Meter> {
    let mut one = [0f64; 1];
    // SAFETY: getloadavg fills at most the one slot we give it.
    let got = unsafe { libc::getloadavg(one.as_mut_ptr(), 1) };
    let cores = std::thread::available_parallelism().ok()?.get();
    (got >= 1).then(|| Meter { load: one[0] as f32, cores, limit: limit_from(&config(), cores) })
}

/// The meter in the header: read again when the last reading is 5 s old
pub fn show(ui: &mut Ui, cores: bool) {
    let id = Id::unique("load-meter");
    let kept: Option<(Instant, Option<Meter>)> = ui.data(|d| d.get_temp(id));
    let meter = match kept {
        Some((at, m)) if at.elapsed() < EVERY => m,
        _ => {
            let m = read();
            ui.data_mut(|d| d.insert_temp(id, (Instant::now(), m)));
            m
        }
    };
    draw(ui, meter, cores);
}

/// How wide the meter is drawn without its cores: "Load", a figure of up to five characters and the cells
pub fn width(ctx: &Context) -> f32 {
    let spacing = ctx.global_style().spacing.item_spacing.x;
    widths::width(ctx, "Load", regular(BODY)) + widths::width(ctx, "888.8", semibold(BODY)) + CELLS as f32 * 4.0 - 1.0 + 2.0 * spacing
}

/// How wide " · N cores" is drawn, with the gap before it; none when the cores cannot be read
pub fn cores_width(ctx: &Context) -> f32 {
    let Ok(n) = std::thread::available_parallelism() else { return 0.0 };
    widths::width(ctx, &cores_words(n.get()), regular(BODY)) + ctx.global_style().spacing.item_spacing.x
}

fn cores_words(cores: usize) -> String {
    format!("\u{b7} {cores} cores")
}

/// The words and the cells; "Load -" with no cells and no colour when there is no reading. The hover sits on each part.
pub fn draw(ui: &mut Ui, meter: Option<Meter>, cores: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let Some(m) = meter.filter(|m| m.cores > 0) else {
            ui.label(RichText::new("Load -").font(regular(BODY)).color(TEXT3));
            return;
        };
        let tip = m.tip();
        let text = |s: String, f, c| RichText::new(s).font(f).color(c);
        let number = if m.load > m.cores as f32 { m.colour() } else { TEXT2 };
        // the header lays its right side out from the right, and a row inside it follows: the parts come last to first
        // there, so the meter still reads "Load 3.2 · 10 cores" and its cells left to right
        let order = if ui.layout().prefer_right_to_left() { [3, 2, 1, 0] } else { [0, 1, 2, 3] };
        for part in order {
            let res = match part {
                0 => ui.label(text("Load".into(), regular(BODY), TEXT3)),
                1 => ui.label(text(format!("{:.1}", m.load), semibold(BODY), number)),
                2 if cores => ui.label(text(cores_words(m.cores), regular(BODY), TEXT3)),
                3 => cells(ui, &m),
                _ => continue,
            };
            res.on_hover_text(&tip);
        }
    });
}

/// The 10 cells, the filled ones in the load's colour, the rest the plain track
fn cells(ui: &mut Ui, m: &Meter) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(CELLS as f32 * 4.0 - 1.0, 10.0), Sense::hover());
    let on = m.cells();
    for i in 0..CELLS {
        let at = Rect::from_min_size(pos2(r.min.x + i as f32 * 4.0, r.min.y), vec2(3.0, 10.0));
        ui.painter().rect_filled(at, 1.0, if i < on { m.colour() } else { RAISED });
    }
    res
}
