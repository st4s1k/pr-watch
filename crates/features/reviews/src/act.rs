use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_errors::Report;
use prw_pr::engine::{Ctx, StagedUnread};
use prw_pr::request::PullRequest;
use prw_sessions::{end::End, launch::Launcher, record::Record};
use prw_settings::prauto::PrAuto;
use prw_store::check::Round;
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::claim::Claim;
use crate::closes::Close;
use crate::firstlook::FirstLook;
use crate::holds::Hold;
use crate::hung::Hung;
use crate::lock::Lock;
use crate::lockbody::StopCause;
use crate::netcut::NetCut;
use crate::newslines::NewsLines;
use crate::oldguard::OldGuard;
use crate::pass::ReviewPass;
use crate::plan::PlanLimit;
use crate::queue::Entry;
use crate::refschange::RefsChange;
use crate::reported::Reported;
use crate::rules::Rules;
use crate::screen::Screen;
use crate::session::SessionWords;
use crate::short::Kind;
use crate::shortclear::Clear;
use crate::start;
use crate::start::Start;
use crate::stops::Stops;
use crate::textpass::TextPass;
use crate::ticketprint::TicketPrint;
use crate::view::View;

pub const NOT_STARTED: &str = "notstarted";

pub struct RunParts<'a> {
    pub reads: Option<&'a dyn GitHost>,
    pub writes: Option<&'a dyn GitHost>,
    pub branches: Option<&'a dyn GitHost>,
    pub git: Option<&'a dyn Git>,
    pub account: Option<&'a dyn GitHost>,
    pub board: Option<&'a dyn TicketBoard>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub include_mine: bool,
}

pub struct Act;

const LACKING_SOURCE: &str = "background reviews";

impl Act {
    pub fn run(round: &mut Round, parts: &RunParts<'_>) {
        let (state_dir, offline) = (round.state_dir, round.offline());
        let jira_me = round.jira_me;
        let known_tips: std::collections::HashMap<String, String> = round
            .repos
            .iter()
            .filter_map(|repo| {
                let sha = round.main_shas.get(repo.name.as_str())?;
                Some((
                    format!("https://{}/{}", repo.host_or_default(), repo.repo)
                        .to_ascii_lowercase(),
                    sha.to_string(),
                ))
            })
            .collect();
        let ctx = &mut Ctx::of(round);
        let start = Self::start_with(state_dir, parts);
        let close = start.close();
        Self::lacking(state_dir);
        Reported::of(state_dir, parts.sessions).sweep(ctx.conn);
        let done = close
            .run(ctx)
            .and_then(|()| {
                Self::settle(
                    ctx,
                    state_dir,
                    parts.sessions,
                    parts.programs,
                    parts.claude,
                    parts.notifier,
                    parts.board,
                )
            })
            .map(|()| {
                if let (Some(reads), Some(writes), Some(branches)) =
                    (parts.reads, parts.writes, parts.branches)
                {
                    SessionWords::new(
                        state_dir,
                        reads,
                        writes,
                        branches,
                        None,
                        parts.programs,
                        &close,
                    )
                    .with_account(parts.account)
                    .sweep(ctx);
                }
            })
            .and_then(|()| TicketPrint::of(parts.board).with_me(jira_me).watch(ctx))
            .and_then(|()| {
                RefsChange::watch_with(ctx, state_dir, parts.git, parts.board, &known_tips)
            })
            .and_then(|()| TextPass::watch(ctx))
            .and_then(|()| Clear::of(parts.writes).run(ctx, state_dir))
            .and_then(|()| Kind::look(ctx, state_dir))
            .and_then(|()| Self::discover(ctx, state_dir, &close, parts.include_mine))
            .and_then(|()| start.next(ctx))
            .and_then(|()| {
                if offline {
                    NetCut::run(ctx, &Screen::of(parts.sessions))
                } else {
                    Ok(())
                }
            })
            .and_then(|()| View::write(ctx, state_dir, &close));
        if let Err(why) = done {
            log::action(&format!("review: {}", why.line));
        }
    }

    fn start_with<'a>(state_dir: &'a StateDir, parts: &RunParts<'a>) -> Start<'a> {
        let start = Start::of(
            state_dir,
            parts.sessions,
            parts.programs,
            parts.claude,
            parts.notifier,
        )
        .with_account(parts.account);
        match (parts.reads, parts.writes, parts.branches) {
            (Some(reads), Some(writes), Some(branches)) => {
                start.with_github(reads, writes, branches, parts.git)
            }
            _ => start,
        }
    }

    pub fn one(
        ctx: &mut Ctx,
        parts: &RunParts<'_>,
        key: &str,
        resuming: bool,
    ) -> Result<(), Failure> {
        if ReviewPass::of(key).state(ctx)?.as_deref() != Some("queued") {
            return Ok(());
        }
        let state_dir = ctx.state_dir;
        let start = Self::start_with(state_dir, parts);
        start.start_one(ctx, key, resuming);
        View::write(ctx, state_dir, &start.close())
    }

