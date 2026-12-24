use std::fmt::Write as _;
use std::path::Path;

use prw_core::cli::log::SessionLog;
use prw_core::cli::logwho::LogWho;
use prw_core::cli::pick::Pick;
use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
use prw_core::cli::usagegroup::UsageGroup;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::session::Kind;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use prw_usage::agy::{AgyAnswer, RealAgyUsage};
use prw_usage::held::Held;

use crate::launch::Launcher;
use crate::planhold::PlanHold;
use crate::record::Record;
use crate::usage::SessionUsage;
use crate::Error;

const TURNS: usize = 6;
const TURN_CHARS: usize = 600;

#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub enum Continued {
    As(SessionId),
    CouldNot { other: Cli, why: String },
    NotPossible,
}

pub struct Handover;

impl Handover {
    pub fn plan_until(conn: &Db, cli: Cli, now: i64) -> Option<i64> {
        PlanHold::until(conn, cli, now).ok().flatten()
    }

    pub(crate) fn agy_groups_reset(groups: &[UsageGroup], model: &str, now: i64) -> Option<i64> {
        let lower = model.to_lowercase();
        let wants_claude_gpt = lower.contains("claude") || lower.contains("gpt");
        let matching: Vec<&UsageGroup> = groups
            .iter()
            .filter(|group| {
                let name = group.name.to_lowercase();
                if wants_claude_gpt {
                    name.contains("claude") || name.contains("gpt")
                } else {
                    name.contains("gemini")
                }
            })
            .collect();
        let active: Vec<&UsageGroup> = if matching.is_empty() {
            groups.iter().collect()
        } else {
            matching
        };
        let mut exhausted = false;
        let mut reset: Option<i64> = None;
        for group in active {
            for bucket in &group.buckets {
                if bucket.remaining_fraction <= f64::EPSILON {
                    exhausted = true;
                    if let Some(at) = SessionLog::parse_time(&bucket.reset_time) {
                        if at > now {
                            reset = Some(reset.map_or(at, |prev| prev.max(at)));
                        }
                    }
                }
            }
        }
        exhausted.then(|| reset.unwrap_or(now + 3600))
    }

    pub fn agy_out_until(state_dir: &StateDir, model: &str, now: i64) -> Option<i64> {
        let mut conn = store::open(&state_dir.db()).ok()?;
        Self::agy_out_on(&mut conn, state_dir, model, now)
    }

    fn agy_out_on(conn: &mut Db, state_dir: &StateDir, model: &str, now: i64) -> Option<i64> {
        let answer = AgyAnswer::last(conn, state_dir, &RealAgyUsage, now).ok()?;
        Self::agy_groups_reset(&answer.groups, model, now)
    }

