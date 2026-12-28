use prw_core::cli::log::SessionLog;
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

use crate::error::HeldError;
use crate::handoverprompt::HandoverPrompt;
use crate::launch::Launcher;
use crate::planhold::PlanHold;
use crate::record::Record;
use crate::usage::SessionUsage;
use crate::Error;

type ExhaustedCheck<'a> = &'a mut dyn FnMut(Cli, &str) -> Result<Option<HeldError>, Error>;

#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub enum Continued {
    As(SessionId),
    CouldNot { other: Cli, why: String },
    NotPossible,
}

struct GateCheck<'a> {
    state_dir: &'a StateDir,
    kind: Kind,
    now: i64,
    claude: &'a dyn Provider,
    notifier: &'a dyn Notifier,
    by_hand: bool,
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
        check: &GateCheck<'_>,
        pick: &Pick,
    ) -> Result<Option<HeldError>, Error> {
        let cli = pick.cli;
        if let Some(why) = Self::refused(conn, cli) {
            return Ok(Some(HeldError::plan(why)));
        }
        let chosen = Self::chosen_model(check.state_dir, cli, &pick.model, check.kind);
        if Self::plan_until_for(conn, cli, &chosen, check.now).is_some() {
            return Ok(Some(HeldError::plan(format!(
                "{} reached its usage limit",
                cli.name()
            ))));
        }
        let resolved = Pick {
            model: chosen.clone(),
            ..pick.clone()
        };
        if !check.by_hand {
            if let Some(held) = SessionUsage::held_pick_gate(
                conn,
                check.state_dir,
                &resolved,
                check.kind,
                check.now,
                check.claude,
                check.notifier,
            )? {
                return Ok(Some(HeldError::gate(held, check.now)));
            }
        }
        if !cli.provider().info().has_local_usage_hold()
            && Self::agy_out_on(conn, check.state_dir, &chosen, check.now).is_some()
        {
            return Ok(Some(HeldError::plan(format!(
                "{} reached its usage limit",
                cli.name()
            ))));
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
                let candidate = Self::pick_for(cli, model);
                Ok(Self::exhausted_read(conn, state_dir, &candidate, kind, now)
                    .map(HeldError::plan))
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

    fn quota_until(
        conn: &mut Db,
        state_dir: &StateDir,
        pick: &Pick,
        kind: Kind,
        now: i64,
    ) -> Option<i64> {
        let cli = pick.cli;
        let chosen = Self::chosen_model(state_dir, cli, &pick.model, kind);
        if let Some(until) = Self::plan_until_for(conn, cli, &chosen, now) {
            return Some(until);
        }
        if !cli.provider().info().has_local_usage_hold() {
            return Self::agy_out_on(conn, state_dir, &chosen, now);
        }
        None
    }

    pub fn gate_for(
        conn: &mut Db,
        state_dir: &StateDir,
        kind: Kind,
        now: i64,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Result<Option<Held>, Error> {
        let settings = Settings::of(state_dir);
        let pick = Pick::for_state(state_dir, &settings, kind);
        match Self::before_start(conn, state_dir, pick.clone(), kind, now, claude, notifier) {
            Ok(_) => Ok(None),
            Err(Error::Held(held)) => Ok(Some(held.gate.unwrap_or_else(|| Held {
                limit: "usage limit",
                until: Self::quota_until(conn, state_dir, &pick, kind, now).unwrap_or(now + 300),
            }))),
            Err(why) => Err(why),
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
        Self::check_before_start(
            conn,
            pick,
            &GateCheck {
                state_dir,
                kind,
                now,
                claude,
                notifier,
                by_hand: false,
            },
        )
    }

    pub fn before_start_by_hand(
        conn: &mut Db,
        state_dir: &StateDir,
        pick: Pick,
        kind: Kind,
        now: i64,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Result<Pick, Error> {
        Self::check_before_start(
            conn,
            pick,
            &GateCheck {
                state_dir,
                kind,
                now,
                claude,
                notifier,
                by_hand: true,
            },
        )
    }

    fn check_before_start(conn: &mut Db, pick: Pick, check: &GateCheck<'_>) -> Result<Pick, Error> {
        let fallback_on = Cli::usage_fallback(&Settings::of(check.state_dir));
        let net = Providers::new(check.state_dir);
        let refused = Self::refused_map(conn);
        Self::before_start_in(
            check.state_dir,
            pick,
            check.kind,
            fallback_on,
            &|cli| Self::refused_in(&refused, cli),
            &mut |cli, model| Self::exhausted(conn, check, &Self::pick_for(cli, model)),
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
            Some(why) => HeldError::plan(why),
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
            &why.message,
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
        exhausted: &mut dyn FnMut(Cli) -> Result<Option<HeldError>, Error>,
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
        HandoverPrompt::prompt(record)
    }

    pub fn move_prompt(prior: &Record, note: &str) -> String {
        HandoverPrompt::move_prompt(prior, note)
    }

    pub(crate) fn resume_prompt(prior: &Record, input: &str) -> String {
        HandoverPrompt::resume_prompt(prior, input)
    }

    #[cfg(test)]
    pub(crate) fn prompt_from_entries(
        record: &Record,
        entries: &[prw_core::cli::logentry::LogEntry],
    ) -> String {
        HandoverPrompt::prompt_from_entries(record, entries)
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
        let check = GateCheck {
            state_dir,
            kind: record.kind,
            now,
            claude,
            notifier,
            by_hand: false,
        };
        Self::can_continue_in(
            state_dir,
            record,
            true,
            &|cli| Self::refused_in(&refused, cli),
            &mut |cli, model| Self::exhausted(conn, &check, &Self::pick_for(cli, model)),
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
                )
                .map(HeldError::plan))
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
        if record.kind == Kind::Chat || !fallback_on || record.continued_from.is_some() {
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
                (Some(claude), Some(notifier)) => {
                    let gate = GateCheck {
                        state_dir,
                        kind: record.kind,
                        now,
                        claude,
                        notifier,
                        by_hand: false,
                    };
                    Self::exhausted(conn, &gate, &candidate)
                }
                _ => Ok(
                    Self::exhausted_read(conn, state_dir, &candidate, record.kind, now)
                        .map(HeldError::plan),
                ),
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
            why.message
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
