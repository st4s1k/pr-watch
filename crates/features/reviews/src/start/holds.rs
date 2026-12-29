use prw_core::config::Settings;
use prw_core::session::Kind;
#[cfg(test)]
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
#[cfg(test)]
use prw_pr::lane::DirectCtx;
use prw_types::failure::Failure;

use super::Start;
use crate::holds::Hold;
use crate::plan::PlanLimit;
use crate::queue::Entry;
use crate::reviewrules::Rules;
use crate::rules::start::{RoundHoldsSnap, StartRule};
use crate::time::Day;

pub(super) struct RoundHolds {
    now: i64,
    plan_reset: Option<i64>,
    agy_reset: Option<i64>,
    usage_held: Option<(i64, String)>,
    day_started: Option<u32>,
    other_ready: bool,
}

struct UsageOfCtx<'l, L: CtxLane>(&'l L);

#[derive(Clone, Copy)]
struct OtherCheck<'a> {
    settings: &'a Settings,
    cli: prw_core::cli::Cli,
    now: i64,
    passes: &'a [prw_usage::Pass],
}

impl<L: CtxLane> prw_usage::lane::UsageLane for UsageOfCtx<'_, L> {
    fn read<T>(&self, job: impl FnOnce(&prw_store::store::Db) -> T) -> Result<T, Failure> {
        self.0.read(|ctx| job(ctx.conn))
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut prw_store::store::Db) -> T + Send + 'static,
    ) -> Result<T, Failure> {
        self.0.write(move |ctx| job(ctx.conn))
    }
}

impl RoundHolds {
    fn pool_free_in(
        start: &Start<'_>,
        lane: &impl CtxLane,
        cli: prw_core::cli::Cli,
        model: &str,
        now: i64,
        passes: &[prw_usage::Pass],
    ) -> Result<bool, Failure> {
        if lane
            .read(|ctx| PlanLimit::until_for(ctx.conn, cli, model, now))??
            .is_some()
        {
            return Ok(false);
        }
        let source = prw_usage::agy::SourceId::of_model(cli, model);
        let usage = UsageOfCtx(lane);
        if prw_usage::hold::Hold::new(
            start.parts.state_dir,
            start.parts.claude,
            start.parts.notifier,
            &prw_errors::ErrorLog,
        )
        .with_agy(&prw_usage::answer::RealAgyUsage)
        .peek_for_in(&usage, source, "review", now, passes)?
        .is_some()
        {
            return Ok(false);
        }
        if !cli.provider().info().has_local_usage_hold()
            && prw_sessions::handover::Handover::agy_out_until(start.parts.state_dir, model, now)
                .is_some()
        {
            return Ok(false);
        }
        Ok(true)
    }

