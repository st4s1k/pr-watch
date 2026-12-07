use num_traits::ToPrimitive;
use std::path::{Path, PathBuf};

use prw_core::cli::Cli;

use prw_store::keep;
use prw_store::store::Connection;
use prw_types::failure::Failure;

use crate::reading::Reading;
use crate::units;

const LEAST: f64 = 10.0;
const KIND: &str = "usage-per-point";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Week,
    Window,
}

impl Span {
    pub const ALL: [Span; 2] = [Span::Week, Span::Window];

    pub fn name(self) -> &'static str {
        match self {
            Span::Week => "week",
            Span::Window => "window",
        }
    }

    pub fn length(self) -> i64 {
        match self {
            Span::Week => 7 * 86_400,
            Span::Window => 5 * 3_600,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pass {
    pub kind: String,
    pub claude: String,
    pub cli: Cli,
    pub began: i64,
    pub live: bool,
    pub ended: Option<i64>,
}

const KINDS: [(&str, &str); 7] = [
    ("review", "Reviews"),
    ("fix", "Auto-fix"),
    ("conflict", "Conflict fixes"),
    ("check", "Check fixes"),
    ("plan", "Ticket plans"),
    ("build", "Ticket builds"),
    ("chat", "Chats"),
];
const OTHER: &str = "other";

#[derive(Clone, Debug)]
pub struct KindRow {
    pub label: &'static str,
    pub passes: usize,
    pub models: Vec<&'static str>,
    pub units: f64,
}

impl Span {
    pub fn learned(self, conn: &Connection) -> Result<Option<f64>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(KIND, self.name())?
            .and_then(|text| text.parse().ok())
            .filter(|per_point: &f64| *per_point > 0.0))
    }

    pub fn start_of(self, reading: &Reading) -> Option<i64> {
        reading.reset(self).map(|reset| reset - self.length())
    }

    pub fn learn(conn: &mut Connection, reading: &Reading) -> Result<(), Failure> {
        for span in Span::ALL {
            let (Some(start), Some(used)) = (
                span.start_of(reading),
                reading.used(span).filter(|used| *used >= LEAST),
            ) else {
                continue;
            };
            let logs: Vec<PathBuf> = units::all_logs()
                .into_iter()
                .filter(|path| units::written(path).is_some_and(|at| at >= start))
                .collect();
            let here = units::since(&logs, start);
            if here > 0.0 {
                let per_point = here / used;
                keep::Keep::on(conn).note_put(KIND, span.name(), &per_point.to_string())?;
            }
        }
        Ok(())
    }
}

pub struct Passes(Vec<(Pass, PathBuf)>);

impl Passes {
    pub fn of(passes: &[Pass]) -> Passes {
        let logs = units::all_logs();
        Passes(
            passes
                .iter()
                .filter(|pass| pass.cli == Cli::Claude)
                .filter_map(|pass| {
                    Some((pass.clone(), units::log_in(&logs, &pass.claude)?.clone()))
                })
                .collect(),
        )
    }

    pub fn agy_units_since(passes: &[Pass], since: i64) -> f64 {
        passes
            .iter()
            .filter(|pass| pass.cli == Cli::Agy)
            .filter_map(|pass| {
                pass.claude
                    .parse()
                    .ok()
                    .and_then(|id| Cli::Agy.conversation_log(Path::new(""), &id))
            })
            .map(|path| units::since_for(Cli::Agy, &path, since))
            .sum()
    }

    fn used(&self, since: i64) -> impl Iterator<Item = (&Pass, f64)> {
        self.0.iter().filter_map(move |(pass, log)| {
            let fresh = units::written(log).is_some_and(|at| at >= since);
            let units = if fresh {
                units::since([log], since)
            } else {
                0.0
            };
            (units > 0.0).then_some((pass, units))
        })
    }

    pub fn total(&self, since: i64) -> f64 {
        self.used(since).map(|(_, units)| units).sum()
    }

    pub fn average_minutes(&self, since: i64) -> Option<f64> {
        let spans: Vec<f64> = self
            .0
            .iter()
            .filter_map(|(pass, _)| {
                let ended = pass.ended.filter(|ended| *ended >= since)?;
                Some((ended - pass.began).to_f64().unwrap_or_default() / 60.0)
            })
            .collect();
        (!spans.is_empty())
            .then(|| spans.iter().sum::<f64>() / spans.len().to_f64().unwrap_or_default())
    }

    pub fn units_of(&self, pass: &Pass) -> f64 {
        self.0
            .iter()
            .find(|(one, _)| one.claude == pass.claude)
            .map_or(0.0, |(one, log)| units::since([log], one.began))
    }

    pub fn open(&self) -> impl Iterator<Item = &Pass> {
        self.0.iter().map(|(pass, _)| pass).filter(|pass| pass.live)
    }

    pub fn by_kind(&self, since: i64) -> Vec<(String, KindRow)> {
        let mut rows: Vec<(String, KindRow)> = Vec::new();
        for (pass, units) in self.used(since) {
            let key = kind_key(&pass.kind);
            let at = if let Some(at) = rows.iter().position(|(name, _)| *name == key) {
                at
            } else {
                rows.push((
                    key.to_string(),
                    KindRow {
                        label: kind_label(key),
                        passes: 0,
                        models: Vec::new(),
                        units: 0.0,
                    },
                ));
                rows.len() - 1
            };
            let row = &mut rows[at].1;
            row.passes += 1;
            row.units += units;
            if let Some(word) = self.models_of(pass).first().copied() {
                if !row.models.contains(&word) {
                    row.models.push(word);
                }
            }
        }
        rows.sort_by_key(|(name, _)| kind_place(name));
        rows
    }

    fn models_of(&self, pass: &Pass) -> Vec<&'static str> {
        self.0
            .iter()
            .find(|(one, _)| one.claude == pass.claude)
            .map(|(_, log)| units::models(log))
            .unwrap_or_default()
    }
}

pub fn kind_label(key: &str) -> &'static str {
    KINDS
        .iter()
        .find(|(name, _)| *name == key)
        .map_or("Other", |(_, label)| label)
}

pub fn kind_place(key: &str) -> usize {
    KINDS
        .iter()
        .position(|(name, _)| *name == key)
        .unwrap_or(KINDS.len())
}

pub fn kind_key(kind: &str) -> &str {
    if KINDS.iter().any(|(name, _)| *name == kind) {
        kind
    } else {
        OTHER
    }
}

#[cfg(test)]
#[path = "tests/share.rs"]
mod tests;
