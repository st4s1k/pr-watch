use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use prw_core::cli::log::SessionLog;
use prw_core::cli::Cli;

use prw_store::keep;
use prw_store::store::Db;
use prw_types::conversationid::ConversationId;
use prw_types::failure::Failure;

use crate::agy::SourceId;
use crate::reading::Reading;
use crate::units::{self, ConversationUse};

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
    pub folder: String,
    pub began: i64,
    pub live: bool,
    pub ended: Option<i64>,
}

impl Pass {
    pub(crate) fn slice_ends(passes: &[Pass]) -> Vec<Option<i64>> {
        let mut by_conv: HashMap<(&str, &str), Vec<(i64, usize)>> = HashMap::new();
        for (idx, pass) in passes.iter().enumerate() {
            if !pass.claude.is_empty() {
                by_conv
                    .entry((pass.cli.word(), pass.claude.as_str()))
                    .or_default()
                    .push((pass.began, idx));
            }
        }
        let mut ends = vec![None; passes.len()];
        for mut group in by_conv.into_values() {
            group.sort_unstable();
            for pair in group.windows(2) {
                ends[pair[0].1] = Some(pair[1].0);
            }
        }
        ends
    }

    fn is_agy(&self) -> bool {
        self.cli == Cli::Agy && !self.claude.is_empty()
    }

