use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_errors::Report;
use prw_pr::engine::{Ctx, StagedUnread};
use prw_pr::pr::Pr;
use prw_pr::readat::ReadAt;
use prw_pr::request::PullRequest;
use prw_sessions::{end::End, launch::Launcher};
use prw_settings::prauto::PrAuto;
use prw_store::check::Round;
use prw_store::decision::Decision;
use prw_store::door;
use prw_store::keep;
use prw_store::pass::{def as pass_def, Pass, PassEvent};
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::claim::Claim;
use crate::closes::Close;
use crate::firstlook::FirstLook;
use crate::holds::Hold;
use crate::hung::Hung;
use crate::lock::Lock;
use crate::lockbody::{Next, Stop, StopCause};
use crate::netcut::NetCut;
use crate::newslines::NewsLines;
use crate::oldguard::OldGuard;
use crate::parts::ReviewParts;
use crate::pass::{self, ReviewPass};
use crate::plan::PlanLimit;
use crate::queue::Entry;
use crate::refschange::RefsChange;
use crate::reported::Reported;
use crate::reviewrules::Rules;
use crate::rules::act::{ActRule, QueueBlocks, QueueSnap, QueueStep, ReviewableSnap};
use crate::screen::Screen;
use crate::short::Kind;
use crate::shortclear::Clear;
use crate::stops::Stops;
use crate::textpass::TextPass;
use crate::ticketmark::TicketMark;
use crate::ticketprint::TicketPrint;
use crate::view::View;

pub use crate::rules::act::NOT_STARTED;

pub struct Act;

const LACKING_SOURCE: &str = "background reviews";

impl Act {
    pub fn run(round: &mut Round, parts: &ReviewParts<'_>) {
        let (state_dir, offline) = (parts.state_dir, round.offline());
        let jira_me = round.jira_me;
        let jira_updated = round.jira_updated;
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
        let unread_urls: std::collections::HashSet<String> = round
            .repos
            .iter()
            .filter(|repo| {
                round
                    .failed
                    .iter()
                    .any(|one| one.repo == repo.name.as_str())
            })
            .map(|repo| {
                format!("https://{}/{}", repo.host_or_default(), repo.repo).to_ascii_lowercase()
            })
            .collect();
        let start = parts.start().with_unread(round.unread());
        let ctx = &mut Ctx::of(round);
        let hung = Hung::of(state_dir, parts.sessions, parts.programs);
        let close = parts.close();
        Self::lacking(state_dir);
        Reported::of(state_dir, parts.sessions).sweep(ctx.conn);
        let settled = close
            .run(ctx)
            .and_then(|()| {
                Self::settle(
                    ctx,
                    state_dir,
                    parts.sessions,
                    parts.programs,
                    parts.claude,
                    parts.notifier,
                )
            })
            .map(|()| {
                if let Some(host) = parts.host {
                    ReviewParts {
                        git: None,
                        ..parts.clone()
                    }
                    .session_words(host, &close)
                    .sweep(ctx);
                }
            });
        let tickets = TicketPrint::of(parts.board.clone().ok())
            .with_me(jira_me)
            .with_updated(jira_updated);
        Self::ran("tickets", tickets.watch(ctx));
        let refs = RefsChange::watch_with(
            ctx,
            state_dir,
            parts.git,
            parts.board.clone(),
            &known_tips,
            &unread_urls,
        );
        Self::ran("reference repos", refs);
        Self::ran("PR text", TextPass::watch(ctx));
        Self::ran("old notes", Clear::of(parts.host).run(ctx, state_dir));
        Self::ran("short passes", Kind::look(ctx, state_dir));
        let started = settled
            .and_then(|()| Self::discover(ctx, state_dir, &close, &hung, parts.include_mine))
            .and_then(|()| start.next(ctx))
            .and_then(|()| {
                if offline {
                    NetCut::run(ctx, &Screen::of(parts.sessions))
                } else {
                    Ok(())
                }
            });
        Self::ran("running and queued reviews", started);
        Self::ran("review list", View::write(ctx, state_dir, &close));
    }