    pub fn sweep_old_guard(
        round: &mut Round,
        reads: Option<&dyn GitHost>,
        writes: Option<&dyn GitHost>,
    ) {
        if let (Some(reads), Some(writes)) = (reads, writes) {
            OldGuard::of(reads, writes).sweep(round);
        }
    }

    pub fn offline(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
    ) {
        let close = Close::of(state_dir, sessions, programs);
        let done = NetCut::run(ctx, &Screen::of(sessions))
            .and_then(|()| View::write(ctx, state_dir, &close));
        if let Err(why) = done {
            log::action(&format!("review: {}", why.line));
        }
    }

    pub fn queued(ctx: &Ctx) -> usize {
        ReviewPass::free_in(ctx, "queued").map_or(0, |keys| keys.len())
    }

    fn settle(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
        claude: &dyn Provider,
        notifier: &dyn Notifier,
        board: Option<&dyn TicketBoard>,
    ) -> Result<(), Failure> {
        End::of(state_dir, sessions, programs, board)
            .reap(ctx.conn)
            .or_log("reap review sessions");
        let hung = Hung::of(state_dir, sessions, programs);
        let launcher = Launcher::of(state_dir, sessions, programs, claude, notifier, board);
        PlanLimit::run(ctx, state_dir, &Screen::of(sessions), &hung, &launcher)?;
        hung.run(ctx)?;
        for state in ["running", "paused"] {
            for key in ReviewPass::free_in(ctx, state)? {
                let pass = ReviewPass::of(&key);
                let id = pass.session(ctx)?.unwrap_or_default();
                let session = id
                    .parse()
                    .ok()
                    .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten());
                let live = session
                    .as_ref()
                    .is_some_and(|session| session.state != "ended");
                if !live {
                    let never_began = session
                        .as_ref()
                        .is_some_and(|session| session.event_at == 0);
                    if state == "running" && !never_began {
                        Lock::record_stop(ctx.conn, &key, StopCause::Interrupted)?;
                    }
                    for held in Claim::of_session(ctx.conn, &id)? {
                        Claim::release(ctx.conn, &held, &id)?;
                    }
                    if state == "running" && never_began {
                        let retried = hung.end_running(
                            ctx,
                            &key,
                            PassEvent::Hung,
                            Who::App,
                            StopCause::AppError,
                        )?;
                        if !retried {
                            Entry::del(ctx.conn, &key)?;
                            Hold::clear(ctx.conn, &key)?;
                        }
                    } else {
                        let (event, who) = if state == "running" {
                            (PassEvent::Done, Who::Session(&id))
                        } else {
                            (PassEvent::Drop, Who::App)
                        };
                        pass.advance(ctx, event, who)?;
                        Hold::clear(ctx.conn, &key)?;
                        let head = match pass.head_read(ctx)? {
                            Some(head) => head,
                            None => ctx.picture(&key)?.head_str().to_string(),
                        };
                        pass.ended_on(ctx, &head)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn reviewable(ctx: &Ctx, key: &str) -> bool {
        Self::reviewable_for(ctx, key, true)
    }

    pub fn reviewable_for(ctx: &Ctx, key: &str, include_mine: bool) -> bool {
        let Ok(pr) = PullRequest::load(ctx, key) else {
            return false;
        };
        pr.is_open()
            && ctx.picture(key).is_ok_and(|p| {
                if p.mine {
                    include_mine
                } else {
                    !p.flags.draft && !pr.is_held()
                }
            })
    }

    pub(crate) fn by_itself(ctx: &Ctx, state_dir: &StateDir, key: &str) -> bool {
        let author = ctx
            .picture(key)
            .map(|picture| picture.author)
            .unwrap_or_default();
        let mine = Start::queue_of(ctx, key) == start::MINE;
        PrAuto::of(ctx.conn, state_dir, key, &author, mine).on
    }

    pub(crate) fn drop_queued(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        ReviewPass::of(key).advance(ctx, PassEvent::Drop, Who::App)?;
        Entry::del(ctx.conn, key)?;
        Hold::clear(ctx.conn, key)
    }

    fn discover(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        close: &Close,
        include_mine: bool,
    ) -> Result<(), Failure> {
        let rules = Rules::read(state_dir);
        let open = PullRequest::free_keys(ctx)?;
        for key in ReviewPass::free_in(ctx, "queued")? {
            let asked = Entry::get(ctx.conn, &key)?.is_some_and(|entry| entry.asked.is_some());
            let retry = Entry::get(ctx.conn, &key)?.is_some_and(|entry| entry.retry);
            let wanted = Self::reviewable_for(ctx, &key, include_mine)
                && match Kind::of(ctx.conn, &key) {
                    Some((kind, due)) => ctx.picture(&key).is_ok_and(|picture| {
                        kind.wanted(state_dir, &rules, &picture).as_deref() == Some(due.as_str())
                    }),
                    None => asked || retry || Self::by_itself(ctx, state_dir, &key),
                };
            if !wanted {
                Self::drop_queued(ctx, &key)?;
            } else if let Some(mut entry) = Entry::get(ctx.conn, &key)? {
                entry.look(&ctx.picture(&key)?, ctx.now);
                entry.put(ctx.conn, &key)?;
            }
        }
        for (key, _) in keep::Keep::on(ctx.conn).notes(NOT_STARTED)? {
            if !Self::reviewable_for(ctx, &key, include_mine) {
                keep::Keep::on(ctx.conn).note_del(NOT_STARTED, &key)?;
            }
        }
        for key in open {
            if !Self::reviewable_for(ctx, &key, include_mine) {
                continue;
            }
            let pr = PullRequest::load(ctx, &key)?;
            let in_review = pr.is_in_review() && pr.kept().job.starts_with("review-");
            let picture = ctx.picture(&key)?;
            let free = picture.mine && !close.at_work(ctx, &key)?;
            let waiting = !picture.reviewed() && if picture.mine { free } else { pr.is_waiting() };
            let marked = free && Self::text_or_sources_changed(ctx, &key);
            if !in_review && !waiting && !marked {
                continue;
            }
            Self::queue_if_needed(ctx, state_dir, &rules, &key)?;
        }
        Ok(())
    }

    fn text_or_sources_changed(ctx: &Ctx, key: &str) -> bool {
        TicketPrint::marked(ctx.conn, key).is_some()
            || RefsChange::marked(ctx.conn, key).is_some()
            || TextPass::marked(ctx.conn, key).is_some()
    }

    pub(crate) fn out_of_date(
        ctx: &Ctx,
        key: &str,
        picture: Option<&prw_pr::picture::Picture>,
    ) -> bool {
        Self::text_or_sources_changed(ctx, key)
            || picture.is_some_and(|p| p.staged.unread || p.talk.debate_unread)
    }

    pub(crate) fn queue_if_needed(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        rules: &Rules,
        key: &str,
    ) -> Result<(), Failure> {
        if matches!(
            ReviewPass::of(key).state(ctx)?.as_deref(),
            Some("queued" | "running" | "paused" | "ending")
        ) {
            return Ok(());
        }
        if FirstLook::holds(ctx, key)? {
            return Ok(());
        }
        let picture = ctx.picture(key)?;
        if Stops::waits(ctx.conn, key, picture.head_str())? {
            return Ok(());
        }
        let out_of_date = Self::out_of_date(ctx, key, Some(&picture));
        let told = picture.told();
        let news = told.names();
        if !out_of_date
            && news.is_empty()
            && ReviewPass::of(key).ended_head(ctx)?.as_deref() == Some(picture.head_str())
        {
            return Ok(());
        }
        if !Self::by_itself(ctx, state_dir, key) {
            prw_pr::debate::Debate::of(key).forget(ctx.conn)?;
            return StagedUnread::clear(ctx.conn, key);
        }
        if let Some(why) = rules.too_big(picture.size) {
            return keep::Keep::on(ctx.conn).note_put(NOT_STARTED, key, &why);
        }
        keep::Keep::on(ctx.conn).note_del(NOT_STARTED, key)?;
        let pass = ReviewPass::of(key);
        pass.queue(ctx)?;
        if !news.is_empty() {
            pass.news_put(ctx, &told.since)?;
            log::action(&NewsLines(&told).queued(key));
        }
        Entry::seen(&picture, ctx.now).put(ctx.conn, key)
    }

    fn lacking(state_dir: &StateDir) {
        let rules = Rules::read(state_dir);
        let missing = (rules.on && rules.background)
            .then(|| {
                Providers::new(state_dir)
                    .used_clis()
                    .into_iter()
                    .find(|cli| cli.program().is_err())
            })
            .flatten();
        if let Some(cli) = missing {
            let mut error = Report::new(
                LACKING_SOURCE,
                "warning",
                &format!(
                    "Background reviews cannot start: {} is not installed",
                    cli.name()
                ),
            );
            error.fix_hint = Some(format!(
                "Install it: ⚙ Settings → Re-run setup → Check, Fix next to {}. Or turn Automatic review off.",
                cli.name()
            ));
            error.recovers = true;
            error.send(state_dir);
        } else {
            prw_errors::Record::recovered(state_dir, LACKING_SOURCE);
        }
    }
}

#[cfg(test)]
#[path = "tests/settle.rs"]
mod tests;