    fn exhausted(
        conn: &mut Db,
        state_dir: &StateDir,
        pick: &Pick,
        kind: Kind,
        now: i64,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Result<Option<String>, Error> {
        let cli = pick.cli;
        if Self::plan_until(conn, cli, now).is_some() {
            return Ok(Some(format!("{} reached its usage limit", cli.name())));
        }
        let chosen = if pick.model.is_empty() {
            Settings::of(state_dir).model_of(cli, kind.model_row()).0
        } else {
            pick.model.clone()
        };
        let resolved = Pick {
            model: chosen.clone(),
            ..pick.clone()
        };
        if let Some(held) =
            SessionUsage::held_pick(conn, state_dir, &resolved, kind, now, claude, notifier)?
        {
            return Ok(Some(held));
        }
        if !cli.provider().info().has_local_usage_hold()
            && Self::agy_out_on(conn, state_dir, &chosen, now).is_some()
        {
            return Ok(Some(format!("{} reached its usage limit", cli.name())));
        }
        Ok(None)
    }

    fn candidate(cli: Cli, picked_cli: Cli, picked_model: &str) -> Pick {
        Pick {
            model: if cli == picked_cli {
                picked_model.to_string()
            } else {
                String::new()
            },
            ..Pick::plain(cli)
        }
    }

    fn exhausted_read(
        conn: &Db,
        state_dir: &StateDir,
        pick: &Pick,
        kind: Kind,
        now: i64,
    ) -> Option<String> {
        let cli = pick.cli;
        let out = format!("{} reached its usage limit", cli.name());
        if Self::plan_until(conn, cli, now).is_some() {
            return Some(out);
        }
        let chosen = if pick.model.is_empty() {
            Settings::of(state_dir).model_of(cli, kind.model_row()).0
        } else {
            pick.model.clone()
        };
        let source = prw_usage::agy::SourceId::of_model(cli, &chosen);
        if Held::waiting_for(conn, source, kind.word(), now).is_some() {
            return Some(out);
        }
        if cli.provider().info().has_local_usage_hold() {
            return None;
        }
        Self::agy_out_until(state_dir, &chosen, now)
            .is_some()
            .then_some(out)
    }

    pub fn starts_on(conn: &Db, state_dir: &StateDir, pick: Pick, kind: Kind, now: i64) -> Pick {
        let net = Providers::new(state_dir);
        Self::starts_on_with(conn, state_dir, pick, kind, now, &|cli| {
            net.standing_for(cli).is_in()
        })
    }

    pub(crate) fn starts_on_with(
        conn: &Db,
        state_dir: &StateDir,
        pick: Pick,
        kind: Kind,
        now: i64,
        signed_in: &dyn Fn(Cli) -> bool,
    ) -> Pick {
        let fallback_on = Cli::usage_fallback(&Settings::of(state_dir));
        let picked_cli = pick.cli;
        let picked_model = pick.model.clone();
        let kept = pick.clone();
        Self::before_start_with(
            pick,
            fallback_on,
            &mut |cli| {
                let candidate = Self::candidate(cli, picked_cli, &picked_model);
                Ok(Self::exhausted_read(conn, state_dir, &candidate, kind, now))
            },
            signed_in,
        )
        .unwrap_or(kept)
    }

    pub fn before_start(
        conn: &mut Db,
        state_dir: &StateDir,
        pick: Pick,
        kind: Kind,
        now: i64,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Result<Pick, Error> {
        let fallback_on = Cli::usage_fallback(&Settings::of(state_dir));
        let net = Providers::new(state_dir);
        let picked_cli = pick.cli;
        let picked_model = pick.model.clone();
        Self::before_start_with(
            pick,
            fallback_on,
            &mut |cli| {
                let candidate = Self::candidate(cli, picked_cli, &picked_model);
                Self::exhausted(conn, state_dir, &candidate, kind, now, claude, notifier)
            },
            &|cli| net.standing_for(cli).is_in(),
        )
    }

    pub(crate) fn before_start_with(
        pick: Pick,
        fallback_on: bool,
        exhausted: &mut dyn FnMut(Cli) -> Result<Option<String>, Error>,
        signed_in: &dyn Fn(Cli) -> bool,
    ) -> Result<Pick, Error> {
        let Some(why) = exhausted(pick.cli)? else {
            return Ok(pick);
        };
        if !fallback_on {
            return Err(Error::Held(why));
        }
        let other = pick.cli.other();
        if !signed_in(other) || exhausted(other)?.is_some() {
            return Err(Error::Held(why));
        }
        Ok(Pick {
            cli: other,
            model: String::new(),
            effort: String::new(),
            why: format!(
                "{}: {} reached its usage limit",
                other.name(),
                pick.cli.name()
            ),
        })
    }

    pub fn prompt(record: &Record) -> String {
        let entries = Self::entries_of(record);
        Self::prompt_from_entries(record, &entries)
    }

    pub fn move_prompt(prior: &Record, note: &str) -> String {
        let entries = Self::entries_of(prior);
        let lead = format!(
            "Continue the work of session {} in its new repo folder. Do not redo finished steps.",
            prior.id
        );
        let mut out = Self::build_prompt(prior, &entries, &lead);
        if !note.trim().is_empty() {
            out.push('\n');
            out.push_str(note.trim());
        }
        out
    }

    fn entries_of(record: &Record) -> Vec<prw_core::cli::logentry::LogEntry> {
        record
            .conversation
            .as_ref()
            .and_then(|id| SessionLog::of(record.cli, Path::new(&record.folder), id))
            .map_or_else(Vec::new, |log| log.entries())
    }

    pub(crate) fn resume_prompt(prior: &Record, input: &str) -> String {
        let mut prompt = Self::prompt(prior);
        if !input.trim().is_empty() {
            prompt.push('\n');
            prompt.push_str(input.trim());
        }
        prompt
    }

    fn original_task<'a>(
        record: &'a Record,
        entries: &'a [prw_core::cli::logentry::LogEntry],
    ) -> Option<&'a str> {
        let first = record.first.trim();
        if !first.is_empty() {
            return Some(first);
        }
        let user_entries: Vec<_> = entries
            .iter()
            .filter(|entry| {
                entry.who == LogWho::User
                    && !entry.meta
                    && !entry.sidechain
                    && !entry.text.trim().is_empty()
            })
            .collect();
        let has_at = user_entries.iter().any(|entry| entry.at.is_some());
        let picked = if has_at {
            user_entries
                .iter()
                .find(|entry| entry.at.is_some_and(|at| at >= record.since))
        } else {
            user_entries.first()
        };
        picked.map(|entry| entry.text.trim())
    }

    pub(crate) fn prompt_from_entries(
        record: &Record,
        entries: &[prw_core::cli::logentry::LogEntry],
    ) -> String {
        let lead = format!(
            "Continue the work of session {} (which reached {}'s usage limit). Keep its folder and branch; do not redo finished steps.",
            record.id,
            record.cli.name()
        );
        Self::build_prompt(record, entries, &lead)
    }

