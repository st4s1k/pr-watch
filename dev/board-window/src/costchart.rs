use crate::reader::buildcosts;
use crate::reader::itemcosts::{ChartRow, History};
use crate::theme::{ACCENT, LINE, RED, SMALL, TEXT, TEXT2, TEXT3, VIOLET};
use crate::usage::{legend, Swatch};
use eframe::egui::{self, Color32, Id, RichText, Ui};
use egui_plot::{
    AxisHints, Bar, BarChart, GridMark, HLine, Line, LineStyle, MarkerShape, Plot, PlotPoints,
    PlotUi, Points, Polygon, VLine,
};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;

const LINES_HIGH: f32 = 90.0;
const BARS_HIGH: f32 = 60.0;
const NEWEST: usize = 10;
const LOG_LOW: f64 = -2.6;
const LOG_HIGH: f64 = 1.2;
const LOG_MARKS: [f64; 4] = [-2.0, -1.0, 0.0, 1.0];
const ERROR_LOW: f64 = -100.0;
const ERROR_HIGH: f64 = 300.0;
const AXIS_WIDE: f32 = 44.0;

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

pub fn hover_lines(row: &ChartRow) -> Vec<String> {
    let day = row.shipped.parse::<Timestamp>().map_or(String::new(), |t| {
        t.to_zoned(TimeZone::UTC).strftime("%-d %b").to_string()
    });
    let pct = |x: f64| format!("{} %", buildcosts::round(x, 2));
    let mut lines = vec![
        row.id.clone(),
        format!("Size {} · shipped {day}", row.size),
        row.estimate.map_or("No estimate".to_string(), |x| {
            format!("Estimate {}", pct(x))
        }),
        row.real.map_or("Real: not measured".to_string(), |x| {
            format!("Real {}", pct(x))
        }),
    ];
    if let Some(e) = row.error {
        lines.push(format!("Error {:+} %", signed(e)));
    }
    lines
}

fn log(x: f64) -> f64 {
    x.log10().clamp(LOG_LOW, LOG_HIGH)
}

fn column(i: usize) -> f64 {
    i.to_f64().unwrap_or_default()
}

fn band(p: &mut PlotUi<'_>, n: usize, low: f64, high: f64) {
    let from = column(n.saturating_sub(NEWEST)) - 0.5;
    let to = column(n) - 0.5;
    let points = vec![[from, low], [to, low], [to, high], [from, high]];
    p.polygon(
        Polygon::new("", PlotPoints::from(points))
            .fill_color(TEXT3.gamma_multiply(0.12))
            .stroke(egui::Stroke::NONE)
            .allow_hover(false),
    );
}

struct Frame {
    name: &'static str,
    high: f32,
    bounds: (f64, f64),
    n: usize,
    marks: Vec<(f64, String)>,
    shown: Option<usize>,
}

