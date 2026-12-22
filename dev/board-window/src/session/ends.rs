use super::agy::Agy;
use super::clock::Clock;
use super::end::{Cutoff, End, ResumeSid};
use super::goeson::GoesOn;
use super::limitwait::LimitWait;
use super::sessions::Sessions;
use super::state::SessionState;
use super::{Session, Settings, MOST_CUTS};
use crate::reader::sources::Step;
use regex::Regex;
use std::sync::LazyLock;

static LIMITED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"(?i)usage limit|hit your .*limit|reached your .*limit|limit reached|rate limit"
    )
});
static FABLE_LIMIT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)reached your fable limit"));
static OFFLINE: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"(?i)can't reach the api|ENOTFOUND|ECONNRESET|ETIMEDOUT|ECONNREFUSED|connection refused|API Error: 5[0-9][0-9]|overloaded|network|failed to refresh oauth token"
    )
});
static REFUSED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"(?i)not logged in|failed to authenticate|disabled claude subscription access|please run /login|login expired|invalid api key|oauth token|can't use your claude subscription|claude code isn't included in your plan"
    )
});
static CREDIT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)credit balance (is )?too low|billing_error"));
static BACKGROUND: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)^Background tasks still running\b"));
static NAMES_RESET: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)\bresets?\b|\|[0-9]{10}\b"));

pub struct Ends;

impl Ends {
    pub fn split_lines(text: &str) -> Vec<&str> {
        let mut lines: Vec<&str> = text
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .flat_map(|l| l.split('\r'))
            .collect();
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        lines
    }

    fn last_lines<'a>(texts: &[&'a str], n: usize) -> Vec<&'a str> {
        texts
            .iter()
            .flat_map(|t| {
                Self::split_lines(t)
                    .into_iter()
                    .rev()
                    .take(n)
                    .rev()
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn any_line(texts: &[&str], n: usize, said: &Regex) -> bool {
        Self::last_lines(texts, n).iter().any(|l| said.is_match(l))
    }

    pub fn limited(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 5, &LIMITED)
    }

    pub fn fable_limited(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 5, &FABLE_LIMIT)
    }

    pub fn limit_line(answer: &str, err: &str) -> String {
        let said: Vec<&str> = Self::last_lines(&[answer, err], 5)
            .into_iter()
            .filter(|l| LIMITED.is_match(l))
            .collect();
        said.iter()
            .find(|l| NAMES_RESET.is_match(l))
            .or(said.first())
            .unwrap_or(&"")
            .to_string()
    }

    pub fn offline(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 3, &OFFLINE)
    }

    pub fn claude_refused(answer: &str, err: &str) -> bool {
        !Self::refusal_line(answer, err).is_empty()
    }

    pub fn refusal_line(answer: &str, err: &str) -> String {
        Self::last_lines(&[answer, err], 3)
            .into_iter()
            .find(|line| REFUSED.is_match(line) && !OFFLINE.is_match(line))
            .unwrap_or("")
            .to_string()
    }

    pub fn credit_gone(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 5, &CREDIT)
    }

    pub fn background_stopped(err: &str) -> bool {
        Self::any_line(&[err], 3, &BACKGROUND)
    }
}

pub enum Ended {
    Result(String),
    Parked,
    CreditGone,
    SubLimited,
    FableLimited,
    ClaudeRefused,
    GoesOn(GoesOn),
    GoesOnSame(GoesOn),
    AgyDeaf,
    AgyPartway,
    Done,
}

pub struct ClassifyCtx<'a> {
    pub state: &'a dyn SessionState,
    pub sessions: &'a dyn Sessions,
    pub step: Step,
    pub step_s: &'a Settings,
    pub label: &'a str,
    pub item: &'a str,
    pub on_agy: bool,
    pub task_given: bool,
    pub signed_in: bool,
    pub cuts: u32,
    pub sid_text: &'a str,
    pub text: &'a str,
    pub err: &'a str,
}

pub struct EndCtx<'a> {
    pub clock: &'a dyn Clock,
    pub state: &'a dyn SessionState,
    pub answer: String,
    pub step_model: &'a str,
    pub result: String,
    pub in_cloud: bool,
    pub last_sid: Option<ResumeSid>,
}

impl Ended {
    pub fn classify(ctx: &ClassifyCtx, done: &mut dyn FnMut() -> bool) -> Self {
        let mut result = Session::sure_of_with(
            ctx.sessions,
            ctx.state,
            &Session::result_of(ctx.text),
            ctx.label,
        );
        if result.is_empty() && done() {
            result = format!("READY {}", ctx.label);
        }
        if !result.is_empty() {
            return Self::Result(result);
        }
        if !ctx.item.is_empty() && ctx.state.item_parked(ctx.item) {
            return Self::Parked;
        }
        if ctx.on_agy
            && !ctx.task_given
            && !ctx.signed_in
            && !Agy::refused(ctx.err)
            && !Agy::has_error(ctx.err)
        {
            if let Some(on) =
                GoesOn::of(ctx.state, ctx.text, ctx.err, true).filter(|_| ctx.cuts < MOST_CUTS)
            {
                return Self::GoesOnSame(on);
            }
            return Self::AgyDeaf;
        }
        if ctx.step == Step::Api && Ends::credit_gone(ctx.text, ctx.err) {
            return Self::CreditGone;
        }
        if ctx.step == Step::Subscription
            && Ends::limited(ctx.text, ctx.err)
            && !Settings::is_fable(&ctx.step_s.model)
        {
            return Self::SubLimited;
        }
        if !ctx.on_agy
            && Settings::is_fable(&ctx.step_s.model)
            && Ends::fable_limited(ctx.text, ctx.err)
        {
            return Self::FableLimited;
        }
        if !ctx.on_agy && Ends::claude_refused(ctx.text, ctx.err) {
            return Self::ClaudeRefused;
        }
        if let Some(on) = GoesOn::of(ctx.state, ctx.text, ctx.err, ctx.on_agy)
            .filter(|_| ctx.cuts < MOST_CUTS && !ctx.sid_text.is_empty())
        {
            return Self::GoesOn(on);
        }
        if ctx.on_agy {
            return Self::AgyPartway;
        }
        Self::Done
    }

    pub fn into_end(ctx: EndCtx) -> End {
        let (text, err) = (
            ctx.state.read(&ctx.answer),
            ctx.state.read(&format!("{}.err", ctx.answer)),
        );
        let model = if ctx.step_model.is_empty() {
            ctx.state
                .read(&format!("{}.model", ctx.answer))
                .trim()
                .to_string()
        } else {
            ctx.step_model.to_string()
        };
        let silent = ctx.result.is_empty();
        End {
            limited: silent && Ends::limited(&text, &err),
            offline: silent && Ends::offline(&text, &err),
            cutoff: Cutoff {
                fable_limit: silent && Ends::fable_limited(&text, &err),
                login: silent && Ends::claude_refused(&text, &err),
                credit: silent && Ends::credit_gone(&text, &err),
            },
            limit_wait: LimitWait::after(&Ends::limit_line(&text, &err), ctx.clock.now()),
            result: ctx.result,
            answer: ctx.answer,
            model,
            stopped: false,
            resume: if ctx.in_cloud {
                None
            } else {
                ctx.last_sid.map(Box::new)
            },
        }
    }
}