    fn ran(part: &str, done: Result<(), Failure>) {
        if let Err(why) = done {
            log::action(&format!("review: {part}: {}", why.line));
        }
    }

    pub fn one(
        ctx: &mut Ctx,
        parts: &ReviewParts<'_>,
        key: &str,
        resuming: bool,
    ) -> Result<(), Failure> {
        if ReviewPass::of(key).state(ctx)?.as_deref() != Some("queued") {
            return Ok(());
        }
        let state_dir = ctx.state_dir;
        let start = ReviewParts {
            state_dir,
            ..parts.clone()
        }
        .start();
        start.start_one(ctx, key, resuming);
        View::write(ctx, state_dir, &start.close())
    }

    pub fn sweep_old_guard(round: &mut Round, host: Option<&dyn GitHost>) {
        if let Some(host) = host {
            OldGuard::of(host).sweep(round);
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
    ) -> Result<(), Failure> {
        End::of(state_dir, sessions, programs)
            .reap(ctx.conn)
            .or_log("reap review sessions");
        let hung = Hung::of(state_dir, sessions, programs);
        let launcher = Launcher::of(state_dir, sessions, programs, claude, notifier);
        PlanLimit::run(ctx, state_dir, &Screen::of(sessions), &hung, &launcher)?;
        hung.run(ctx)?;
        let rules = Rules::read(state_dir);
        for state in ["running", "paused"] {
            for key in ReviewPass::free_in(ctx, state)? {
                let pass = ReviewPass::of(&key);
                let id = pass.session(ctx)?.unwrap_or_default();
                let session = match Hung::read_session(ctx, &id) {
                    Ok(session) => session,
                    Err(why) => {
                        log::action(&format!(
                            "{key}: its review session could not be read: {}",
                            why.line
                        ));
                        continue;
                    }
                };
                let live = session
                    .as_ref()
                    .is_some_and(|session| session.state != "ended");
                if !live {
                    let wanted = state == "running"
                        || match Self::reviewable_read(ctx, &key, true) {
                            Ok(wanted) => wanted,
                            Err(_) => continue,
                        };
                    if state == "paused" && wanted && pass.paused_by_you(ctx)? {
                        continue;
                    }
                    let never_began = session
                        .as_ref()
                        .is_some_and(|session| session.event_at == 0);
                    for held in Claim::of_session(ctx.conn, &id)? {
                        Claim::release(ctx.conn, &held, &id)?;
                    }
                    if wanted {
                        let lost_in_pause = pass.lost_while_you_paused(ctx, session.as_ref())?;
                        if lost_in_pause {
                            Stops::allow_one_more_try(ctx.conn, &key)?;
                        }
                        let cause = ActRule::dead_session_cause(never_began);
                        let retried =
                            hung.end_running(ctx, &key, PassEvent::Hung, Who::App, cause)?;
                        if !retried {
                            Entry::del(ctx.conn, &key)?;
                            Hold::clear(ctx.conn, &key)?;
                        } else if state == "paused" || lost_in_pause {
                            if let Some(mut entry) = Entry::get(ctx.conn, &key)? {
                                entry.placed = Some(0);
                                entry.put(ctx.conn, &key)?;
                            }
                        }
                    } else {
                        Self::set_aside(ctx, &rules, &key)?;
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
        Self::reviewable_read(ctx, key, include_mine).unwrap_or(false)
    }

    pub(crate) fn pr_reads(ctx: &Ctx, key: &str) -> bool {
        Self::reviewable_read(ctx, key, true).is_ok()
    }

    pub(crate) fn reviewable_read(
        ctx: &Ctx,
        key: &str,
        include_mine: bool,
    ) -> Result<bool, Failure> {
        let Some(pr) = PullRequest::read(ctx, key)?.filter(PullRequest::is_open) else {
            return Ok(false);
        };
        let picture = ctx.shared_picture(key)?;
        Ok(ActRule::reviewable_for(
            &ReviewableSnap {
                is_open: true,
                mine: picture.mine,
                draft: picture.flags.draft,
            },
            pr.is_held(),
            include_mine,
        ))
    }

    fn queued_wanted(
        ctx: &Ctx,
        state_dir: &StateDir,
        rules: &Rules,
        key: &str,
        include_mine: bool,
        by_hand: bool,
    ) -> Result<bool, Failure> {
        if !Self::reviewable_read(ctx, key, include_mine)? {
            return Ok(false);
        }
        if let Some((kind, due)) = Kind::of(ctx.conn, key) {
            let picture = ctx.shared_picture(key)?;
            return Ok(kind.wanted(ctx.conn, state_dir, rules, &picture) == Some(due));
        }
        Ok(by_hand || Self::by_itself(ctx, key))
    }

    pub(crate) fn by_itself(ctx: &Ctx, key: &str) -> bool {
        let (author, mine) = ctx
            .shared_picture(key)
            .map(|picture| (picture.author.clone(), picture.mine))
            .unwrap_or_default();
        PrAuto::of(ctx.conn, &ctx.settings, key, &author, mine).on
    }

    pub(crate) fn drop_queued(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        if let Some((kind, _)) = Kind::read(ctx.conn, key)? {
            kind.take_back_done(ctx.conn, key)?;
        }
        ReviewPass::of(key).advance(ctx, PassEvent::Drop, Who::App)?;
        Entry::del(ctx.conn, key)?;
        prw_store::keep::Keep::on(ctx.conn)
            .note_del(crate::start::REVIEW_GATE, key)
            .or_log("clear review gate");
        if let Some(pr) = PullRequest::read(ctx, key)?.filter(PullRequest::is_waiting_for_gate) {
            if pr.gate(ctx)?.and_then(|gate| gate.resume_state()) == Some(Pr::InReview) {
                pr.enter(ctx, Pr::InReview, Who::App, "review queue dropped")?;
            }
        }
        Hold::clear(ctx.conn, key)
    }

    fn set_aside(ctx: &mut Ctx, rules: &Rules, key: &str) -> Result<(), Failure> {
        let stop = Self::set_aside_by_its_pr(ctx, rules, key)?;
        Self::drop_queued(ctx, key)?;
        if let Some(stop) = stop {
            Lock::record_stop(ctx.conn, key, stop)?;
        }
        Ok(())
    }

    fn set_aside_by_its_pr(
        ctx: &mut Ctx,
        rules: &Rules,
        key: &str,
    ) -> Result<Option<Stop>, Failure> {
        if Kind::read(ctx.conn, key)?.is_some() {
            return Ok(None);
        }
        let Some(pr) = PullRequest::read(ctx, key)? else {
            return Ok(None);
        };
        if !pr.is_open() {
            return Ok(Some(Stop {
                cause: StopCause::PrOver,
                next: Next::AfterAPush,
            }));
        }
        if Self::reviewable_read(ctx, key, true)? {
            return Ok(None);
        }
        if !rules.background || ctx.shared_picture(key)?.reviewed() {
            return Ok(None);
        }
        let step = Self::queue_step(ctx, rules, key, None)?;
        let goes_on = matches!(step, Some((_, QueueStep::Queue)));
        Ok(goes_on.then_some(Stop {
            cause: StopCause::Unknown,
            next: Next::WhenPrIsReady,
        }))
    }

    fn end_running_of_ended_prs(ctx: &mut Ctx, hung: &Hung) -> Result<(), Failure> {
        for key in ReviewPass::free_in(ctx, "running")? {
            let pr = match PullRequest::read(ctx, &key) {
                Ok(Some(pr)) if !pr.is_open() => pr,
                Ok(_) => continue,
                Err(why) => {
                    log::action(&format!(
                        "{key}: its running review goes on, because its PR could not be read: {}",
                        why.line
                    ));
                    continue;
                }
            };
            match hung.end_with_pr(ctx, &key) {
                Ok(()) => log::action(&format!(
                    "{key}: its review ended, because its PR is {}",
                    pr.id()
                )),
                Err(why) => log::action(&format!(
                    "{key}: its running review could not end its session: {}",
                    why.line
                )),
            }
        }
        Ok(())
    }

    fn drop_paused(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        rules: &Rules,
        hung: &Hung,
        key: &str,
    ) -> Result<(), Failure> {
        let Err(why) = hung.end_session(ctx, key) else {
            return Self::set_aside(ctx, rules, key);
        };
        let (running, settings) = (pass_def(Pass::Running), Settings::of(state_dir));
        let since = Self::unwanted_since(ctx, key)?;
        if since.is_some_and(|since| Hung::twice_late(&running, since, ctx.now, &settings)) {
            Self::set_aside(ctx, rules, key)?;
            hung.report_unread(key, "its paused review was taken off the list", &why);
        } else {
            log::action(&format!(
                "{key}: its paused review could not end its session: {}",
                why.line
            ));
        }
        Ok(())
    }

    fn unwanted_since(ctx: &Ctx, key: &str) -> Result<Option<i64>, Failure> {
        let paused = door::Kept::read(ctx.conn, pass::PASS, key)?.map(|kept| kept.since);
        let left = PullRequest::read(ctx, key)?
            .filter(|pr| !pr.is_open() || matches!(pr.state(), Pr::Held | Pr::Draft))
            .map(|pr| pr.kept().since);
        Ok(paused.max(left))
    }

    pub(crate) fn discover(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        close: &Close,
        hung: &Hung,
        include_mine: bool,
    ) -> Result<(), Failure> {
        let rules = Rules::read(state_dir);
        let open = PullRequest::free_keys(ctx)?;
        Self::end_running_of_ended_prs(ctx, hung)?;
        for key in ReviewPass::free_in(ctx, "paused")? {
            match Self::reviewable_read(ctx, &key, include_mine) {
                Ok(true) => {}
                Ok(false) => Self::drop_paused(ctx, state_dir, &rules, hung, &key)?,
                Err(why) => log::action(&format!(
                    "{key}: its paused review waits, because its PR could not be read: {}",
                    why.line
                )),
            }
        }
        for key in ReviewPass::free_in(ctx, "queued")? {
            let entry = Entry::get(ctx.conn, &key)?;
            let by_hand = entry
                .as_ref()
                .is_some_and(|entry| entry.asked.is_some() || entry.retry);
            match Self::queued_wanted(ctx, state_dir, &rules, &key, include_mine, by_hand) {
                Ok(true) => {
                    if let Some(mut entry) = entry {
                        entry.look(&ctx.picture(&key)?, ctx.now);
                        entry.put(ctx.conn, &key)?;
                    }
                }
                Ok(false) => Self::set_aside(ctx, &rules, &key)?,
                Err(why) => log::action(&format!(
                    "{key}: its queued review waits, because its PR could not be read: {}",
                    why.line
                )),
            }
        }
        for (key, _) in keep::Keep::on(ctx.conn).notes(NOT_STARTED)? {
            if matches!(Self::reviewable_read(ctx, &key, include_mine), Ok(false)) {
                keep::Keep::on(ctx.conn).note_del(NOT_STARTED, &key)?;
            }
        }
        let paused = ReviewPass::keys_in(ctx, "paused")?;
        for key in open {
            if !Self::reviewable_for(ctx, &key, include_mine) {
                continue;
            }
            let pr = PullRequest::load(ctx, &key)?;
            let in_review = pr.is_in_review() && pr.kept().job.starts_with("review-");
            let picture = ctx.picture(&key)?;
            let at_work = picture
                .mine
                .then(|| close.at_work(ctx, &key, &paused))
                .transpose();
            let free = match at_work {
                Ok(at_work) => at_work == Some(false),
                Err(why) => {
                    log::action(&format!(
                        "{key}: not looked at for a review: its sessions could not be read: {}",
                        why.line
                    ));
                    continue;
                }
            };
            let waiting = !picture.reviewed() && if picture.mine { free } else { pr.is_waiting() };
            let marked = free && Self::text_or_sources_changed(ctx, &key)?;
            if !in_review && !waiting && !marked {
                continue;
            }
            Self::queue_if_needed(ctx, &rules, &key)?;
        }
        Ok(())
    }

    fn text_or_sources_changed(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(TicketMark::stands(ctx.conn, key)?
            || RefsChange::marked(ctx.conn, key)?.is_some()
            || TextPass::marked(ctx.conn, key)?)
    }

    pub(crate) fn out_of_date(
        ctx: &Ctx,
        key: &str,
        picture: Option<&prw_pr::picture::Picture>,
    ) -> Result<bool, Failure> {
        Ok(ActRule::out_of_date(
            Self::text_or_sources_changed(ctx, key)?,
            picture.is_some_and(|p| p.staged.unread),
            picture.is_some_and(|p| p.talk.debate_unread),
        ))
    }

    pub(crate) fn queue_if_needed(ctx: &mut Ctx, rules: &Rules, key: &str) -> Result<(), Failure> {
        let pass_state = ReviewPass::of(key).state(ctx)?;
        let Some((decision, step)) = Self::queue_step(ctx, rules, key, pass_state)? else {
            return Ok(());
        };
        match step {
            QueueStep::Skip => return Ok(()),
            QueueStep::ForgetAndClear => {
                prw_pr::debate::Debate::of(key).forget(ctx.conn)?;
                return StagedUnread::clear(ctx.conn, key);
            }
            QueueStep::TooBig => {
                return Shell {
                    reg: ctx.reg,
                    now: ctx.now,
                }
                .apply_changes(ctx.conn, &decision.changes)
                .map(|_| ())
                .map_err(ShellError::into_failure);
            }
            QueueStep::Queue => {}
        }
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        let picture = ctx.shared_picture(key)?;
        let told = picture.told();
        let pass = ReviewPass::of(key);
        pass.queue(ctx)?;
        if !told.names().is_empty() {
            pass.news_put(ctx, &told.since)?;
            log::action(&NewsLines(&told).queued(key));
        }
        Entry::seen(&picture, ctx.now).put(ctx.conn, key)
    }

    fn queue_step(
        ctx: &mut Ctx,
        rules: &Rules,
        key: &str,
        pass_state: Option<String>,
    ) -> Result<Option<(Decision<()>, QueueStep)>, Failure> {
        let first_look_holds = FirstLook::holds(ctx, key)?;
        let picture = ctx.shared_picture(key)?;
        let snap = QueueSnap {
            pass_state,
            blocks: QueueBlocks {
                first_look_holds,
                stops_waits: Stops::waits(ctx.conn, key, picture.head_str())?,
            },
            out_of_date: Self::out_of_date(ctx, key, Some(&picture))?,
            has_news: !picture.told().names().is_empty(),
            ended_head: ReviewPass::of(key).ended_head(ctx)?,
            by_itself: Self::by_itself(ctx, key),
            too_big: rules.too_big(picture.size),
        };
        Ok(ReadAt::of(picture.head.clone(), 0, snap)
            .map(|read| ActRule::decide_queue_if_needed(&read, key)))
    }

    fn without_reviews(settings: &Settings) -> &'static str {
        match (settings.auto_review(), settings.rules_that_start().is_empty()) {
            (_, true) => "Or turn Auto review off.",
            (true, false) => "Or turn Auto review off and change the rules that start reviews: Settings › Repos & rules.",
            (false, false) => "Or change the rules that start reviews: Settings › Repos & rules.",
        }
    }

    fn lacking(state_dir: &StateDir) {
        let net = Providers::new(state_dir);
        let missing = net
            .background_wanted()
            .then(|| {
                net.used_clis()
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
                "Install {}, then sign in at Settings › AI provider. {}",
                cli.name(),
                Self::without_reviews(&Settings::of(state_dir))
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
