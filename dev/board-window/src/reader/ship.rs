use super::lanes::is_start;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;

pub struct ShipTimes<'a>(pub &'a [String]);

impl ShipTimes<'_> {
    fn stamp(line: &str) -> Option<i64> {
        let head = line.get(..16)?.replace(' ', "T");
        let at: DateTime = head.parse().ok()?;
        Some(at.to_zoned(TimeZone::UTC).ok()?.timestamp().as_second())
    }

    pub(crate) fn median(xs: &[f64]) -> f64 {
        let mut s = xs.to_vec();
        s.sort_by(f64::total_cmp);
        let mid = s.len() / 2;
        if s.len() % 2 == 1 {
            s[mid]
        } else {
            f64::midpoint(s[mid - 1], s[mid])
        }
    }

    fn middle_of_last_ten(xs: &[f64]) -> f64 {
        Self::median(&xs[xs.len().saturating_sub(10)..]).round_ties_even()
    }

    pub fn build_minutes(&self) -> Option<f64> {
        let mut took = Vec::new();
        let mut began = None;
        for l in self.0 {
            let at = Self::stamp(l);
            if is_start(l) && at.is_some() {
                began = at;
            } else if l.contains("build session: ") {
                if let (Some(at), Some(started)) = (at, began) {
                    if l.contains("build session: READY") {
                        took.push((at - started).to_f64().unwrap_or_default() / 60.0);
                    }
                    began = None;
                }
            }
        }
        (!took.is_empty()).then(|| Self::middle_of_last_ten(&took))
    }

    pub fn usual(apart: &[(&'static str, Vec<String>)]) -> Vec<(&'static str, Option<f64>)> {
        let of = |key: &str| {
            apart
                .iter()
                .find(|(k, _)| *k == key)
                .and_then(|(_, l)| ShipTimes(l).build_minutes())
                .filter(|m| *m != 0.0)
        };
        let own = |key: &'static str| (key, of(key).or_else(|| of("queue")));
        let mut all = vec![
            ("queue", of("queue")),
            own("bugs"),
            own("testfix"),
            ("tools", of("tools")),
            own("refactor"),
        ];
        for (key, _) in apart {
            if let Some(b) = crate::control::worker::LaneWorker::of_key(key) {
                all.push((key, of(key).or_else(|| of(b.row.1)).or_else(|| of("queue"))));
            }
        }
        all
    }

    fn word_len(s: &str) -> usize {
        s.chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .map(char::len_utf8)
            .sum()
    }

    fn passed(l: &str) -> bool {
        l.match_indices("  ").any(|(i, _)| {
            let r = &l[i + 2..];
            let w = Self::word_len(r);
            let after = &r[w..];
            (r.starts_with("suite ") && Self::word_len(&r[6..]) > 0 && {
                r[6 + Self::word_len(&r[6..])..].starts_with(": ALL CHECKS PASSED")
            }) || (r.starts_with("quick checks ") && Self::word_len(&r[13..]) > 0)
                || r.starts_with("flaky: ")
                || (w == 7
                    && (after.starts_with(" parses")
                        || after.starts_with(" passes its changed files' tests")))
        })
    }

    pub(crate) fn pushed_sha(l: &str) -> Option<&str> {
        l.match_indices("  pushed ").find_map(|(i, m)| {
            let r = &l[i + m.len()..];
            let w = Self::word_len(r);
            (!r.starts_with("the queue") && w > 0 && r[w..].starts_with(" to main"))
                .then(|| &r[..w])
        })
    }

    fn pushed(l: &str) -> bool {
        Self::pushed_sha(l).is_some()
    }

    fn lane_tag(l: &str) -> &str {
        l.get(17..)
            .and_then(|r| r.split_whitespace().next())
            .filter(|w| w.starts_with('['))
            .unwrap_or("")
    }

    fn release_times(&self) -> Vec<f64> {
        let mut cut_from: Vec<(&str, i64)> = vec![];
        let mut took = vec![];
        for l in self.0 {
            let Some(at) = Self::stamp(l) else { continue };
            let tag = Self::lane_tag(l);
            let ends = l.contains("  released v") || l.contains("  main moved during the cut");
            if Self::pushed(l) {
                cut_from.retain(|(t, _)| *t != tag);
                cut_from.push((tag, at));
            } else if ends {
                if let Some(i) = cut_from.iter().position(|(t, _)| *t == tag) {
                    took.push((at - cut_from[i].1).to_f64().unwrap_or_default() / 60.0);
                    if l.contains("main moved") {
                        cut_from[i].1 = at;
                    } else {
                        cut_from.remove(i);
                    }
                }
            }
        }
        took
    }

    pub fn medians(&self, all: &[String]) -> (f64, f64) {
        let (mut push, mut passed_at) = (Vec::new(), None);
        for l in self.0 {
            let Some(at) = Self::stamp(l) else { continue };
            if Self::passed(l) {
                passed_at = Some(at);
            } else if Self::pushed(l) {
                if let Some(p) = passed_at.take() {
                    push.push((at - p).to_f64().unwrap_or_default() / 60.0);
                }
            }
        }
        let mut release = self.release_times();
        if release.is_empty() {
            release = ShipTimes(all).release_times();
        }
        let middle = |xs: &[f64], least: f64| {
            if xs.is_empty() {
                least
            } else {
                least.max(Self::middle_of_last_ten(xs))
            }
        };
        (middle(&push, 1.0), middle(&release, 3.0))
    }

    fn after<'a>(s: &'a str, sep: &str) -> &'a str {
        s.split_once(sep).map_or("", |(_, r)| r)
    }

    pub fn built_waiting(&self, building_now: bool, tested: &str) -> Option<String> {
        let lines = self.0;
        let last_push = lines.iter().rposition(|l| l.contains("pushed "));
        let from = last_push.map_or(0, |i| i + 1);
        let ready = lines[from..].iter().rev().find(|l| {
            l.contains("build session: READY")
                && Self::after(l, "READY ").chars().take(7).collect::<String>() != tested
        })?;
        if building_now {
            return None;
        }
        let title = Self::after(Self::after(ready, "READY "), " ");
        Some(title.split(" · ").next().unwrap_or("").to_string())
    }
}
