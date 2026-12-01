use super::lanes::{stamp_at, tagged, text};
use super::series::WeekSeries;
use jiff::Timestamp;
use std::collections::BTreeSet;

const EACH: usize = 5;
const SAID: &str = "cloud vs Mac, last 5 each";
const NOT_COUNTED: &str = "usage not counted (cloud)";
const DAY: f64 = 86400.0;

struct Item {
    from: Timestamp,
    to: Timestamp,
    cloud: bool,
    units: f64,
    ram: Option<f64>,
}

impl Item {
    fn minutes(&self) -> f64 {
        self.to.duration_since(self.from).as_secs_f64() / 60.0
    }
}

pub struct Compare;

impl Compare {
    pub fn line(log: &[String], tag: &str, week: Option<&WeekSeries>) -> Option<String> {
        let mine = tagged(log, tag);
        let items = Self::items(&mine);
        let cloud: Vec<&Item> = items.iter().filter(|i| i.cloud).collect();
        let said = mine.iter().filter(|l| l.contains(SAID)).count();
        if cloud.len() < EACH || cloud.len() / EACH <= said {
            return None;
        }
        let local: Vec<&Item> = items.iter().filter(|i| !i.cloud).collect();
        let (cloud, local) = (Self::last(&cloud), Self::last(&local));
        let minutes = |of: &[&Item]| {
            Self::mean(of.iter().map(|i| i.minutes()))
                .map_or("no reading".to_string(), |m| format!("{m:.0} min"))
        };
        let ram = |of: &[&Item]| {
            Self::mean(of.iter().filter_map(|i| i.ram))
                .map_or("no reading".to_string(), |gb| format!("{gb:.1} GB"))
        };
        let units = Self::mean(local.iter().map(|i| i.units))
            .map_or("no reading".to_string(), |u| format!("{u:.1} M units"));
        let spans: Vec<(Timestamp, Timestamp)> = cloud.iter().map(|i| (i.from, i.to)).collect();
        let others = Self::others(log, tag, &spans);
        let weekly = week
            .and_then(|w| Self::week_change(w, &spans))
            .map_or("the week % is not known".to_string(), |change| {
                format!("the week went {change:.0} % in its spans")
            });
        Some(format!(
            "  {SAID}: {} vs {} an item · usage: Mac {units} an item, cloud not counted ({weekly}, {others} other lanes ran) · Mac RAM peak {} vs {}",
            minutes(&cloud),
            minutes(&local),
            ram(&cloud),
            ram(&local),
        ))
    }

    fn mean(xs: impl Iterator<Item = f64>) -> Option<f64> {
        let (sum, n) = xs.fold((0.0, 0.0), |(sum, n), x| (sum + x, n + 1.0));
        (n > 0.0).then(|| sum / n)
    }

    fn last<'a>(items: &[&'a Item]) -> Vec<&'a Item> {
        items[items.len().saturating_sub(EACH)..].to_vec()
    }

    fn number_before(line: &str, suffix: &str) -> Option<f64> {
        let head = &line[..line.find(suffix)?];
        let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.'))? + 1;
        head[start..].parse().ok()
    }

    fn number_after(line: &str, prefix: &str) -> Option<f64> {
        let rest = &line[line.find(prefix)? + prefix.len()..];
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        rest[..end].parse().ok()
    }

    fn items(lines: &[String]) -> Vec<Item> {
        let (mut done, mut open): (Vec<Item>, Option<Item>) = (vec![], None);
        for l in lines {
            let Some(at) = stamp_at(l) else { continue };
            if l.contains(" start: ") {
                open = Some(Item {
                    from: at,
                    to: at,
                    cloud: false,
                    units: 0.0,
                    ram: None,
                });
            } else if l.contains("build session: READY") {
                let Some(item) = open.as_mut() else { continue };
                item.cloud |= l.contains(NOT_COUNTED);
                item.units += Self::number_before(l, " M units").unwrap_or(0.0);
                let peak = Self::number_after(l, "RAM peak ");
                item.ram = match (item.ram, peak) {
                    (Some(had), Some(now)) => Some(had.max(now)),
                    (had, now) => had.or(now),
                };
            } else if l.contains("  pushed ") {
                if let Some(mut item) = open.take() {
                    item.to = at;
                    done.push(item);
                }
            }
        }
        done
    }

    fn others(log: &[String], tag: &str, spans: &[(Timestamp, Timestamp)]) -> usize {
        log.iter()
            .filter(|l| text(l).contains(" session: ") && !text(l).starts_with(tag))
            .filter(|l| {
                stamp_at(l).is_some_and(|at| spans.iter().any(|(a, b)| *a <= at && at <= *b))
            })
            .filter_map(|l| {
                let lane = text(l).strip_prefix('[')?;
                lane.split_once(']').map(|(lane, _)| lane.to_string())
            })
            .collect::<BTreeSet<_>>()
            .len()
    }

    fn week_change(week: &WeekSeries, spans: &[(Timestamp, Timestamp)]) -> Option<f64> {
        let start: Timestamp = week.start.parse().ok()?;
        let at = |t: Timestamp| t.duration_since(start).as_secs_f64() / DAY;
        let used = |x: f64| {
            let p = &week.points;
            let after = p.iter().position(|[px, _]| *px >= x)?;
            if after == 0 {
                return Some(p[0][1]);
            }
            let ([x0, y0], [x1, y1]) = (p[after - 1], p[after]);
            Some(y0 + (y1 - y0) * (x - x0) / (x1 - x0))
        };
        spans
            .iter()
            .map(|(a, b)| Some(used(at(*b))? - used(at(*a))?))
            .sum()
    }
}
