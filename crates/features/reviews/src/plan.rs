use std::path::Path;

use prw_core::cli::limithit::LimitSource;
use prw_core::cli::log::SessionLog;
use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_errors::Report;
use prw_pr::engine::Ctx;
use prw_sessions::handover::Handover;
use prw_sessions::launch::Launcher;
use prw_sessions::record::Record;
use prw_store::fable::{self, Fable};
use prw_store::pass::PassEvent;
use prw_store::store::Connection;
use prw_store::{door, keep};
use prw_types::clock::{self, Civil};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::holds::Hold;
use crate::hung::Hung;
use crate::lockbody::{LockBody, StopCause};
use crate::pass;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::screen::Screen;

const HOLD: &str = "plan-until";
const STOPPED: &str = "plan-stopped";
const SOURCE: &str = "plan-limit";

const TAIL: u64 = 64 * 1024;
const NO_TIME: i64 = 3600;
const LONGEST: i64 = 8 * clock::DAY;
const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

pub struct PlanLimit;

impl PlanLimit {
    fn source(cli: Cli) -> String {
        cli.provider().info().log_source(SOURCE)
    }

    pub fn until(conn: &Connection, cli: Cli, now: i64) -> Result<Option<i64>, Failure> {
        let keep = keep::Keep::on(conn);
        let kept = keep.note_get(HOLD, cli.word())?.or_else(|| {
            cli.provider()
                .info()
                .has_local_usage_hold()
                .then(|| keep.note_get(HOLD, "all").ok().flatten())
                .flatten()
        });
        Ok(kept
            .and_then(|text| text.parse::<i64>().ok())
            .filter(|until| *until > now))
    }

    pub fn stopped_until(conn: &Connection, key: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(STOPPED, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
    }

    pub fn forget(conn: &mut Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(STOPPED, key)
    }

    #[cfg(test)]
    pub(crate) fn says(text: &str) -> bool {
        prw_core::cli::limithit::LimitHit::says(text)
    }

    #[cfg(test)]
    pub(crate) fn starts(line: &str) -> bool {
        prw_core::cli::limithit::LimitHit::starts(line)
    }

    #[cfg(test)]
    pub fn on_screen(lines: &[String]) -> Option<String> {
        prw_core::cli::limithit::LimitHit::on_screen(lines)
    }

    pub fn on_screen_for(cli: Cli, lines: &[String]) -> Option<String> {
        cli.provider()
            .limit_hit(&LimitSource::Screen(lines))
            .map(|hit| hit.text)
    }

    pub fn in_log_for(cli: Cli, path: &Path) -> Option<(String, Option<i64>)> {
        let entries = SessionLog::at(cli, path).tail_entries(TAIL);
        cli.provider()
            .limit_hit(&LimitSource::Log(&entries))
            .map(|hit| (hit.text, hit.at))
    }

    pub fn reset_at(said: &str, since: i64) -> i64 {
        Self::named(said, since)
            .filter(|at| *at > since && *at <= since + LONGEST)
            .unwrap_or(since + NO_TIME)
    }

    fn named(said: &str, since: i64) -> Option<i64> {
        if let Some((_, rest)) = said.split_once('|') {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if digits.len() == 10 {
                return digits.parse().ok();
            }
        }
        let lower = said.to_lowercase();
        let (_, after) = lower.split_once("reset")?;
        let tokens: Vec<&str> = after
            .trim_start_matches('s')
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|token| !token.is_empty())
            .collect();
        let mut at = usize::from(tokens.first() == Some(&"at"));
        let date = tokens.get(at).and_then(|token| {
            let month = MONTHS
                .iter()
                .position(|name| token.trim_end_matches('.').starts_with(name))?;
            let day: i64 = tokens.get(at + 1)?.trim_end_matches('.').parse().ok()?;
            Some((i64::try_from(month).unwrap_or(i64::MAX) + 1, day))
        });
        if date.is_some() {
            at += 2;
            at += usize::from(tokens.get(at) == Some(&"at"));
        }
        let clock_time = tokens.get(at)?;
        let (digits, half) = clock_time
            .strip_suffix("am")
            .map(|digits| (digits, 0))
            .or_else(|| clock_time.strip_suffix("pm").map(|digits| (digits, 12)))?;
        let (hour, minute) = match digits.split_once(':') {
            Some((hour, minute)) => (hour.parse::<i64>().ok()?, minute.parse::<i64>().ok()?),
            None => (digits.parse::<i64>().ok()?, 0),
        };
        if !(1..=12).contains(&hour) || minute > 59 {
            return None;
        }
        let (hour, offset) = (hour % 12 + half, clock::local_offset(since));
        let here = since + offset;
        let today = here.div_euclid(clock::DAY);
        let from_midnight = hour * 3600 + minute * 60;
        let wall = match date {
            None => {
                let wall = today * clock::DAY + from_midnight;
                if wall <= here {
                    wall + clock::DAY
                } else {
                    wall
                }
            }
            Some((month, day)) => {
                let year = Civil::of_days(today).year;
                let on = |year: i64| -> Option<i64> {
                    let midnight = clock::parse(&format!("{year:04}-{month:02}-{day:02}"))?;
                    (Civil::of_days(midnight / clock::DAY) == Civil { year, month, day })
                        .then_some(midnight + from_midnight)
                };
                let wall = on(year)?;
                if wall < here - clock::DAY {
                    on(year + 1)?
                } else {
                    wall
                }
            }
        };
        Some(wall - offset)
    }

