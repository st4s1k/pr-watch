//! PR Watch's share of your plan, in %: its sessions' units since the plan's last reset, over the units one % of the plan
//! costs on this Mac. That number is learned from a reading of 10 % or more: all the units of the Claude Code logs here
//! since the period's start, over the %.
use std::path::PathBuf;

use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;

use crate::reading::Reading;
use crate::units;

/// A reading below this teaches nothing: its % is too coarse.
const LEAST: f64 = 10.0;
const KIND: &str = "usage-per-point";

/// The plan's two periods.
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

    /// Seconds.
    pub fn length(self) -> i64 {
        match self {
            Span::Week => 7 * 86_400,
            Span::Window => 5 * 3_600,
        }
    }
}

/// One session of PR Watch's: its kind, Claude Code's session id (the log's name), when it began, whether it runs and
/// when it ended (None while it runs, or when it was stopped).
#[derive(Clone, Debug)]
pub struct Pass {
    pub kind: String,
    pub claude: String,
    pub began: i64,
    pub live: bool,
    pub ended: Option<i64>,
}

/// The kinds Settings lists, in its order, with their words; any other kind counts as "Other".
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

/// A row of the tab: one kind's passes with replies since a moment.
#[derive(Clone, Debug)]
pub struct KindRow {
    pub label: &'static str,
    pub passes: usize,
    pub models: Vec<&'static str>,
    pub units: f64,
}

/// The units a % costs, for `span`; None until a reading of 10 % or more taught it.
pub fn learned(conn: &Connection, span: Span) -> Result<Option<f64>, Failure> {
    Ok(keep::note_get(conn, KIND, span.name())?
        .and_then(|text| text.parse().ok())
        .filter(|per_point: &f64| *per_point > 0.0))
}

/// When the period of `span` the reading is in began; None when its reset is not known (a plan idle for 5 hours has no
/// window).
pub fn period_start(reading: &Reading, span: Span) -> Option<i64> {
    reading.reset(span).map(|reset| reset - span.length())
}

/// Learns the units a % costs from `reading`, for each period at 10 % or more.
pub fn learn(conn: &mut Connection, reading: &Reading) -> Result<(), Failure> {
    for span in Span::ALL {
        let (Some(start), Some(used)) = (
            period_start(reading, span),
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
            keep::note_put(conn, KIND, span.name(), &per_point.to_string())?;
        }
    }
    Ok(())
}

/// PR Watch's passes that have a Claude Code log here.
pub struct Passes(Vec<(Pass, PathBuf)>);

impl Passes {
    pub fn of(passes: &[Pass]) -> Passes {
        let logs = units::all_logs();
        Passes(
            passes
                .iter()
                .filter_map(|pass| {
                    let name = format!("{}.jsonl", pass.claude);
                    let log = logs
                        .iter()
                        .find(|path| path.file_name().is_some_and(|file| *file == *name))?;
                    Some((pass.clone(), log.clone()))
                })
                .collect(),
        )
    }

    /// The passes with units from `since` on, a log older than that has none.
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

    /// The units of all PR Watch's passes since `since`.
    pub fn total(&self, since: i64) -> f64 {
        self.used(since).map(|(_, units)| units).sum()
    }

    /// How long a pass took, in minutes: the mean of those that ended from `since` on; None with none.
    pub fn average_minutes(&self, since: i64) -> Option<f64> {
        let spans: Vec<f64> = self
            .0
            .iter()
            .filter_map(|(pass, _)| {
                let ended = pass.ended.filter(|ended| *ended >= since)?;
                Some((ended - pass.began) as f64 / 60.0)
            })
            .collect();
        (!spans.is_empty()).then(|| spans.iter().sum::<f64>() / spans.len() as f64)
    }

    /// The units a pass has used from its start on.
    pub fn units_of(&self, pass: &Pass) -> f64 {
        self.0
            .iter()
            .find(|(one, _)| one.claude == pass.claude)
            .map_or(0.0, |(one, log)| units::since([log], one.began))
    }

    /// The passes that run now.
    pub fn open(&self) -> impl Iterator<Item = &Pass> {
        self.0.iter().map(|(pass, _)| pass).filter(|pass| pass.live)
    }

    /// A row per kind with replies since `since`, in Settings' order, the kinds it does not list last.
    pub fn by_kind(&self, since: i64) -> Vec<(String, KindRow)> {
        let mut rows: Vec<(String, KindRow)> = Vec::new();
        for (pass, units) in self.used(since) {
            let key = kind_key(&pass.kind);
            let at = rows.iter().position(|(name, _)| *name == key);
            let row = match at {
                Some(at) => &mut rows[at].1,
                None => {
                    let label = KINDS
                        .iter()
                        .find(|(name, _)| *name == key)
                        .map_or("Other", |(_, label)| label);
                    rows.push((
                        key.to_string(),
                        KindRow {
                            label,
                            passes: 0,
                            models: Vec::new(),
                            units: 0.0,
                        },
                    ));
                    &mut rows.last_mut().expect("just pushed").1
                }
            };
            row.passes += 1;
            row.units += units;
            if let Some(word) = self.models_of(pass).first().copied() {
                if !row.models.contains(&word) {
                    row.models.push(word);
                }
            }
        }
        let place = |name: &str| {
            KINDS
                .iter()
                .position(|(kind, _)| *kind == name)
                .unwrap_or(KINDS.len())
        };
        rows.sort_by_key(|(name, _)| place(name));
        rows
    }

    /// The model words of a pass's replies, most used first.
    fn models_of(&self, pass: &Pass) -> Vec<&'static str> {
        let Some((_, log)) = self.0.iter().find(|(one, _)| one.claude == pass.claude) else {
            return Vec::new();
        };
        let mut counts: Vec<(&'static str, usize)> = Vec::new();
        for reply in units::replies(log)
            .iter()
            .filter(|reply| !reply.model.is_empty())
        {
            match counts.iter_mut().find(|(word, _)| *word == reply.model) {
                Some((_, count)) => *count += 1,
                None => counts.push((reply.model, 1)),
            }
        }
        counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        counts.into_iter().map(|(word, _)| word).collect()
    }
}

/// The kind a pass counts under: its own when Settings lists it, else "other".
pub fn kind_key(kind: &str) -> &str {
    if KINDS.iter().any(|(name, _)| *name == kind) {
        kind
    } else {
        OTHER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(began: i64, ended: Option<i64>) -> (Pass, PathBuf) {
        let pass = Pass {
            kind: "review".into(),
            claude: String::new(),
            began,
            live: ended.is_none(),
            ended,
        };
        (pass, PathBuf::new())
    }

    #[test]
    fn a_pass_takes_the_mean_of_the_ones_that_ended_since() {
        let passes = Passes(vec![
            pass(0, Some(600)),     // 10 min, too old
            pass(1000, Some(1600)), // 10 min
            pass(2000, Some(3800)), // 30 min
            pass(4000, None),       // still runs
        ]);
        assert_eq!(passes.average_minutes(1000), Some(20.0));
        assert_eq!(passes.average_minutes(9000), None);
    }
}