    fn build_prompt(
        record: &Record,
        entries: &[prw_core::cli::logentry::LogEntry],
        lead: &str,
    ) -> String {
        let mut out = format!("{lead}\n");
        if let Some(task) = Self::original_task(record, entries) {
            let _ = write!(out, "\nOriginal task:\n{task}\n");
        }
        let doing = if record.line.doing.is_empty() {
            record.now.as_str()
        } else {
            record.line.doing.as_str()
        };
        if !doing.trim().is_empty() {
            let _ = write!(out, "\nLast progress: {}\n", doing.trim());
        }
        let turns: Vec<(&str, String)> = entries
            .iter()
            .filter_map(|entry| {
                let who = match entry.who {
                    LogWho::User => "User",
                    LogWho::Model => "Assistant",
                    LogWho::Result | LogWho::Other => return None,
                };
                let text = entry.text.trim();
                (!text.is_empty())
                    .then(|| (who, prw_types::outside::Outside::cut(text, TURN_CHARS)))
            })
            .collect();
        let start = turns.len().saturating_sub(TURNS);
        if !turns[start..].is_empty() {
            out.push_str("\nRecent turns:\n");
            for (who, text) in &turns[start..] {
                let _ = writeln!(out, "{who}: {text}");
            }
        }
        out
    }

    pub fn can_continue(
        conn: &mut Db,
        state_dir: &StateDir,
        record: &Record,
        now: i64,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Option<Cli> {
        let fallback_on = Cli::usage_fallback(&Settings::of(state_dir));
        let net = Providers::new(state_dir);
        Self::can_continue_with(
            record,
            fallback_on,
            &mut |cli| {
                let candidate = Pick {
                    cli,
                    model: String::new(),
                    effort: String::new(),
                    why: String::new(),
                };
                Self::exhausted(
                    conn,
                    state_dir,
                    &candidate,
                    record.kind,
                    now,
                    claude,
                    notifier,
                )
                .ok()
                .flatten()
                .is_some()
            },
            &|cli| net.standing_for(cli).is_in(),
        )
    }

    pub(crate) fn can_continue_with(
        record: &Record,
        fallback_on: bool,
        is_exhausted: &mut dyn FnMut(Cli) -> bool,
        signed_in: &dyn Fn(Cli) -> bool,
    ) -> Option<Cli> {
        if !fallback_on || record.continued_from.is_some() {
            return None;
        }
        let other = record.cli.other();
        (signed_in(other) && !is_exhausted(other)).then_some(other)
    }

    pub fn resume_cli(
        conn: &mut Db,
        state_dir: &StateDir,
        record: &Record,
        now: i64,
        claude: Option<&dyn Provider>,
        notifier: Option<&dyn Notifier>,
    ) -> Result<Option<Cli>, Error> {
        let fallback_on = Cli::usage_fallback(&Settings::of(state_dir));
        let net = Providers::new(state_dir);
        Self::resume_cli_with(
            record,
            fallback_on,
            &mut |cli| {
                let candidate = Pick {
                    cli,
                    model: if cli == record.cli {
                        record.cli_model.clone()
                    } else {
                        String::new()
                    },
                    effort: String::new(),
                    why: String::new(),
                };
                match (claude, notifier) {
                    (Some(claude), Some(notifier)) => Self::exhausted(
                        conn,
                        state_dir,
                        &candidate,
                        record.kind,
                        now,
                        claude,
                        notifier,
                    ),
                    _ => Ok(Self::exhausted_read(
                        conn,
                        state_dir,
                        &candidate,
                        record.kind,
                        now,
                    )),
                }
            },
            &|cli| net.standing_for(cli).is_in(),
        )
    }

    pub(crate) fn resume_cli_with(
        record: &Record,
        fallback_on: bool,
        exhausted: &mut dyn FnMut(Cli) -> Result<Option<String>, Error>,
        signed_in: &dyn Fn(Cli) -> bool,
    ) -> Result<Option<Cli>, Error> {
        if record.kind == Kind::Chat || !fallback_on || record.continued_from.is_some() {
            return Ok(None);
        }
        if exhausted(record.cli)?.is_none() {
            return Ok(None);
        }
        let other = record.cli.other();
        if !signed_in(other) || exhausted(other)?.is_some() {
            return Ok(None);
        }
        Ok(Some(other))
    }

    pub fn continue_on_other(
        launcher: &Launcher<'_>,
        conn: &mut Db,
        record: &Record,
        now: i64,
    ) -> Continued {
        let (Some(claude), Some(notifier)) = (launcher.claude(), launcher.notifier()) else {
            return Continued::NotPossible;
        };
        let Some(other) =
            Self::can_continue(conn, launcher.state_dir(), record, now, claude, notifier)
        else {
            return Continued::NotPossible;
        };
        Self::continue_as(launcher, conn, record, other)
    }

    pub(crate) fn continue_as(
        launcher: &Launcher<'_>,
        conn: &mut Db,
        record: &Record,
        other: Cli,
    ) -> Continued {
        let prompt = Self::prompt(record);
        match launcher.continue_from(conn, record, other, &prompt) {
            Ok(id) => {
                if let Err(why) = launcher.end().close(conn, record) {
                    log::action(&format!(
                        "{}: continued as {id}, old session did not close: {why}",
                        record.id
                    ));
                }
                Continued::As(id)
            }
            Err(why) => Continued::CouldNot {
                other,
                why: why.to_string(),
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/handover.rs"]
mod tests;
