use crate::reader::estimate::{CostUnit, Estimate};
use crate::reader::itemcosts::{ChartRow, History};
use crate::reader::prices::Prices;
use crate::usage::{legend, Swatch};
use eframe::egui::{self, Color32, Id, RichText, Ui};
use egui_plot::{
    AxisHints, Bar, BarChart, GridMark, HLine, Line, LineStyle, MarkerShape, Plot, PlotPoints,
    PlotUi, Points, Polygon, VLine,
};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_ui::theme::{self, Palette, SMALL};
use prw_ui::weekchart::Y_LABEL_FULL;

const LINES_HIGH: f32 = 90.0;
const BARS_HIGH: f32 = 60.0;
const NEWEST: usize = 10;
const ERROR_LOW: f64 = -100.0;
const ERROR_HIGH: f64 = 300.0;
const AXIS_WIDE: f32 = 44.0;

#[derive(Clone, Copy)]
struct Bounds {
    low: f64,
    high: f64,
}

fn scale(unit: CostUnit) -> Bounds {
    match unit {
        CostUnit::ClaudeWeekPct => Bounds {
            low: -2.6,
            high: 1.2,
        },
        CostUnit::Dollars => Bounds {
            low: -1.6,
            high: 2.2,
        },
        CostUnit::QuotaPct => Bounds {
            low: -1.6,
            high: 2.0,
        },
        CostUnit::Tokens => Bounds {
            low: -1.6,
            high: 1.2,
        },
    }
}

fn axis_marks(unit: CostUnit) -> Vec<(f64, String)> {
    match unit {
        CostUnit::ClaudeWeekPct => [-2.0, -1.0, 0.0, 1.0]
            .iter()
            .map(|m| (*m, format!("{} %", 10f64.powf(*m))))
            .collect(),
        CostUnit::Dollars => vec![
            (-1.0, "$0.10".into()),
            (0.0, "$1".into()),
            (1.0, "$10".into()),
            (2.0, "$100".into()),
        ],
        CostUnit::QuotaPct => vec![
            (-1.0, "0.1 %".into()),
            (0.0, "1 %".into()),
            (1.0, "10 %".into()),
            (2.0, "100 %".into()),
        ],
        CostUnit::Tokens => vec![
            (-1.0, "100k".into()),
            (0.0, "1M".into()),
            (1.0, "10M".into()),
        ],
    }
}

fn format_value(x: f64, unit: CostUnit) -> String {
    match unit {
        CostUnit::ClaudeWeekPct => format!("{} %", Prices::round(x, 2)),
        CostUnit::Dollars => format!("${:.2}", Prices::round(x, 2)),
        CostUnit::QuotaPct => format!("{} %", Estimate::whole_or_tenth(x)),
        CostUnit::Tokens => Estimate::format_tokens(x),
    }
}

pub struct CostChart;

pub fn error_line(h: &History) -> String {
    format!(
        "Error: median {}, last 10 {}",
        error_text(h.median),
        error_text(h.last10)
    )
}

fn signed(x: f64) -> i64 {
    x.round().to_i64().unwrap_or_default()
}

pub fn hover_lines(row: &ChartRow, unit: CostUnit) -> Vec<String> {
    let day = row.shipped.parse::<Timestamp>().map_or(String::new(), |t| {
        t.to_zoned(TimeZone::UTC).strftime("%-d %b").to_string()
    });
    let mut lines = vec![
        row.id.clone(),
        format!("Size {} · shipped {day}", row.size),
        row.estimate.map_or("No estimate".to_string(), |x| {
            format!("Estimate {}", format_value(x, unit))
        }),
        row.real.map_or("Real: not measured".to_string(), |x| {
            format!("Real {}", format_value(x, unit))
        }),
    ];
    if let Some(e) = row.error {
        lines.push(format!("Error {:+} %", signed(e)));
    }
    lines
}

fn log(x: f64, bounds: Bounds) -> f64 {
    x.log10().clamp(bounds.low, bounds.high)
}

fn column(i: usize) -> f64 {
    i.to_f64().unwrap_or_default()
}

