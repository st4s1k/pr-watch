use std::fmt::Write as _;
use std::path::Path;

use prw_core::cli::log::SessionLog;
use prw_core::cli::logwho::LogWho;
use prw_core::cli::pick::Pick;
use prw_core::cli::provider::Provider;
use prw_core::cli::providerrule::ProviderRule;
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

type ExhaustedCheck<'a> = &'a mut dyn FnMut(Cli, &str) -> Result<Option<String>, Error>;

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

    pub fn plan_until_for(conn: &Db, cli: Cli, model: &str, now: i64) -> Option<i64> {
        PlanHold::until_for(conn, cli, model, now).ok().flatten()
    }

    pub fn refused(conn: &Db, cli: Cli) -> Option<String> {
        PlanHold::refused(conn, cli).ok().flatten()
    }

    pub(crate) fn agy_groups_reset(groups: &[UsageGroup], model: &str, now: i64) -> Option<i64> {
        let agy = Cli::Agy.provider();
        let wanted_pool = agy.usage_pool(model);
        let matching: Vec<&UsageGroup> = groups
            .iter()
            .filter(|group| agy.usage_group_pool(&group.name) == Some(wanted_pool))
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

    fn chosen_model(state_dir: &StateDir, cli: Cli, model: &str, kind: Kind) -> String {
        if !model.is_empty() {
            return model.to_string();
        }
        let saved = Settings::of(state_dir).model_of(cli, kind.model_row()).name;
        if !saved.is_empty() {
            return saved;
        }
        cli.provider()
            .info()
            .default_for(kind.model_row())
            .model
            .to_string()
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
        if let Some(why) = Self::refused(conn, cli) {
            return Ok(Some(why));
        }
        let chosen = Self::chosen_model(state_dir, cli, &pick.model, kind);
        if Self::plan_until_for(conn, cli, &chosen, now).is_some() {
            return Ok(Some(format!("{} reached its usage limit", cli.name())));
        }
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

    fn exhausted_read(
        conn: &Db,
        state_dir: &StateDir,
        pick: &Pick,
        kind: Kind,
        now: i64,
    ) -> Option<String> {
        let cli = pick.cli;
        if let Some(why) = Self::refused(conn, cli) {
            return Some(why);
        }
        let out = format!("{} reached its usage limit", cli.name());
        let chosen = Self::chosen_model(state_dir, cli, &pick.model, kind);
        if Self::plan_until_for(conn, cli, &chosen, now).is_some() {
            return Some(out);
        }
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

    fn alternate_pool_pick(
        state_dir: &StateDir,
        cli: Cli,
        current_model: &str,
        kind: Kind,
        exhausted: ExhaustedCheck<'_>,
    ) -> Result<Option<Pick>, Error> {
        let provider = cli.provider();
        let current_pool = provider.usage_pool(current_model);
        for &pool in provider.usage_pools() {
            if pool == current_pool {
                continue;
            }
            let Some(alt) = provider.pool_fallback_model(state_dir, kind.model_row(), pool) else {
                continue;
            };
            if exhausted(cli, &alt.name)?.is_none() {
                return Ok(Some(Pick {
                    cli,
                    model: alt.name,
                    effort: alt.effort,
                    executor: alt.executor,
                    why: format!("{}: {current_pool} reached its usage limit", cli.name()),
                }));
            }
        }
        Ok(None)
    }

    fn fallback_other(
        state_dir: &StateDir,
        other: Cli,
        kind: Kind,
        why: &str,
        refused: &dyn Fn(Cli) -> Option<String>,
        exhausted: ExhaustedCheck<'_>,
        signed_in: &dyn Fn(Cli) -> bool,
    ) -> Result<Option<Pick>, Error> {
        if !signed_in(other) || refused(other).is_some() {
            return Ok(None);
        }
        let other_model = Self::chosen_model(state_dir, other, "", kind);
        if exhausted(other, &other_model)?.is_none() {
            return Ok(Some(Pick {
                why: format!("{}: {why}", other.name()),
                ..Pick::plain(other)
            }));
        }
        if let Some(mut alt) =
            Self::alternate_pool_pick(state_dir, other, &other_model, kind, exhausted)?
        {
            alt.why = format!("{}: {why}", other.name());
            return Ok(Some(alt));
        }
        Ok(None)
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
        let kept = pick.clone();
        Self::before_start_in(
            state_dir,
            pick,
            kind,
            fallback_on,
            &|cli| Self::refused(conn, cli),
            &mut |cli, model| {
                let candidate = Pick {
                    model: model.to_string(),
                    ..Pick::plain(cli)
                };
                Ok(Self::exhausted_read(conn, state_dir, &candidate, kind, now))
            },
            signed_in,
        )
        .unwrap_or(kept)
    }

    fn refused_map(conn: &Db) -> Vec<(Cli, Option<String>)> {
        Cli::ALL
            .into_iter()
            .map(|cli| (cli, Self::refused(conn, cli)))
            .collect()
    }

    fn refused_in(map: &[(Cli, Option<String>)], cli: Cli) -> Option<String> {
        map.iter()
            .find(|(one, _)| *one == cli)
            .and_then(|(_, why)| why.clone())
    }

    fn pick_for(cli: Cli, model: &str) -> Pick {
        Pick {
            model: model.to_string(),
            ..Pick::plain(cli)
        }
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
        let refused = Self::refused_map(conn);
        Self::before_start_in(
            state_dir,
            pick,
            kind,
            fallback_on,
            &|cli| Self::refused_in(&refused, cli),
            &mut |cli, model| {
                Self::exhausted(
                    conn,
                    state_dir,
                    &Self::pick_for(cli, model),
                    kind,
                    now,
                    claude,
                    notifier,
                )
            },
            &|cli| net.standing_for(cli).is_in(),
        )
    }

    fn before_start_in(
        state_dir: &StateDir,
        pick: Pick,
        kind: Kind,
        fallback_on: bool,
        refused: &dyn Fn(Cli) -> Option<String>,
        exhausted: ExhaustedCheck<'_>,
        signed_in: &dyn Fn(Cli) -> bool,
    ) -> Result<Pick, Error> {
        let chosen = Self::chosen_model(state_dir, pick.cli, &pick.model, kind);
        let primary_refused = refused(pick.cli);
        let why = match primary_refused.clone() {
            Some(why) => why,
            None => match exhausted(pick.cli, &chosen)? {
                None => return Ok(pick),
                Some(why) => why,
            },
        };
        if !fallback_on {
            return Err(Error::Held(why));
        }
        if primary_refused.is_none() {
            if let Some(alt) =
                Self::alternate_pool_pick(state_dir, pick.cli, &chosen, kind, exhausted)?
            {
                return Ok(alt);
            }
        }
        Self::fallback_other(
            state_dir,
            pick.cli.other(),
            kind,
            &why,
            refused,
            exhausted,
            signed_in,
        )?
        .ok_or(Error::Held(why))
    }

    #[cfg(test)]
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
            why: format!(
                "{}: {} reached its usage limit",
                other.name(),
                pick.cli.name()
            ),
            ..Pick::plain(other)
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
    ) -> Option<Pick> {
        if record.continued_from.is_some() || !Cli::usage_fallback(&Settings::of(state_dir)) {
            return None;
        }
        let refused = Self::refused_map(conn);
        let net = Providers::new(state_dir);
        Self::can_continue_in(
            state_dir,
            record,
            true,
            &|cli| Self::refused_in(&refused, cli),
            &mut |cli, model| {
                Self::exhausted(
                    conn,
                    state_dir,
                    &Self::pick_for(cli, model),
                    record.kind,
                    now,
                    claude,
                    notifier,
                )
            },
            &|cli| net.standing_for(cli).is_in(),
        )
    }

    pub(crate) fn can_continue_read(
        conn: &Db,
        state_dir: &StateDir,
        record: &Record,
        now: i64,
    ) -> Option<Pick> {
        let fallback_on = Cli::usage_fallback(&Settings::of(state_dir));
        let net = Providers::new(state_dir);
        Self::can_continue_in(
            state_dir,
            record,
            fallback_on,
            &|cli| Self::refused(conn, cli),
            &mut |cli, model| {
                Ok(Self::exhausted_read(
                    conn,
                    state_dir,
                    &Self::pick_for(cli, model),
                    record.kind,
                    now,
                ))
            },
            &|cli| net.standing_for(cli).is_in(),
        )
    }

    fn can_continue_in(
        state_dir: &StateDir,
        record: &Record,
        fallback_on: bool,
        refused: &dyn Fn(Cli) -> Option<String>,
        exhausted: ExhaustedCheck<'_>,
        signed_in: &dyn Fn(Cli) -> bool,
    ) -> Option<Pick> {
        if !fallback_on || record.continued_from.is_some() {
            return None;
        }
        let current_model =
            Self::chosen_model(state_dir, record.cli, &record.cli_model, record.kind);
        if refused(record.cli).is_none() {
            if let Ok(Some(alt)) = Self::alternate_pool_pick(
                state_dir,
                record.cli,
                &current_model,
                record.kind,
                exhausted,
            ) {
                return Some(alt);
            }
        }
        let why = refused(record.cli)
            .unwrap_or_else(|| format!("{} reached its usage limit", record.cli.name()));
        Self::fallback_other(
            state_dir,
            record.cli.other(),
            record.kind,
            &why,
            refused,
            exhausted,
            signed_in,
        )
        .ok()
        .flatten()
    }

    #[cfg(test)]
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

    pub fn should_start_fresh_on_resume(
        conn: &Db,
        state_dir: &StateDir,
        record: &Record,
        now: i64,
    ) -> bool {
        if record.kind == Kind::Chat {
            return false;
        }
        let settings = Settings::of(state_dir);
        let configured = Pick::for_state(state_dir, &settings, record.kind);
        if configured.cli == record.cli {
            return false;
        }
        let explicit = settings
            .setting("sessions")
            .get("cli")
            .and_then(serde_json::Value::as_str)
            .and_then(Cli::parse)
            .is_some()
            || ProviderRule::list(&settings)
                .iter()
                .any(|rule| rule.matches(record.kind));
        if explicit || record.continued_from.is_some() || Self::refused(conn, record.cli).is_some()
        {
            return true;
        }
        let candidate = Pick {
            model: record.cli_model.clone(),
            ..Pick::plain(record.cli)
        };
        Self::exhausted_read(conn, state_dir, &candidate, record.kind, now).is_some()
    }

    pub fn resume_cli(
        conn: &mut Db,
        state_dir: &StateDir,
        record: &Record,
        now: i64,
        claude: Option<&dyn Provider>,
        notifier: Option<&dyn Notifier>,
    ) -> Result<Option<Pick>, Error> {
        if record.kind == Kind::Chat
            || record.continued_from.is_some()
            || !Cli::usage_fallback(&Settings::of(state_dir))
        {
            return Ok(None);
        }
        let net = Providers::new(state_dir);
        let refused_list = Self::refused_map(conn);
        let refused = |cli: Cli| Self::refused_in(&refused_list, cli);
        let mut check = |cli: Cli, model: &str| {
            let candidate = Self::pick_for(cli, model);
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
        };
        let current_model =
            Self::chosen_model(state_dir, record.cli, &record.cli_model, record.kind);
        let why = if let Some(why) = refused(record.cli) {
            why
        } else {
            let Some(why) = check(record.cli, &current_model)? else {
                return Ok(None);
            };
            if let Some(alt) = Self::alternate_pool_pick(
                state_dir,
                record.cli,
                &current_model,
                record.kind,
                &mut check,
            )? {
                return Ok(Some(alt));
            }
            why
        };
        Self::fallback_other(
            state_dir,
            record.cli.other(),
            record.kind,
            &why,
            &refused,
            &mut check,
            &|cli| net.standing_for(cli).is_in(),
        )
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
        let Some(target) =
            Self::can_continue(conn, launcher.state_dir(), record, now, claude, notifier)
        else {
            return Continued::NotPossible;
        };
        Self::continue_as(launcher, conn, record, &target)
    }

    pub(crate) fn continue_as(
        launcher: &Launcher<'_>,
        conn: &mut Db,
        record: &Record,
        target: &Pick,
    ) -> Continued {
        let prompt = Self::prompt(record);
        match launcher.continue_from(conn, record, target, &prompt) {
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
                other: target.cli,
                why: why.to_string(),
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/handover.rs"]
mod tests;