    fn matches(&self, other: &Pass) -> bool {
        self.claude == other.claude && self.began == other.began && self.kind == other.kind
    }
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
    pub fn learned(self, conn: &Db) -> Result<Option<f64>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(KIND, self.name())?
            .and_then(|text| text.parse().ok())
            .filter(|per_point: &f64| *per_point > 0.0))
    }

    pub fn start_of(self, reading: &Reading) -> Option<i64> {
        reading.reset(self).map(|reset| reset - self.length())
    }

    pub fn measure(reading: &Reading) -> Vec<(&'static str, f64)> {
        let active: Vec<(Span, i64, f64)> = Span::ALL
            .into_iter()
            .filter_map(|span| {
                Some((
                    span,
                    span.start_of(reading)?,
                    reading.used(span).filter(|used| *used >= LEAST)?,
                ))
            })
            .collect();
        if active.is_empty() {
            return Vec::new();
        }
        let all = units::all_logs();
        let mut out = Vec::new();
        for (span, start, used) in active {
            let logs: Vec<&PathBuf> = all
                .iter()
                .filter(|path| units::written(path).is_some_and(|at| at >= start))
                .collect();
            let here = units::since(logs, start);
            if here > 0.0 {
                out.push((span.name(), here / used));
            }
        }
        out
    }

    pub fn save_learned(conn: &mut Db, learned: &[(&'static str, f64)]) -> Result<(), Failure> {
        for (name, per_point) in learned {
            keep::Keep::on(conn).note_put(KIND, name, &per_point.to_string())?;
        }
        Ok(())
    }
}

struct Entry {
    pass: Pass,
    conv: ConversationUse,
    until: Option<i64>,
}

pub struct Passes(Vec<Entry>);

impl Passes {
    pub fn of_since(passes: &[Pass], since: i64) -> Passes {
        let ends = Pass::slice_ends(passes);
        let mut own_found: Vec<Option<PathBuf>> = Vec::new();
        let mut candidates: Vec<(usize, &Pass)> = Vec::new();
        let mut missing_seen: HashSet<&str> = HashSet::new();
        let mut missing_ids: Vec<ConversationId> = Vec::new();

        for (idx, pass) in passes.iter().enumerate() {
            if pass.cli != Cli::Claude || pass.claude.is_empty() {
                continue;
            }
            let in_span =
                pass.live || pass.began >= since || pass.ended.is_none_or(|ended| ended >= since);
            if !in_span {
                continue;
            }
            let Ok(conv_id) = pass.claude.parse::<ConversationId>() else {
                continue;
            };
            let own = (!pass.folder.is_empty())
                .then(|| Cli::Claude.folder_log(Path::new(&pass.folder), &conv_id))
                .flatten();
            if own.is_none() && missing_seen.insert(pass.claude.as_str()) {
                missing_ids.push(conv_id);
            }
            candidates.push((idx, pass));
            own_found.push(own);
        }

        let scanned = if missing_ids.is_empty() {
            HashMap::new()
        } else {
            let refs: Vec<&ConversationId> = missing_ids.iter().collect();
            SessionLog::claude_by_ids(&refs)
        };

        let entries = candidates
            .into_iter()
            .zip(own_found)
            .filter_map(|((idx, pass), own)| {
                let log = own.or_else(|| scanned.get(pass.claude.as_str()).cloned())?;
                Some(Entry {
                    pass: pass.clone(),
                    conv: ConversationUse::claude(log),
                    until: ends[idx],
                })
            })
            .collect();
        Passes(entries)
    }

    pub fn agy_units_since(passes: &[Pass], since: i64) -> f64 {
        let mut seen = HashSet::new();
        passes
            .iter()
            .filter(|pass| pass.is_agy())
            .filter(|pass| seen.insert(pass.claude.as_str()))
            .filter_map(|pass| {
                pass.claude
                    .parse()
                    .ok()
                    .and_then(|id| Cli::Agy.conversation_log(Path::new(&pass.folder), &id))
            })
            .map(|path| ConversationUse::new(Cli::Agy, path).units_since(since))
            .sum()
    }

    pub fn agy_share(passes: &[Pass], pool: SourceId, since: i64, now: i64, week_used: f64) -> f64 {
        Self::agy_share_from_logs(passes, &units::all_agy_logs(), pool, since, now, week_used)
    }

    pub fn agy_share_in(
        brain: &Path,
        passes: &[Pass],
        pool: SourceId,
        since: i64,
        now: i64,
        week_used: f64,
    ) -> f64 {
        Self::agy_share_from_logs(
            passes,
            &units::all_agy_logs_in(brain),
            pool,
            since,
            now,
            week_used,
        )
    }

    fn agy_share_from_logs(
        passes: &[Pass],
        logs: &[(String, PathBuf)],
        pool: SourceId,
        since: i64,
        now: i64,
        week_used: f64,
    ) -> f64 {
        if week_used <= 0.0 {
            return 0.0;
        }
        let prw_ids: HashSet<&str> = passes
            .iter()
            .filter(|pass| pass.is_agy() && pass.kind != "mine")
            .map(|pass| pass.claude.as_str())
            .collect();
        if prw_ids.is_empty() {
            return 0.0;
        }
        let mut prwatch_units = 0.0;
        let mut total_units = 0.0;
        for (sid, log) in logs {
            if units::written(log).is_none_or(|at| at < since) {
                continue;
            }
            let log_units: f64 = units::replies_for(Cli::Agy, log)
                .into_iter()
                .filter(|reply| reply.pool == pool && reply.at >= since && reply.at <= now)
                .map(|reply| reply.units)
                .sum();
            if log_units > 0.0 {
                total_units += log_units;
                if prw_ids.contains(sid.as_str()) {
                    prwatch_units += log_units;
                }
            }
        }
        if total_units > 0.0 {
            (week_used * (prwatch_units / total_units)).clamp(0.0, week_used)
        } else {
            0.0
        }
    }

    pub(crate) fn conversation_of(&self, pass: &Pass) -> Option<&ConversationUse> {
        self.0
            .iter()
            .find(|entry| entry.pass.matches(pass))
            .map(|entry| &entry.conv)
    }

    fn used(&self, since: i64) -> impl Iterator<Item = (&Entry, f64)> {
        self.0.iter().filter_map(move |entry| {
            let from = entry.pass.began.max(since);
            if entry.until.is_some_and(|end| end <= from) {
                return None;
            }
            let fresh = entry.conv.written().is_some_and(|at| at >= from);
            let units = if fresh {
                entry.conv.units_in(from, entry.until)
            } else {
                0.0
            };
            (units > 0.0).then_some((entry, units))
        })
    }

    pub fn total(&self, since: i64) -> f64 {
        let mut seen = HashSet::new();
        self.0
            .iter()
            .filter(|entry| seen.insert(entry.pass.claude.as_str()))
            .filter(|entry| entry.conv.written().is_some_and(|at| at >= since))
            .map(|entry| entry.conv.units_since(since))
            .sum()
    }

    pub fn units_of(&self, pass: &Pass) -> f64 {
        self.0
            .iter()
            .find(|entry| entry.pass.matches(pass))
            .map_or(0.0, |entry| {
                entry.conv.units_in(entry.pass.began, entry.until)
            })
    }

    pub fn open(&self) -> impl Iterator<Item = &Pass> {
        self.0
            .iter()
            .map(|entry| &entry.pass)
            .filter(|pass| pass.live)
    }

    pub fn by_kind(&self, since: i64) -> Vec<(String, KindRow)> {
        let mut rows: Vec<(String, KindRow)> = Vec::new();
        for (entry, units) in self.used(since) {
            let key = kind_key(&entry.pass.kind);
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
            let from = entry.pass.began.max(since);
            if let Some(word) = entry.conv.models_in(from, entry.until).first().copied() {
                if !row.models.contains(&word) {
                    row.models.push(word);
                }
            }
        }
        rows.sort_by_key(|(name, _)| kind_place(name));
        rows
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
