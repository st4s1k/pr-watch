use crate::loadpanel::LoadPanel;
use crate::loadreading::Reading;
use crate::theme::{self, regular, semibold, Palette, Tone, BODY};
use crate::whole::Whole;
use egui::{pos2, vec2, Color32, Context, Id, Label, Rect, Response, RichText, Sense, Ui};
use num_traits::ToPrimitive;
use serde_json::Value;
use std::path::PathBuf;

const CELLS: u8 = 10;
const CELL_W: f32 = 3.0;
const CELL_H: f32 = 10.0;
const CELL_STEP: f32 = 4.0;
const CELL_CORNER: f32 = 1.0;
const EVERY: f64 = 5.0;

#[derive(Clone, Copy)]
pub struct MeterSource {
    pub show_builds: bool,
    pub read_reading: fn() -> Reading,
    pub run_command: fn(&str, &[&str]) -> String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MeterShow {
    pub cores: bool,
    pub cells: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MeterColours {
    pub label: Color32,
    pub number: Color32,
    pub quiet: Color32,
    pub warn: Color32,
    pub high: Color32,
    pub empty_cell: Color32,
}

impl MeterColours {
    pub fn from_palette(t: &Palette) -> Self {
        Self {
            label: t.on_chrome_muted,
            number: t.on_chrome,
            quiet: t.on_chrome_muted,
            warn: t.on_chrome_tone(Tone::Amber),
            high: t.on_chrome_tone(Tone::Red),
            empty_cell: t.chrome_active,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Meter {
    pub load: f32,
    pub cores: usize,
    pub limit: f32,
}

impl Meter {
    fn of(reading: &Reading) -> Self {
        Self {
            load: reading.load[0],
            cores: reading.cores,
            limit: reading.limit,
        }
    }

    pub fn cells(&self) -> usize {
        if self.limit <= 0.0 {
            return 0;
        }
        let lit = (self.load / (self.limit / f32::from(CELLS))).ceil();
        Whole::count(f64::from(lit)).min(usize::from(CELLS))
    }

    fn cores_f32(&self) -> f32 {
        self.cores.to_f32().unwrap_or_default()
    }

    pub fn colour(&self, t: &Palette) -> Color32 {
        if self.load > self.limit {
            t.red
        } else if self.load > self.cores_f32() {
            t.amber
        } else {
            t.faint
        }
    }

    pub fn colour_in(&self, t: &Palette) -> Color32 {
        self.colour_with(MeterColours::from_palette(t))
    }

    fn colour_with(&self, colours: MeterColours) -> Color32 {
        if self.load > self.limit {
            colours.high
        } else if self.load > self.cores_f32() {
            colours.warn
        } else {
            colours.quiet
        }
    }

    pub fn tip(&self, top: Option<&str>) -> String {
        let twice = if (self.limit - 2.0 * self.cores_f32()).abs() < f32::EPSILON {
            " (twice the cores)"
        } else {
            ""
        };
        let first = match top {
            Some(t) if self.load > self.cores_f32() => format!("Top now:\n{t}\n"),
            _ => String::new(),
        };
        format!(
            "{first}Mac load: the 1-minute load average, now {:.1}.\nThis Mac has {} cores; one per core is full.\nAbove {}{twice} a ticket session waits and the runners yield.",
            self.load, self.cores, self.limit
        )
    }
}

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

fn top_now(ui: &Ui, run_command: fn(&str, &[&str]) -> String) -> String {
    let now = ui.input(|i| i.time);
    let id = Id::unique("load-top");
    let kept: Option<(f64, String)> = ui.data(|d| d.get_temp(id));
    if let Some((_, t)) = kept.filter(|(at, _)| now - *at < EVERY) {
        return t;
    }
    let t = top(&run_command("ps", &["-Ao", "pcpu=,comm=", "-r"]));
    ui.data_mut(|d| d.insert_temp(id, (now, t.clone())));
    t
}

pub fn limit_from(config: &Value, cores: usize) -> f32 {
    let set = config
        .pointer("/testfix/load")
        .or_else(|| config.get("testfix.load"));
    let twice = 2.0 * cores.to_f32().unwrap_or_default();
    set.and_then(Value::as_f64)
        .filter(|n| *n > 0.0)
        .map_or(twice, |n| n.to_f32().unwrap_or_default())
}

pub fn config() -> Value {
    let path = std::env::var_os("PR_WATCH_CONFIG")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".pr-watch/config.json"))
        });
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

#[cfg(unix)]
fn read() -> Option<Meter> {
    let mut one = [0f64; 1];
    let got = unsafe { libc::getloadavg(one.as_mut_ptr(), 1) };
    let cores = std::thread::available_parallelism().ok()?.get();
    (got >= 1).then(|| Meter {
        load: one[0].to_f32().unwrap_or_default(),
        cores,
        limit: limit_from(&config(), cores),
    })
}

#[cfg(not(unix))]
fn read() -> Option<Meter> {
    None
}

fn fixed_id() -> Id {
    Id::unique("load-fixed")
}

pub fn fix(ctx: &Context, reading: fn() -> Reading) {
    ctx.data_mut(|d| d.insert_temp(fixed_id(), reading));
}

pub fn show_with(ui: &mut Ui, shown: MeterShow, colours: MeterColours, source: MeterSource) {
    let fixed: Option<fn() -> Reading> = ui.data(|d| d.get_temp(fixed_id()));
    let read_reading = fixed.unwrap_or(source.read_reading);
    let now = ui.input(|i| i.time);
    let id = Id::unique("load-meter");
    let kept: Option<(f64, Option<Meter>)> = ui.data(|d| d.get_temp(id));
    let meter = match kept {
        Some((at, m)) if now - at < EVERY => m,
        _ => {
            let m = fixed.map_or_else(read, |reading| Some(Meter::of(&reading())));
            ui.data_mut(|d| d.insert_temp(id, (now, m)));
            m
        }
    };
    let at = draw_with(ui, meter, shown, colours, Some(source.run_command));
    let panel_id = Id::unique(if source.show_builds {
        "load-panel-dev"
    } else {
        "load-panel-std"
    });
    let panel = ui.data_mut(|d| {
        d.get_temp_mut_or_insert_with(panel_id, || {
            if source.show_builds {
                LoadPanel::new(read_reading)
            } else {
                LoadPanel::without_builds(read_reading)
            }
        })
        .clone()
    });
    panel.show(&at);
}

pub fn cells_width() -> f32 {
    f32::from(CELLS) * CELL_STEP - (CELL_STEP - CELL_W)
}

pub fn text_width(ctx: &Context) -> f32 {
    let id = Id::unique("load-meter-text-w");
    let words_w = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or_else(|| {
        let w = crate::parts::text_width(ctx, "Load", regular(BODY))
            + crate::parts::text_width(ctx, "888.8", semibold(BODY));
        ctx.data_mut(|d| d.insert_temp(id, w));
        w
    });
    words_w + ctx.global_style().spacing.item_spacing.x
}

pub fn width(ctx: &Context) -> f32 {
    text_width(ctx) + cells_width() + ctx.global_style().spacing.item_spacing.x
}

pub fn cores_width(ctx: &Context) -> f32 {
    let Ok(n) = std::thread::available_parallelism() else {
        return 0.0;
    };
    let id = Id::unique("load-meter-cores-w");
    let words_w = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or_else(|| {
        let w = crate::parts::text_width(ctx, &cores_words(n.get()), regular(BODY));
        ctx.data_mut(|d| d.insert_temp(id, w));
        w
    });
    words_w + ctx.global_style().spacing.item_spacing.x
}

fn cores_words(cores: usize) -> String {
    format!("\u{b7} {cores} cores")
}

pub fn draw(ui: &mut Ui, meter: Option<Meter>, cores: bool) -> Response {
    let colours = MeterColours::from_palette(theme::tokens(ui.ctx()));
    draw_with(ui, meter, MeterShow { cores, cells: true }, colours, None)
}

pub fn draw_with(
    ui: &mut Ui,
    meter: Option<Meter>,
    shown: MeterShow,
    colours: MeterColours,
    run_command: Option<fn(&str, &[&str]) -> String>,
) -> Response {
    ui.horizontal(|ui| {
        if (ui.spacing().item_spacing.x - theme::SMALL_GAP).abs() > f32::EPSILON {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
        }
        let word = |ui: &mut Ui, s: String, f, c| {
            ui.add(Label::new(RichText::new(s).font(f).color(c)).sense(Sense::click()))
        };
        let Some(m) = meter.filter(|m| m.cores > 0) else {
            return word(ui, "Load -".into(), regular(BODY), colours.label);
        };
        let number = if m.load > m.cores_f32() {
            m.colour_with(colours)
        } else {
            colours.number
        };
        let order = if ui.layout().prefer_right_to_left() {
            [3, 2, 1, 0]
        } else {
            [0, 1, 2, 3]
        };
        let mut all: Option<Response> = None;
        for part in order {
            let res = match part {
                0 => word(ui, "Load".into(), regular(BODY), colours.label),
                1 => word(ui, format!("{:.1}", m.load), semibold(BODY), number),
                2 if shown.cores => word(ui, cores_words(m.cores), regular(BODY), colours.label),
                3 if shown.cells => cells(ui, &m, colours),
                _ => continue,
            };
            all = Some(match all {
                Some(prev) => prev.union(res),
                None => res,
            });
        }
        all.unwrap_or_else(|| ui.response()).on_hover_ui(|ui| {
            let top = (m.load > m.cores_f32())
                .then(|| run_command.map(|run| top_now(ui, run)))
                .flatten()
                .filter(|t| !t.is_empty());
            ui.label(m.tip(top.as_deref()));
        })
    })
    .inner
}

fn cells(ui: &mut Ui, m: &Meter, colours: MeterColours) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(cells_width(), CELL_H), Sense::click());
    res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, ui.is_enabled(), "Load meter"));
    let on = m.cells();
    for i in 0..CELLS {
        let left = r.min.x + f32::from(i) * CELL_STEP;
        let at = Rect::from_min_size(pos2(left, r.min.y), vec2(CELL_W, CELL_H));
        let fill = if usize::from(i) < on {
            m.colour_with(colours)
        } else {
            colours.empty_cell
        };
        ui.painter().rect_filled(at, CELL_CORNER, fill);
    }
    res
}
