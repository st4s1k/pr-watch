use super::store::Store;
use super::watch::WatchWorld;
use crate::cmds::livestream::{truthy, words};
use crate::queue::checks::{Checks, TAG};
use regex::Regex;
use serde_json::{json, Map};
use std::sync::LazyLock;

pub const OPENS: &str = "Came back after ";

static INT: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"^\s*[+-]?[0-9]+\s*$"));
static BOLD: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"(?s)\*\*.+?\*\*"));

pub struct CameBack;

impl CameBack {
    pub fn numbers(version: &str) -> Option<Vec<f64>> {
        let parts: Vec<&str> = version.trim_start_matches('v').split('.').collect();
        if !parts.iter().all(|p| INT.is_match(p)) {
            return None;
        }
        let mut found: Vec<f64> = parts
            .iter()
            .map(|p| p.trim().parse().unwrap_or(0.0))
            .collect();
        found.resize(found.len().max(3), 0.0);
        Some(found)
    }

    pub fn holds(version: &str, fix: &str) -> bool {
        let (Some(have), Some(need)) = (Self::numbers(version), Self::numbers(fix)) else {
            return false;
        };
        match have
            .iter()
            .zip(&need)
            .find(|(h, n)| (**h - **n).abs() >= f64::EPSILON)
        {
            Some((h, n)) => h > n,
            None => have.len() >= need.len(),
        }
    }

    pub fn opening(fix_title: &str, fix: &str, commit: &str) -> String {
        format!(
            "{OPENS}{} ({fix}), commit {}: start from why that fix did not hold.",
            fix_title.trim().trim_end_matches('.'),
            Checks::cut(commit, 7)
        )
    }

    pub fn opened(text: &str, line: &str) -> String {
        if text.contains(OPENS) {
            return text.to_string();
        }
        let at = TAG
            .find(text)
            .or_else(|| BOLD.find(text))
            .map_or(0, |head| head.end());
        format!("{} {line}{}", &text[..at], &text[at..])
    }

    pub fn back(
        w: &mut dyn WatchWorld,
        i: &str,
        item: &str,
        fix: &str,
        commit: &str,
        fix_title: &str,
    ) {
        let mut kept = Store::from(w.store());
        let Some(place) = kept.newest(i) else {
            return w.fail(&format!("errorwatch --back: no record {i} was taken"));
        };
        let version = kept[place]
            .get("version")
            .filter(|v| truthy(Some(v)))
            .map(|v| Store::said(Some(v)));
        if !Self::holds(version.as_deref().unwrap_or(""), fix) {
            let on = version.map_or("on a version nothing tells".to_string(), |v| {
                format!("on {v}")
            });
            return w.fail(&format!("not back: record {i} happened {on}, not on {fix} or later; record it already or known"));
        }
        let text = match w.read(item) {
            Ok(text) => Self::opened(&text, &Self::opening(fix_title, fix, commit)),
            Err(why) => return w.fail(&format!("errorwatch --back: {why}")),
        };
        if let Err(why) = w.write(item, &text) {
            return w.fail(&format!("errorwatch --back: {why}"));
        }
        let (code, told) = w.queue_add(&format!("error-{i}"), item);
        if code != 0 {
            return w.fail(&format!("errorwatch --back: not queued: {told}"));
        }
        let named = Checks::cut(&words(&Checks::readable(&text)), 300);
        let more = Map::from_iter([
            ("fix".to_string(), json!(words(fix_title))),
            ("fixedIn".to_string(), json!(fix)),
            ("commit".to_string(), json!(commit)),
        ]);
        kept.decide(i, "back", &named, &w.now(), more);
        w.save_store(&kept);
        w.print(&told);
    }
}