fn plot(
    ui: &mut Ui,
    frame: Frame,
    draw: impl FnOnce(&mut PlotUi<'_>),
) -> (egui::Response, Option<usize>) {
    let Frame {
        name,
        high,
        bounds,
        n,
        marks,
        shown,
    } = frame;
    let grid: Vec<GridMark> = marks
        .iter()
        .map(|(value, _)| GridMark {
            value: *value,
            step_size: 1.0,
        })
        .collect();
    ui.visuals_mut().override_text_color = Some(TEXT3);
    let out = Plot::new(name)
        .height(high)
        .show_background(false)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_crosshair(false)
        .grid_color(LINE)
        .default_x_bounds(-0.5, column(n) - 0.5)
        .default_y_bounds(bounds.0, bounds.1)
        .reset()
        .show_axes([false, true])
        .x_grid_spacer(|_| vec![])
        .y_grid_spacer(move |_| grid.clone())
        .custom_y_axes(vec![AxisHints::new_y().min_thickness(AXIS_WIDE).formatter(
            move |m, _| {
                marks
                    .iter()
                    .find(|(value, _)| (m.value - value).abs() < 1e-9)
                    .map(|(_, label)| label.clone())
                    .unwrap_or_default()
            },
        )])
        .show(ui, |p| {
            draw(p);
            if let Some(i) = shown {
                p.vline(VLine::new("", column(i)).color(TEXT3).width(1.0));
            }
            p.response().hover_pos().map(|pos| p.plot_from_screen(pos))
        });
    ui.visuals_mut().override_text_color = None;
    let at = out
        .inner
        .filter(|at| at.x > -0.5 && at.x < column(n) - 0.5)
        .map(|at| (at.x.round().max(0.0).to_usize().unwrap_or_default()).min(n - 1));
    (out.response, at)
}

impl CostChart {
    pub fn show(ui: &mut Ui, h: &History) {
        let n = h.rows.len();
        let id = Id::unique("cost chart hover");
        let shown: Option<usize> = ui.ctx().data(|d| d.get_temp(id));
        ui.horizontal_wrapped(|ui| {
            legend(
                ui,
                &[
                    Swatch::dashed("Estimate", VIOLET),
                    Swatch::line("Real", TEXT),
                    Swatch::ring("real not measured", TEXT),
                ],
            );
        });
        let marks = LOG_MARKS
            .iter()
            .map(|m| (*m, format!("{} %", 10f64.powf(*m))))
            .collect();
        let (r1, a) = plot(
            ui,
            Frame {
                name: "cost lines",
                high: LINES_HIGH,
                bounds: (LOG_LOW, LOG_HIGH),
                n,
                marks,
                shown,
            },
            |p| Self::lines(p, h),
        );
        ui.horizontal_wrapped(|ui| {
            legend(
                ui,
                &[
                    Swatch::line("over", RED),
                    Swatch::line("under", ACCENT),
                    Swatch::dashed(format!("median {}", error_text(h.median)), TEXT2),
                ],
            );
        });
        let marks = [-100.0, 0.0, 100.0, 200.0, 300.0]
            .iter()
            .map(|m| (*m, format!("{m:+} %").replace("+0", "0")))
            .collect();
        let (r2, b) = plot(
            ui,
            Frame {
                name: "cost bars",
                high: BARS_HIGH,
                bounds: (ERROR_LOW - 10.0, ERROR_HIGH + 10.0),
                n,
                marks,
                shown,
            },
            |p| Self::bars(p, h),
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
                    for line in hover_lines(row) {
                        ui.label(RichText::new(line).size(SMALL));
                    }
                });
            }
        }
        ui.label(RichText::new(error_line(h)).color(TEXT2));
    }

    fn lines(p: &mut PlotUi<'_>, h: &History) {
        let n = h.rows.len();
        band(p, n, LOG_LOW, LOG_HIGH);
        let estimate: Vec<[f64; 2]> = h
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.estimate.map(|e| [column(i), log(e)]))
            .collect();
        p.line(
            Line::new("", PlotPoints::from(estimate))
                .color(VIOLET)
                .width(1.5)
                .style(LineStyle::Dashed { length: 6.0 })
                .allow_hover(false),
        );
        let mut piece: Vec<[f64; 2]> = vec![];
        let mut pieces: Vec<Vec<[f64; 2]>> = vec![];
        let mut rings: Vec<[f64; 2]> = vec![];
        for (i, r) in h.rows.iter().enumerate() {
            if let Some(x) = r.real {
                piece.push([column(i), log(x)]);
            } else {
                pieces.push(std::mem::take(&mut piece));
                if let Some(e) = r.estimate {
                    rings.push([column(i), log(e)]);
                }
            }
        }
        pieces.push(piece);
        for run in pieces.into_iter().filter(|r| !r.is_empty()) {
            p.points(
                Points::new("", PlotPoints::from(run.clone()))
                    .color(TEXT)
                    .radius(2.0)
                    .allow_hover(false),
            );
            p.line(
                Line::new("", PlotPoints::from(run))
                    .color(TEXT)
                    .width(1.5)
                    .allow_hover(false),
            );
        }
        p.points(
            Points::new("", PlotPoints::from(rings))
                .shape(MarkerShape::Circle)
                .filled(false)
                .color(TEXT)
                .radius(4.0)
                .allow_hover(false),
        );
    }

    fn bars(p: &mut PlotUi<'_>, h: &History) {
        band(p, h.rows.len(), ERROR_LOW - 10.0, ERROR_HIGH + 10.0);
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
                    .map(|e| bar(i, e, if e > 0.0 { RED } else { ACCENT }))
            })
            .collect();
        p.bar_chart(BarChart::new("", bars).allow_hover(false));
        if let Some(m) = h.median {
            p.hline(
                HLine::new("", m.clamp(ERROR_LOW, ERROR_HIGH))
                    .color(TEXT2)
                    .width(1.0)
                    .style(LineStyle::Dashed { length: 4.0 }),
            );
        }
    }
}

fn error_text(x: Option<f64>) -> String {
    x.map_or("–".to_string(), |x| format!("{:+} %", signed(x)))
}
