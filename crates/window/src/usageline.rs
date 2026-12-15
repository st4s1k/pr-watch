use eframe::egui::text::LayoutJob;
use eframe::egui::{self, CursorIcon, Pos2, Response, Role, Sense, TextFormat, Ui};
use prw_dev::reader::usage::Usage;
use prw_dev::usage::UsageCard;
use prw_ui::theme::{self, Tone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageFit {
    Full,
    NoFable,
    WeekOnly,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageLine {
    pub window: Option<u32>,
    pub week: u32,
    pub left_pct: u32,
    pub left_time: String,
    pub reset: String,
    pub tight: bool,
}

impl UsageLine {
    pub fn from_usage(usage: &Usage) -> Option<Self> {
        let line = usage.line()?;
        let week_f = usage.used().unwrap_or(line.week);
        let week = whole_pct(week_f);
        let left_pct = 100_u32.saturating_sub(week);
        let window = (!line.no_window)
            .then_some(line.window)
            .flatten()
            .map(whole_pct);
        let left_time = remaining_time(usage);
        let reset = line.reset();
        let tight = UsageCard::tone(usage) == Tone::Red;
        Some(Self {
            window,
            week,
            left_pct,
            left_time,
            reset,
            tight,
        })
    }

    pub fn text(&self, fit: UsageFit) -> String {
        match fit {
            UsageFit::Full => match (self.window, self.left_time.is_empty()) {
                (Some(w), false) => format!(
                    "fable {w} % \u{b7} week {} % \u{b7} {} % left for {}",
                    self.week, self.left_pct, self.left_time
                ),
                (Some(w), true) => format!("fable {w} % \u{b7} week {} %", self.week),
                (None, false) => format!(
                    "week {} % \u{b7} {} % left for {}",
                    self.week, self.left_pct, self.left_time
                ),
                (None, true) => format!("week {} %", self.week),
            },
            UsageFit::NoFable => {
                if self.left_time.is_empty() {
                    format!("week {} %", self.week)
                } else {
                    format!(
                        "week {} % \u{b7} {} % left for {}",
                        self.week, self.left_pct, self.left_time
                    )
                }
            }
            UsageFit::WeekOnly => format!("week {} %", self.week),
            UsageFit::None => String::new(),
        }
    }

    pub fn fit_with(&self, free_width: f32, measure: impl Fn(&str) -> f32) -> UsageFit {
        if free_width <= 0.0 {
            return UsageFit::None;
        }
        if self.window.is_some() && measure(&self.text(UsageFit::Full)) <= free_width {
            return UsageFit::Full;
        }
        if !self.left_time.is_empty() && measure(&self.text(UsageFit::NoFable)) <= free_width {
            return UsageFit::NoFable;
        }
        if measure(&self.text(UsageFit::WeekOnly)) <= free_width {
            return UsageFit::WeekOnly;
        }
        UsageFit::None
    }

    pub fn tooltip(&self) -> String {
        if self.reset.is_empty() {
            "Press to see Usage".to_string()
        } else {
            format!("Resets {}\nPress to see Usage", self.reset)
        }
    }

    pub fn draw(&self, ui: &mut Ui) -> Option<Response> {
        self.draw_within(ui, ui.available_width())
    }

    pub fn draw_within(&self, ui: &mut Ui, max_width: f32) -> Option<Response> {
        let free = ui.available_width().min(max_width);
        let t = theme::tokens(ui.ctx());
        let fit = self.fit_exact(free, |candidate| {
            ui.painter()
                .layout_job(self.layout_job(candidate, t, false))
                .size()
                .x
        });
        if fit == UsageFit::None {
            return None;
        }
        let label = self.text(fit);
        let job = self.layout_job(fit, t, false);
        let galley = ui.painter().layout_job(job);
        let width = galley.size().x;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, theme::STATUS), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, &label));
        let job = self.layout_job(fit, t, response.hovered());
        let galley = ui.painter().layout_job(job);
        let at = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, t.on_chrome);
        let response = prw_ui::widgets::tooltip(response, &self.tooltip());
        Some(response.on_hover_cursor(CursorIcon::PointingHand))
    }

    fn fit_exact(&self, free_width: f32, measure: impl Fn(UsageFit) -> f32) -> UsageFit {
        if free_width <= 0.0 {
            return UsageFit::None;
        }
        if self.window.is_some() && measure(UsageFit::Full) <= free_width {
            return UsageFit::Full;
        }
        if !self.left_time.is_empty() && measure(UsageFit::NoFable) <= free_width {
            return UsageFit::NoFable;
        }
        if measure(UsageFit::WeekOnly) <= free_width {
            return UsageFit::WeekOnly;
        }
        UsageFit::None
    }

    fn layout_job(&self, fit: UsageFit, t: &theme::Palette, hovered: bool) -> LayoutJob {
        let mut job = LayoutJob::default();
        let muted = if hovered {
            t.on_chrome
        } else {
            t.on_chrome_muted
        };
        let strong = t.on_chrome;
        let red = t.on_chrome_tone(Tone::Red);
        let reg = TextFormat::simple(theme::regular(theme::STATUS_TEXT), muted);
        let num = TextFormat::simple(theme::semibold(theme::STATUS_TEXT), strong);
        let tail_reg = TextFormat::simple(
            theme::regular(theme::STATUS_TEXT),
            if self.tight { red } else { muted },
        );
        let tail_num = TextFormat::simple(
            theme::semibold(theme::STATUS_TEXT),
            if self.tight { red } else { strong },
        );
        if fit == UsageFit::Full {
            if let Some(w) = self.window {
                job.append("fable ", 0.0, reg.clone());
                job.append(&format!("{w} %"), 0.0, num.clone());
                job.append(" \u{b7} ", 0.0, reg.clone());
            }
        }
        job.append("week ", 0.0, reg.clone());
        job.append(&format!("{} %", self.week), 0.0, num);
        if matches!(fit, UsageFit::Full | UsageFit::NoFable) && !self.left_time.is_empty() {
            job.append(" \u{b7} ", 0.0, reg);
            job.append(&format!("{} %", self.left_pct), 0.0, tail_num.clone());
            job.append(" left for ", 0.0, tail_reg);
            job.append(&self.left_time, 0.0, tail_num);
        }
        job
    }
}

fn whole_pct(v: f64) -> u32 {
    format!("{:.0}", v.clamp(0.0, 100.0)).parse().unwrap_or(0)
}

fn remaining_time(usage: &Usage) -> String {
    let Some(pace) = &usage.pace_line else {
        return String::new();
    };
    let (Some(now), Some(to)) = (parse_local_secs(&pace.now), parse_local_secs(&pace.to)) else {
        return String::new();
    };
    let secs = (to - now).max(0);
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    if days > 0 {
        format!("{days}d {hours}h")
    } else {
        format!("{hours}h")
    }
}

fn parse_local_secs(stamp: &str) -> Option<i64> {
    let (date, time) = stamp.split_once('T')?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: i64 = date_parts.next()?.parse().ok()?;
    let day: i64 = date_parts.next()?.parse().ok()?;
    let mut time_parts = time.split(':');
    let hour: i64 = time_parts.next()?.parse().ok()?;
    let min: i64 = time_parts.next()?.parse().ok()?;
    let sec: i64 = time_parts.next()?.get(..2)?.parse().ok()?;
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + min * 60 + sec)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
