use super::lanes::{is_start, stamp_at, tagged};
use jiff::Timestamp;

const EACH: usize = 5;
const SAID: &str = "cloud vs Mac, last 5 each";
const CLOUD: &str = " · Cloud · ";
const READY: &str = "build session: READY";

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
    pub fn line(log: &[String], tag: &str) -> Option<String> {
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
        let units = Self::about(Self::mean(local.iter().map(|i| i.units)));
        Some(format!(
            "  {SAID}: {} vs {} an item · usage: Mac {} an item, cloud {units} an item · Mac RAM peak {} vs {}",
            minutes(&cloud),
            minutes(&local),
            Self::mean(local.iter().map(|i| i.units))
                .map_or("no reading".to_string(), |u| format!("{u:.1} M units")),
            ram(&cloud),
            ram(&local),
        ))
    }

    pub fn about(units: Option<f64>) -> String {
        units.map_or("no Mac item to compare".to_string(), |u| {
            format!("about {u:.1} M units")
        })
    }

    pub fn estimate(log: &[String], ran: &str) -> Option<f64> {
        let mark = format!(" · {ran}");
        let units: Vec<f64> = log
            .iter()
            .filter(|l| l.contains(READY) && !l.contains(CLOUD) && l.contains(&mark))
            .filter_map(|l| Self::number_before(l, " M units"))
            .collect();
        Self::mean(units[units.len().saturating_sub(EACH)..].iter().copied())
    }

    fn mean(xs: impl Iterator<Item = f64>) -> Option<f64> {
        let (sum, n) = xs.fold((0.0, 0.0), |(sum, n), x| (sum + x, n + 1.0));
        (n > 0.0).then(|| sum / n)
    }

    fn last<'a>(items: &[&'a Item]) -> Vec<&'a Item> {
        items[items.len().saturating_sub(EACH)..].to_vec()
    }

    pub(crate) fn number_before(line: &str, suffix: &str) -> Option<f64> {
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
            if is_start(l) {
                open = Some(Item {
                    from: at,
                    to: at,
                    cloud: false,
                    units: 0.0,
                    ram: None,
                });
            } else if l.contains(READY) {
                let Some(item) = open.as_mut() else { continue };
                item.cloud |= l.contains(CLOUD);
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
}
