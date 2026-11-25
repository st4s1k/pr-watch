// The Mac's load in the header bar, left of Live (the maintainer, 2026-10-30: "I wanna see mac load here", "I want some
// text + visuals", "B, cells up to 20"): "Load 12.0 · 10 cores" and 10 cells that fill up to the limit: twice the cores,
// or the setting `testfix.load` in the config when it is set. Above it a ticket session waits and the dev runners yield.
// Above the cores the hover also names the top three processes (`ps`, run only while the hover is open).
// The cores go when the header says so (header.rs: it measures its room). It reads the system at most every 5 s while the header is drawn and never asks for a frame of its own.
use crate::loadpanel::LoadPanel;
use crate::loadreading::Reading;
use crate::theme::{regular, semibold, AMBER, BODY, RAISED, RED, TEXT2, TEXT3};
use crate::widths::Widths;
use eframe::egui::{pos2, vec2, Color32, Context, Id, Label, Rect, Response, RichText, Sense, Ui};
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

    /// The hover: the top processes first when the load is above the cores and `top` is given
    pub fn tip(&self, top: Option<&str>) -> String {
        let twice = if self.limit == 2.0 * self.cores as f32 {
            " (twice the cores)"
        } else {
            ""
        };
        let first = match top {
            Some(t) if self.load > self.cores as f32 => format!("Top now:\n{t}\n"),
            _ => String::new(),
        };
        format!(
            "{first}Mac load: the 1-minute load average, now {:.1}.\nThis Mac has {} cores; one per core is full.\nAbove {}{twice} a ticket session waits and the runners yield.",
            self.load, self.cores, self.limit
        )
    }
}

/// The top three of `ps -Ao pcpu=,comm= -r` as "name 100 %" lines; the name is the last part of the path
pub fn top(ps: &str) -> String {
    ps.lines()
        .filter_map(|l| {
            let l = l.trim();
            let (cpu, comm) = l.split_once(char::is_whitespace)?;
            let name = comm.trim().rsplit('/').next()?;
            Some(format!("{name} {:.0} %", cpu.parse::<f32>().ok()?))
        })
        .take(3)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The top processes now, kept 5 s; run only when the hover asks
fn top_now(ui: &Ui) -> String {
    let id = Id::unique("load-top");
    let kept: Option<(Instant, String)> = ui.data(|d| d.get_temp(id));
    if let Some((_, t)) = kept.filter(|(at, _)| at.elapsed() < EVERY) {
        return t;
    }
    let out = std::process::Command::new("ps")
        .args(["-Ao", "pcpu=,comm=", "-r"])
        .env("LC_ALL", "C")
        .output();
    let t = out
        .map(|o| top(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default();
    ui.data_mut(|d| d.insert_temp(id, (Instant::now(), t.clone())));
    t
}

/// The limit the runners use: `testfix.load` of the config, else twice the cores
pub fn limit_from(config: &Value, cores: usize) -> f32 {
    let set = config
        .pointer("/testfix/load")
        .or_else(|| config.get("testfix.load"));
    set.and_then(Value::as_f64)
        .filter(|n| *n > 0.0)
        .map_or(2.0 * cores as f32, |n| n as f32)
}

pub(crate) fn config() -> Value {
    let path = std::env::var_os("PR_WATCH_CONFIG")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".pr-watch/config.json"))
        });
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
    (got >= 1).then(|| Meter {
        load: one[0] as f32,
        cores,
        limit: limit_from(&config(), cores),
    })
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
    let at = draw(ui, meter, cores);
    let panel = ui.data_mut(|d| {
        d.get_temp_mut_or_insert_with(Id::unique("load-panel"), || LoadPanel::new(Reading::now))
            .clone()
    });
    panel.show(&at);
}

/// How wide the meter is drawn without its cores: "Load", a figure of up to five characters and the cells
pub fn width(ctx: &Context) -> f32 {
    let spacing = ctx.global_style().spacing.item_spacing.x;
    Widths::text(ctx, "Load", regular(BODY))
        + Widths::text(ctx, "888.8", semibold(BODY))
        + CELLS as f32 * 4.0
        - 1.0
        + 2.0 * spacing
}

/// How wide " · N cores" is drawn, with the gap before it; none when the cores cannot be read
pub fn cores_width(ctx: &Context) -> f32 {
    let Ok(n) = std::thread::available_parallelism() else {
        return 0.0;
    };
    Widths::text(ctx, &cores_words(n.get()), regular(BODY))
        + ctx.global_style().spacing.item_spacing.x
}

fn cores_words(cores: usize) -> String {
    format!("\u{b7} {cores} cores")
}

/// The words and the cells; "Load -" with no cells and no colour when there is no reading. The hover sits on each part.
pub fn draw(ui: &mut Ui, meter: Option<Meter>, cores: bool) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let word = |ui: &mut Ui, s: String, f, c| {
            ui.add(Label::new(RichText::new(s).font(f).color(c)).sense(Sense::click()))
        };
        let Some(m) = meter.filter(|m| m.cores > 0) else {
            return word(ui, "Load -".into(), regular(BODY), TEXT3);
        };
        let number = if m.load > m.cores as f32 {
            m.colour()
        } else {
            TEXT2
        };
        let order = if ui.layout().prefer_right_to_left() {
            [3, 2, 1, 0]
        } else {
            [0, 1, 2, 3]
        };
        let mut parts = vec![];
        for part in order {
            let res = match part {
                0 => word(ui, "Load".into(), regular(BODY), TEXT3),
                1 => word(ui, format!("{:.1}", m.load), semibold(BODY), number),
                2 if cores => word(ui, cores_words(m.cores), regular(BODY), TEXT3),
                3 => cells(ui, &m),
                _ => continue,
            };
            parts.push(res.on_hover_ui(|ui| {
                let top = (m.load > m.cores as f32)
                    .then(|| top_now(ui))
                    .filter(|t| !t.is_empty());
                ui.label(m.tip(top.as_deref()));
            }));
        }
        parts
            .into_iter()
            .reduce(|all, part| all.union(part))
            .unwrap_or_else(|| ui.response())
    })
    .inner
}

/// The 10 cells, the filled ones in the load's colour, the rest the plain track
fn cells(ui: &mut Ui, m: &Meter) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(CELLS as f32 * 4.0 - 1.0, 10.0), Sense::click());
    let on = m.cells();
    for i in 0..CELLS {
        let at = Rect::from_min_size(pos2(r.min.x + i as f32 * 4.0, r.min.y), vec2(3.0, 10.0));
        ui.painter()
            .rect_filled(at, 1.0, if i < on { m.colour() } else { RAISED });
    }
    res
}