    fn met(
        ctx: &Ctx,
        screen: &Screen,
        key: &str,
    ) -> Result<Option<(Record, String, Option<i64>)>, Failure> {
        let Some(session) = ReviewPass::of(key)
            .session(ctx)?
            .and_then(|id| id.parse().ok())
            .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
            .filter(|session| session.state != "ended")
        else {
            return Ok(None);
        };
        if let Some(log) = session
            .conversation
            .as_ref()
            .and_then(|id| SessionLog::of(session.cli, Path::new(&session.folder), id))
        {
            return Ok(Self::in_log_for(session.cli, log.path())
                .map(|(said, written)| (session, said, written)));
        }
        let lines = screen.lines(session.id.as_str());
        Ok(Self::on_screen_for(session.cli, &lines).map(|said| (session, said, None)))
    }

    pub fn run(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        screen: &Screen,
        hung: &Hung,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
        board: Option<&dyn TicketBoard>,
    ) -> Result<(), Failure> {
        for cli in Cli::ALL {
            let legacy = cli.provider().info().has_local_usage_hold()
                && keep::Keep::on(ctx.conn).note_get(HOLD, "all")?.is_some();
            let has_own = keep::Keep::on(ctx.conn)
                .note_get(HOLD, cli.word())?
                .is_some();
            if (has_own || legacy) && Self::until(ctx.conn, cli, ctx.now)?.is_none() {
                keep::Keep::on(ctx.conn).note_del(HOLD, cli.word())?;
                if legacy {
                    keep::Keep::on(ctx.conn).note_del(HOLD, "all")?;
                }
                prw_errors::Record::recovered(state_dir, &Self::source(cli));
            }
        }
        for key in ReviewPass::keys_in(ctx, "running")? {
            let Some((session, said, written)) = Self::met(ctx, screen, &key)? else {
                continue;
            };
            let reset = Self::reset_at(&said, written.unwrap_or(ctx.now));
            if session.cli.claude_model_rules() && fable::is_fable(&said) {
                Fable::mark(ctx.conn, reset)?;
            } else {
                Self::hold(ctx, state_dir, session.cli, &said, reset)?;
            }
            let host = SessionHost::new(state_dir);
            let launcher = Launcher::of(state_dir, &host, &HostPrograms, claude, notifier, board);
            if let Ok(Some(next_id)) =
                Handover::continue_on_other(&launcher, ctx.conn, &session, ctx.now)
            {
                ReviewPass::of(&key).set_session(ctx, next_id.as_str())?;
                log::action(&format!(
                    "{key}: {} hit its limit, continued as {next_id}",
                    session.cli.name()
                ));
                continue;
            }
            Self::stop(ctx, hung, &key, reset)?;
        }
        Ok(())
    }

    fn hold(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        cli: Cli,
        said: &str,
        reset: i64,
    ) -> Result<(), Failure> {
        let kept = keep::Keep::on(ctx.conn).note_get(HOLD, cli.word())?;
        if reset > ctx.now && kept.as_deref() != Some(reset.to_string().as_str()) {
            keep::Keep::on(ctx.conn).note_put(HOLD, cli.word(), &reset.to_string())?;
            let source = Self::source(cli);
            let mut error = Report::new(
                &source,
                "warning",
                &format!("{}'s plan limit is reached", cli.name()),
            );
            error.detail = Some(said.into());
            error.fix_hint = Some(format!(
                "Reviews go on by themselves after {}.",
                LockBody::utc_time(reset)
            ));
            error.send(state_dir);
        }
        Ok(())
    }

    fn stop(ctx: &mut Ctx, hung: &Hung, key: &str, reset: i64) -> Result<(), Failure> {
        let began = door::Kept::read(ctx.conn, pass::PASS, key)?.map_or(ctx.now, |kept| kept.since);
        let review = ReviewPass::of(key);
        let by_hand = review.by_hand(ctx)?;
        let news = review.news(ctx)?;
        hung.end_running(ctx, key, PassEvent::Hung, Who::App, StopCause::UsageLimit)?;
        keep::Keep::on(ctx.conn).note_put(STOPPED, key, &reset.to_string())?;
        review.queue(ctx)?;
        if let Some(since) = &news {
            review.news_put(ctx, since)?;
        }
        let entry = Entry {
            at: began,
            lines: ctx.picture(key).map_or(0, |picture| picture.size),
            asked: if by_hand {
                Some(Entry::next_ask(ctx.conn)?)
            } else {
                None
            },
            ..Entry::default()
        };
        entry.put(ctx.conn, key)?;
        Hold::clear(ctx.conn, key)
    }
}

#[cfg(test)]
#[path = "tests/plan.rs"]
mod tests;
