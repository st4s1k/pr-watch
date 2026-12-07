use crate::loadpanel::LoadPanel;
use crate::loadreading::Reading;
use crate::whole::Whole;
use crate::widths::Widths;
use eframe::egui::{pos2, vec2, Color32, Context, Id, Label, Rect, Response, RichText, Sense, Ui};
use num_traits::ToPrimitive;
use prw_ui::theme::{regular, semibold, Palette, BODY};
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CELLS: u8 = 10;
const EVERY: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Meter {
    pub load: f32,
    pub cores: usize,
    pub limit: f32,
}

impl Meter {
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

    pub fn colour_in(&self, t: &prw_ui::theme::Palette) -> Color32 {
        if self.load > self.limit {
            t.on_chrome_tone(prw_ui::theme::Tone::Red)
        } else if self.load > self.cores_f32() {
            t.on_chrome_tone(prw_ui::theme::Tone::Amber)
        } else {
            t.on_chrome_muted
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

pub fn limit_from(config: &Value, cores: usize) -> f32 {
    let set = config
        .pointer("/testfix/load")
        .or_else(|| config.get("testfix.load"));
    let twice = 2.0 * cores.to_f32().unwrap_or_default();
    set.and_then(Value::as_f64)
        .filter(|n| *n > 0.0)
        .map_or(twice, |n| n.to_f32().unwrap_or_default())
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

pub fn width(ctx: &Context) -> f32 {
    let spacing = ctx.global_style().spacing.item_spacing.x;
    Widths::text(ctx, "Load", regular(BODY))
        + Widths::text(ctx, "888.8", semibold(BODY))
        + f32::from(CELLS) * 4.0
        - 1.0
        + 2.0 * spacing
}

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

pub fn draw(ui: &mut Ui, meter: Option<Meter>, cores: bool) -> Response {
    let t = prw_ui::theme::tokens(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let word = |ui: &mut Ui, s: String, f, c| {
            ui.add(Label::new(RichText::new(s).font(f).color(c)).sense(Sense::click()))
        };
        let Some(m) = meter.filter(|m| m.cores > 0) else {
            return word(ui, "Load -".into(), regular(BODY), t.on_chrome_muted);
        };
        let number = if m.load > m.cores_f32() {
            m.colour_in(t)
        } else {
            t.on_chrome
        };
        let order = if ui.layout().prefer_right_to_left() {
            [3, 2, 1, 0]
        } else {
            [0, 1, 2, 3]
        };
        let mut parts = vec![];
        for part in order {
            let res = match part {
                0 => word(ui, "Load".into(), regular(BODY), t.on_chrome_muted),
                1 => word(ui, format!("{:.1}", m.load), semibold(BODY), number),
                2 if cores => word(ui, cores_words(m.cores), regular(BODY), t.on_chrome_muted),
                3 => cells(ui, &m),
                _ => continue,
            };
            parts.push(res.on_hover_ui(|ui| {
                let top = (m.load > m.cores_f32())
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

fn cells(ui: &mut Ui, m: &Meter) -> Response {
    let t = prw_ui::theme::tokens(ui.ctx());
    let (r, res) = ui.allocate_exact_size(vec2(f32::from(CELLS) * 4.0 - 1.0, 10.0), Sense::click());
    let on = m.cells();
    for i in 0..CELLS {
        let left = r.min.x + f32::from(i) * 4.0;
        let at = Rect::from_min_size(pos2(left, r.min.y), vec2(3.0, 10.0));
        let fill = if usize::from(i) < on {
            m.colour_in(t)
        } else {
            t.chrome_active
        };
        ui.painter().rect_filled(at, 1.0, fill);
    }
    res
}
