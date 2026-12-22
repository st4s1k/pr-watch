use super::cicheck::{CiCheck, CiOutcome, CiWorld, RunCancelled};
use super::cirun::CiRun;
use super::short;
use crate::error::Error;
use crate::standing::{self, CheckKind};
use std::ops::Deref;
use tracing::field::Empty;
use tracing::Span;

pub trait CiUnderWay {
    fn finish(self: Box<Self>, stop: &dyn Fn() -> bool) -> Result<CiOutcome, RunCancelled>;
    fn cancel(self: Box<Self>);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotStarted {
    Unavailable(String),
    Cancelled,
}

pub type CiStart<'a> = Result<Box<dyn CiUnderWay + 'a>, NotStarted>;

pub(super) struct UnderWay<W> {
    world: W,
    run: CiRun,
    span: Span,
}

impl<W: Deref<Target: CiWorld + Sized>> UnderWay<W> {
    pub(super) fn start(
        world: W,
        sha: &str,
        branch: &str,
        line: &str,
        stop: &dyn Fn() -> bool,
    ) -> Result<Self, NotStarted> {
        let span = tracing::info_span!("ci", sha = short(sha), result = Empty);
        let started = span.in_scope(|| CiRun::start(&*world, sha, branch, line));
        let run = match started {
            Ok(run) => run,
            Err(why) => return Err(Self::unavailable(&*world, &span, sha, &why)),
        };
        let mut under_way = Self { world, run, span };
        match under_way.follow(stop, CiRun::begin) {
            Ok(Ok(())) => Ok(under_way),
            Ok(Err(why)) => Err(Self::unavailable(
                &*under_way.world,
                &under_way.span,
                sha,
                &why,
            )),
            Err(RunCancelled) => Err(NotStarted::Cancelled),
        }
    }

    fn unavailable(world: &dyn CiWorld, span: &Span, sha: &str, why: &Error) -> NotStarted {
        let why = why.to_string();
        Self::settle(world, span, sha, &CiOutcome::Unavailable(why.clone()));
        NotStarted::Unavailable(why)
    }

    fn follow<T>(
        &mut self,
        stop: &dyn Fn() -> bool,
        step: fn(&mut CiRun, &dyn CiWorld) -> Option<T>,
    ) -> Result<T, RunCancelled> {
        standing::update_current(|s, now| s.set_check(CheckKind::LinuxCi, now));
        let span = self.span.clone();
        span.in_scope(|| loop {
            if let Some(end) = step(&mut self.run, &*self.world) {
                return Ok(end);
            }
            if stop() {
                self.end();
                return Err(RunCancelled);
            }
            self.world.sleep(self.run.pause());
        })
    }

    fn end(&mut self) {
        self.run.cancel(&*self.world);
        self.span.record("result", "cancelled");
    }

    fn settle(world: &dyn CiWorld, span: &Span, sha: &str, outcome: &CiOutcome) {
        let result = match outcome {
            CiOutcome::Green { .. } => "green",
            CiOutcome::Red { .. } => "red",
            CiOutcome::Unavailable(_) => "unavailable",
        };
        span.record("result", result);
        match outcome {
            CiOutcome::Unavailable(why) => {
                world.say(&format!(
                    "  Linux CI unavailable: {why} ({} is checked on this Mac)",
                    short(sha)
                ));
                let streak = world.unavailable_streak().saturating_add(1);
                world.record_unavailable(streak, why);
            }
            CiOutcome::Green { .. } | CiOutcome::Red { .. } => world.clear_unavailable(),
        }
        CiCheck::record(world, sha, outcome);
    }
}

impl<W: Deref<Target: CiWorld + Sized>> CiUnderWay for UnderWay<W> {
    fn finish(mut self: Box<Self>, stop: &dyn Fn() -> bool) -> Result<CiOutcome, RunCancelled> {
        self.run.wait_from_now(&*self.world);
        let outcome = self.follow(stop, CiRun::look)?;
        Self::settle(&*self.world, &self.span, self.run.sha(), &outcome);
        Ok(outcome)
    }

    fn cancel(mut self: Box<Self>) {
        self.end();
    }
}
