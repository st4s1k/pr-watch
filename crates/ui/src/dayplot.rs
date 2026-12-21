use egui::{Color32, Response};
use egui_plot::PlotPoint;
use num_traits::ToPrimitive;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DayHour {
    pub hour: usize,
    pub total: f64,
    pub builds: f64,
    pub prwatch: f64,
    pub sessions: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DayTotals {
    pub total: f64,
    pub prwatch: f64,
    pub sessions: f64,
    pub max_total: f64,
    pub max_prwatch: f64,
    pub max_sessions: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayClip {
    pub x0: f64,
    pub x1: f64,
    pub left_in: bool,
    pub right_in: bool,
    pub used: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayRoom {
    pub running: f64,
    pub cost: f64,
    pub fits: bool,
    pub ring: Option<[f64; 2]>,
}

pub struct DayPlot<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub prev: Option<&'a str>,
    pub next: Option<&'a str>,
    pub start_hour: usize,
    pub start_min: usize,
    pub end_day: &'a str,
    pub end_hour: usize,
    pub end_min: usize,
    pub from: f64,
    pub to: f64,
    pub base: f64,
    pub floor: f64,
    pub high: f64,
    pub week_colour: Color32,
    pub used: &'a [[f64; 2]],
    pub builds: &'a [[f64; 2]],
    pub prwatch: &'a [[f64; 2]],
    pub calendar: &'a [[f64; 2]],
    pub allowed: &'a [[f64; 2]],
    pub pause: &'a [[f64; 2]],
    pub go_on: &'a [[f64; 2]],
    pub steps: &'a [[f64; 2]],
    pub zig: &'a [[f64; 2]],
    pub extra: &'a [[f64; 2]],
    pub extra_label: Option<&'a str>,
    pub cross: Option<[f64; 2]>,
    pub room: Option<DayRoom>,
    pub hours: &'a [DayHour],
    pub totals: Option<DayTotals>,
    pub active_5h: Option<DayClip>,
    pub five_h_ladder: &'a [[f64; 2]],
    pub five_h_label: Option<&'a str>,
    pub lit_line: Option<&'a str>,
    pub show_gate_legend: bool,
    pub note: &'a str,
}

impl DayPlot<'_> {
    pub(crate) fn heading(&self) -> String {
        if self.end_day.is_empty() {
            self.title.to_string()
        } else {
            format!(
                "{}, {:02}:{:02} to {} {:02}:{:02}",
                self.title,
                self.start_hour % 24,
                self.start_min % 60,
                self.end_day,
                self.end_hour % 24,
                self.end_min % 60
            )
        }
    }

    pub(crate) fn span_hours(&self, hours_count: usize) -> f64 {
        if self.end_day.is_empty() {
            return hours_count.to_f64().unwrap_or(24.0);
        }
        let s = (self.start_hour % 24) * 60 + (self.start_min % 60);
        let e = (self.end_hour % 24) * 60 + (self.end_min % 60);
        let diff = (e + 1440 - s) % 1440;
        let mins = if diff == 0 { 1440 } else { diff };
        mins.to_f64().unwrap_or(1440.0) / 60.0
    }
}

pub struct DayOutcome {
    pub response: Response,
    pub hover: Option<PlotPoint>,
    pub y_max: f64,
    pub y_floor_px: f32,
    pub y_strip_px: Option<f32>,
    pub prev_clicked: bool,
    pub next_clicked: bool,
    pub back_clicked: bool,
}