fn band(p: &mut PlotUi<'_>, n: usize, bounds: Bounds, faint: Color32) {
    if n == 0 {
        return;
    }
    let from = column(n.saturating_sub(NEWEST)) - 0.5;
    let to = column(n) - 0.5;
    let points = vec![
        [from, bounds.low],
        [to, bounds.low],
        [to, bounds.high],
        [from, bounds.high],
    ];
    p.polygon(
        Polygon::new("", PlotPoints::from(points))
            .fill_color(faint.gamma_multiply(0.12))
            .stroke(egui::Stroke::NONE)
            .allow_hover(false),
    );
}

struct Frame {
    name: &'static str,
    unit: CostUnit,
    high: f32,
    bounds: Bounds,
    n: usize,
    marks: Vec<(f64, String)>,
    shown: Option<usize>,
}

fn plot(
    ui: &mut Ui,
    frame: Frame,
    draw: impl FnOnce(&mut PlotUi<'_>),
) -> (egui::Response, Option<usize>) {
    let t = theme::tokens(ui.ctx());
    let Frame {
        name,
        unit,
        high,
        bounds,
        n,
        marks,
        shown,
    } = frame;
    let step = |named: bool| {
        let mut at = marks.iter().filter(|(_, name)| !named || !name.is_empty());
        at.next()
            .zip(at.next())
            .map_or(1.0, |((first, _), (second, _))| (second - first).abs())
    };
    let (line_step, name_step) = (step(false), step(true));
    let grid: Vec<GridMark> = marks
        .iter()
        .map(|(value, name)| GridMark {
            value: *value,
            step_size: if name.is_empty() {
                line_step
            } else {
                name_step
            },
        })
        .collect();
    ui.visuals_mut().override_text_color = Some(t.faint);
    let out = Plot::new((name, unit))
        .height(high)
        .show_background(false)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_crosshair(false)
        .grid_color(t.hair)
        .default_x_bounds(-0.5, column(n.max(1)) - 0.5)
        .default_y_bounds(bounds.low, bounds.high)
        .reset()
        .show_axes([false, true])
        .x_grid_spacer(|_| vec![])
        .y_grid_spacer(move |_| grid.clone())
        .custom_y_axes(vec![AxisHints::new_y()
            .min_thickness(AXIS_WIDE)
            .label_spacing(0.0..=Y_LABEL_FULL)
            .formatter(move |m, _| {
                marks
                    .iter()
                    .find(|(value, _)| (m.value - value).abs() < 1e-9)
                    .map(|(_, label)| label.clone())
                    .unwrap_or_default()
            })])
        .show(ui, |p| {
            draw(p);
            if let Some(i) = shown {
                p.vline(VLine::new("", column(i)).color(t.faint).width(1.0));
            }
            p.response().hover_pos().map(|pos| p.plot_from_screen(pos))
        });
    ui.visuals_mut().override_text_color = None;
    let at = (n > 0)
        .then(|| {
            out.inner
                .filter(|at| at.x > -0.5 && at.x < column(n) - 0.5)
                .map(|at| (at.x.round().max(0.0).to_usize().unwrap_or_default()).min(n - 1))
        })
        .flatten();
    (out.response, at)
}

impl CostChart {
    pub fn show(ui: &mut Ui, h: &History) {
        let tok = theme::tokens(ui.ctx());
        let n = h.rows.len();
        let id = Id::unique("cost chart hover");
        let shown: Option<usize> = ui.ctx().data(|d| d.get_temp(id));
        ui.horizontal_wrapped(|ui| {
            legend(
                ui,
                &[
                    Swatch::dashed("Estimate", tok.violet),
                    Swatch::line("Real", tok.text),
                    Swatch::ring("real not measured", tok.text),
                ],
            );
        });
        let bounds = scale(h.unit);
        let (r1, a) = plot(
            ui,
            Frame {
                name: "cost lines",
                unit: h.unit,
                high: LINES_HIGH,
                bounds,
                n,
                marks: axis_marks(h.unit),
                shown,
            },
            |p| Self::lines(p, h, bounds, tok),
        );
        ui.horizontal_wrapped(|ui| {
            legend(
                ui,
                &[
                    Swatch::line("over", tok.red),
                    Swatch::line("under", tok.blue),
                    Swatch::dashed(format!("median {}", error_text(h.median)), tok.muted),
                ],
            );
        });
        let marks = [
            (-100.0, ""),
            (0.0, "0 %"),
            (100.0, ""),
            (200.0, "+200 %"),
            (300.0, ""),
        ]
        .map(|(value, name)| (value, name.to_string()))
        .to_vec();
        let error_bounds = Bounds {
            low: ERROR_LOW - 10.0,
            high: ERROR_HIGH + 10.0,
        };
        let (r2, b) = plot(
            ui,
            Frame {
                name: "cost bars",
                unit: h.unit,
                high: BARS_HIGH,
                bounds: error_bounds,
                n,
                marks,
                shown,
            },
            |p| Self::bars(p, h, error_bounds, tok),
        );
        let at = a.or(b);
        ui.ctx().data_mut(|d| {
            if let Some(i) = at {
                d.insert_temp(id, i);
            } else {
                d.remove_temp::<usize>(id);
            }
        });
        for (response, col) in [(r1, a), (r2, b)] {
            if let Some(row) = col.and_then(|i| h.rows.get(i)) {
                response.on_hover_ui_at_pointer(|ui| {
                    for line in hover_lines(row, h.unit) {
                        ui.label(RichText::new(line).size(SMALL));
                    }
                });
            }
        }
        if !h.rows.is_empty() {
            ui.label(RichText::new(error_line(h)).color(tok.muted));
        }
    }

    fn lines(p: &mut PlotUi<'_>, h: &History, bounds: Bounds, t: &Palette) {
        let n = h.rows.len();
        band(p, n, bounds, t.faint);
        let estimate: Vec<[f64; 2]> = h
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.estimate.map(|e| [column(i), log(e, bounds)]))
            .collect();
        p.line(
            Line::new("", PlotPoints::from(estimate))
                .color(t.violet)
                .width(1.5)
                .style(LineStyle::Dashed { length: 6.0 })
                .allow_hover(false),
        );
        let mut piece: Vec<[f64; 2]> = vec![];
        let mut pieces: Vec<Vec<[f64; 2]>> = vec![];
        let mut rings: Vec<[f64; 2]> = vec![];
        for (i, r) in h.rows.iter().enumerate() {
            if let Some(x) = r.real {
                piece.push([column(i), log(x, bounds)]);
            } else {
                pieces.push(std::mem::take(&mut piece));
                if let Some(e) = r.estimate {
                    rings.push([column(i), log(e, bounds)]);
                }
            }
        }
        pieces.push(piece);
        for run in pieces.into_iter().filter(|r| !r.is_empty()) {
            p.points(
                Points::new("", PlotPoints::from(run.clone()))
                    .color(t.text)
                    .radius(2.0)
                    .allow_hover(false),
            );
            p.line(
                Line::new("", PlotPoints::from(run))
                    .color(t.text)
                    .width(1.5)
                    .allow_hover(false),
            );
        }
        p.points(
            Points::new("", PlotPoints::from(rings))
                .shape(MarkerShape::Circle)
                .filled(false)
                .color(t.text)
                .radius(4.0)
                .allow_hover(false),
        );
    }

    fn bars(p: &mut PlotUi<'_>, h: &History, bounds: Bounds, t: &Palette) {
        band(p, h.rows.len(), bounds, t.faint);
        let bar = |i: usize, e: f64, colour: Color32| {
            Bar::new(column(i), e.clamp(ERROR_LOW, ERROR_HIGH))
                .width(0.8)
                .fill(colour.gamma_multiply(0.85))
                .stroke(egui::Stroke::NONE)
        };
        let bars: Vec<Bar> = h
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                r.error
                    .map(|e| bar(i, e, if e > 0.0 { t.red } else { t.blue }))
            })
            .collect();
        p.bar_chart(BarChart::new("", bars).allow_hover(false));
        if let Some(m) = h.median {
            p.hline(
                HLine::new("", m.clamp(ERROR_LOW, ERROR_HIGH))
                    .color(t.muted)
                    .width(1.0)
                    .style(LineStyle::Dashed { length: 4.0 }),
            );
        }
    }
}

fn error_text(x: Option<f64>) -> String {
    x.map_or("–".to_string(), |x| format!("{:+} %", signed(x)))
}
