use super::falls::Falls;
use super::figures::Figures;
use super::logs::{Logs, Row};
use super::runners::Runners;
use super::series::Series;
use super::sessions::Biggest;
use super::{World, HOUR, WEEK};
use crate::reader::gaterule::Gate;
use std::collections::BTreeMap;

const M: f64 = 1e6;

pub struct Report;

impl Report {
    fn per_day(w: &World, rows: &[Row]) -> String {
        let mut days: BTreeMap<String, (String, f64)> = BTreeMap::new();
        for r in rows {
            let day = days
                .entry(w.said(r.at, "%Y-%m-%d"))
                .or_insert_with(|| (w.said(r.at, "%a %d"), 0.0));
            day.1 += r.units;
        }
        days.values()
            .map(|(label, units)| format!("{label} {:.1} M", units / M))
            .collect::<Vec<_>>()
            .join(" · ")
    }

    fn midnight(w: &World, now: i64) -> i64 {
        jiff::Timestamp::from_millisecond(now)
            .ok()
            .and_then(|t| t.to_zoned(w.tz.clone()).start_of_day().ok())
            .map_or(now, |z| z.timestamp().as_millisecond())
    }

    pub fn text(w: &World, now: i64) -> String {
        let rows = Logs::new(w).since(now - WEEK);
        let g = Gate::read(w.json(&w.state("gate.json")).as_ref());
        let total = |since: i64| Row::sum(&rows, |r| r.at >= since) / M;
        let mut out = vec![format!(
            "last 5 h {:.1} M · today {:.1} M · 7 days {:.1} M units",
            total(now - 5 * HOUR),
            total(Report::midnight(w, now)),
            total(now - WEEK)
        )];
        let figures = Figures::of(w, now, &rows);
        out.push(match &figures {
            Ok((f, _, _)) => f.second(&g),
            Err(why) => format!("  ({why})"),
        });
        out.push(format!("per day: {}", Report::per_day(w, &rows)));
        out.push("biggest this week:".into());
        out.extend(Biggest::lines(w, &rows, 8));
        if let Ok((_, used, week_reset)) = figures {
            let begin = week_reset - WEEK;
            let spans = Falls::week_spans(w, used, week_reset, now);
            let ends = |part: &[&Row]| {
                Series::across(part, &rows, &spans)
                    .last()
                    .map_or(0.0, |p| p.1)
            };
            let (mine, theirs) = Runners::of(w, begin).split(&rows);
            out.push(format!(
                "builds {:.1} % of the week since {} (the runners' own sessions) · PR Watch {:.1} %",
                ends(&mine),
                w.said(begin, "%a %H:%M"),
                ends(&theirs)
            ));
        }
        out.join("\n")
    }
}