    fn alternate_pool_ready_in(
        start: &Start<'_>,
        lane: &impl CtxLane,
        cli: prw_core::cli::Cli,
        current_model: &str,
        now: i64,
        passes: &[prw_usage::Pass],
    ) -> Result<bool, Failure> {
        let provider = cli.provider();
        let current_pool = provider.usage_pool(current_model);
        for &pool in provider.usage_pools() {
            if pool == current_pool {
                continue;
            }
            let Some(alt) = provider.pool_fallback_model(start.parts.state_dir, "full", pool)
            else {
                continue;
            };
            if Self::pool_free_in(start, lane, cli, &alt.name, now, passes)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn of_in(
        start: &Start<'_>,
        lane: &impl CtxLane,
        rules: &Rules,
    ) -> Result<Self, Failure> {
        let state_dir = start.parts.state_dir;
        let settings = Settings::of(state_dir);
        let pick = prw_core::cli::pick::Pick::for_state(state_dir, &settings, Kind::Review);
        let cli = pick.cli;
        let model = if pick.model.is_empty() {
            let saved = settings.model_of(cli, "full").name;
            if saved.is_empty() {
                cli.provider().info().default_for("full").model.to_string()
            } else {
                saved
            }
        } else {
            pick.model
        };
        let (now, passes, refused, plan_reset) = lane.read(|ctx| {
            let now = ctx.now;
            let passes = prw_sessions::usage::SessionUsage::passes(ctx.conn)?;
            let refused = prw_sessions::planhold::PlanHold::refused(ctx.conn, cli)?;
            let plan_reset = PlanLimit::until_for(ctx.conn, cli, &model, now)?;
            Ok::<_, Failure>((now, passes, refused, plan_reset))
        })??;
        let plan_reset = plan_reset.or_else(|| refused.as_ref().map(|_| now + 3600));
        let local_usage = cli.provider().info().has_local_usage_hold();
        let agy_reset = if plan_reset.is_none() && !local_usage {
            prw_sessions::handover::Handover::agy_out_until(state_dir, &model, now)
        } else {
            None
        };
        let source = prw_usage::agy::SourceId::of_model(cli, &model);
        let usage = UsageOfCtx(lane);
        let usage_held = prw_usage::hold::Hold::new(
            state_dir,
            start.parts.claude,
            start.parts.notifier,
            &prw_errors::ErrorLog,
        )
        .with_agy(&prw_usage::answer::RealAgyUsage)
        .check_for_in(&usage, source, "review", now, &passes)?
        .map(|held| (held.until, held.limit.into()));
        let needs_other = refused.is_some()
            || plan_reset.is_some()
            || agy_reset.is_some()
            || usage_held.is_some();
        let other_ready = if needs_other && prw_core::cli::Cli::usage_fallback(&settings) {
            let same_cli_pool = refused.is_none()
                && Self::alternate_pool_ready_in(start, lane, cli, &model, now, &passes)?;
            if same_cli_pool {
                true
            } else {
                Self::other_ready_in(
                    start,
                    lane,
                    &OtherCheck {
                        settings: &settings,
                        cli,
                        now,
                        passes: &passes,
                    },
                )?
            }
        } else {
            false
        };
        let day_started = if rules.max_per_day.is_some() {
            Some(lane.read(|ctx| Day::started(ctx.conn, now))??)
        } else {
            None
        };
        Ok(Self {
            now,
            plan_reset,
            agy_reset,
            usage_held,
            day_started,
            other_ready,
        })
    }

    #[cfg(test)]
    pub(super) fn other_ready(
        start: &Start<'_>,
        ctx: &mut Ctx,
        settings: &Settings,
        cli: prw_core::cli::Cli,
        passes: &[prw_usage::Pass],
    ) -> Result<bool, Failure> {
        let now = ctx.now;
        Self::other_ready_in(
            start,
            &DirectCtx::on(ctx),
            &OtherCheck {
                settings,
                cli,
                now,
                passes,
            },
        )
    }

    fn other_ready_in(
        start: &Start<'_>,
        lane: &impl CtxLane,
        check: &OtherCheck<'_>,
    ) -> Result<bool, Failure> {
        let &OtherCheck {
            settings,
            cli,
            now,
            passes,
        } = check;
        if !prw_core::cli::Cli::usage_fallback(settings) {
            return Ok(false);
        }
        let other = cli.other();
        if !prw_core::cli::providers::Providers::new(start.parts.state_dir)
            .standing_for(other)
            .is_in()
        {
            return Ok(false);
        }
        if lane
            .read(|ctx| prw_sessions::planhold::PlanHold::refused(ctx.conn, other))??
            .is_some()
        {
            return Ok(false);
        }
        let saved = settings.model_of(other, "full").name;
        let other_model = if saved.is_empty() {
            other
                .provider()
                .info()
                .default_for("full")
                .model
                .to_string()
        } else {
            saved
        };
        if Self::pool_free_in(start, lane, other, &other_model, now, passes)? {
            return Ok(true);
        }
        Self::alternate_pool_ready_in(start, lane, other, &other_model, now, passes)
    }

    pub(super) fn for_entry(&self, rules: &Rules, entry: &Entry) -> Vec<Hold> {
        StartRule::holds_for_entry(
            &RoundHoldsSnap {
                now: self.now,
                plan_reset: self.plan_reset,
                agy_reset: self.agy_reset,
                usage_held: self.usage_held.clone(),
                day_started: self.day_started,
                other_ready: self.other_ready,
            },
            rules,
            entry,
        )
    }
}
