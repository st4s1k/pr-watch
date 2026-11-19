//! What the app does to review passes after each check: ends the passes whose session is gone, queues the PRs that need
//! a pass and drops the ones that do not, gives each free worker its next pass, and writes what the cards say.

use prw_core::check::Round;
use prw_core::pass::PassEvent;
use prw_core::prkey::PrKey;
use prw_core::session::env;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{keep, log};
use prw_errors::Report;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_sessions::{end::End, record::Record};

use crate::claim::Claim;
use crate::closes::Close;
use crate::firstlook::FirstLook;
use crate::holds::Hold;
use crate::hung::Hung;
use crate::level::Level;
use crate::netcut::NetCut;
use crate::newslines::NewsLines;
use crate::pass::ReviewPass;
use crate::plan::PlanLimit;
use crate::queue::Entry;
use crate::refschange::RefsChange;
use crate::rules::Rules;
use crate::session::SessionWords;
use crate::short::Kind;
use crate::shortclear::Clear;
use crate::start;
use crate::start::Start;
use crate::textpass::TextPass;
use crate::ticketprint::TicketPrint;
use crate::view::View;

/// The note of why a PR gets no pass by itself (its size).
pub const NOT_STARTED: &str = "notstarted";

/// What the app does to review passes after each check.
pub struct Act;

const LACKING_SOURCE: &str = "background reviews";

impl Act {
    /// A check that could not reach GitHub pauses the passes its network drop cut off.
    pub(crate) fn run(round: &mut Round) {
        let (state_dir, offline) = (round.state_dir, round.offline());
        let ctx = &mut Ctx::of(round);
        Self::lacking(state_dir);
        SessionWords::sweep(ctx, state_dir);
        let done = Close::run(ctx, state_dir)
            .and_then(|()| Self::settle(ctx, state_dir))
            .and_then(|()| TicketPrint::watch(ctx, state_dir))
            .and_then(|()| RefsChange::watch(ctx, state_dir))
            .and_then(|()| TextPass::watch(ctx))
            .and_then(|()| Clear::run(ctx, state_dir))
            .and_then(|()| Kind::look(ctx, state_dir))
            .and_then(|()| Self::discover(ctx, state_dir))
            .and_then(|()| Start::next(ctx, state_dir))
            .and_then(|()| {
                if offline {
                    NetCut::run(ctx, state_dir)
                } else {
                    Ok(())
                }
            })
            .and_then(|()| View::write(ctx, state_dir));
        if let Err(why) = done {
            log::action(&format!("review: {}", why.line));
        }
    }

    /// While GitHub or Claude cannot be reached, nothing is checked; the passes the drop cut off are paused.
    pub fn offline(ctx: &mut Ctx, state_dir: &StateDir) {
        let done = NetCut::run(ctx, state_dir).and_then(|()| View::write(ctx, state_dir));
        if let Err(why) = done {
            log::action(&format!("review: {}", why.line));
        }
    }

    /// How many passes wait in line to start.
    pub fn queued(ctx: &Ctx) -> usize {
        ReviewPass::keys_in(ctx, "queued").map_or(0, |keys| keys.len())
    }

    /// A pass whose session ended is over; it does not start again by itself for that head.
    fn settle(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let _ = End::of(state_dir).reap(ctx.conn);
        PlanLimit::run(ctx, state_dir)?;
        Hung::run(ctx, state_dir)?;
        for state in ["running", "paused"] {
            for key in ReviewPass::keys_in(ctx, state)? {
                let pass = ReviewPass::of(&key);
                let id = pass.session(ctx)?.unwrap_or_default();
                let live = Record::get(ctx.conn, &id)
                    .ok()
                    .flatten()
                    .is_some_and(|session| session.state != "ended");
                if !live {
                    for held in Claim::of_session(ctx.conn, &id)? {
                        Claim::release(ctx.conn, &held, &id)?;
                    }
                    let (event, who) = if state == "running" {
                        (PassEvent::Done, Who::Session(&id))
                    } else {
                        (PassEvent::Drop, Who::App)
                    };
                    pass.advance(ctx, event, who)?;
                    Hold::clear(ctx.conn, &key)?;
                    let head = match pass.head_read(ctx)? {
                        Some(head) => head,
                        None => ctx.picture(&key)?.head,
                    };
                    pass.ended_on(ctx, &head)?;
                }
            }
        }
        Ok(())
    }

    /// Whether the PR is still one to review: open, and not a draft or one you moved to Quiet by hand (yours too: its
    /// review is private, and yours is never moved by hand).
    pub fn reviewable(ctx: &Ctx, key: &str) -> bool {
        let Ok(pr) = PullRequest::load(ctx, key) else {
            return false;
        };
        pr.is_open()
            && ctx
                .picture(key)
                .is_ok_and(|p| p.mine || (!p.draft && !pr.is_held()))
    }

    /// Whether Automatic review takes the PR by itself: your own PR follows Private review; another person's, the level
    /// that wins for it (the repo's switch off counts as Only when you ask), which must be Full review or Comments only.
    pub(crate) fn by_itself(ctx: &Ctx, state_dir: &StateDir, rules: &Rules, key: &str) -> bool {
        let repo = PrKey::repo_of(key).unwrap_or(key);
        if Start::queue_of(ctx, key) == start::MINE {
            return rules.private_on(state_dir, repo);
        }
        let author = ctx
            .picture(key)
            .map(|picture| picture.author)
            .unwrap_or_default();
        rules.on
            && matches!(
                Level::for_auto(state_dir, repo, &author),
                "full" | "comments"
            )
    }

    fn discover(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let rules = Rules::read(state_dir);
        let open = PullRequest::open_keys(ctx)?;
        for key in ReviewPass::keys_in(ctx, "queued")? {
            let asked = Entry::get(ctx.conn, &key)?.is_some_and(|entry| entry.asked.is_some());
            let retry = Entry::get(ctx.conn, &key)?.is_some_and(|entry| entry.retry);
            let wanted = Self::reviewable(ctx, &key)
                && match Kind::of(ctx.conn, &key) {
                    Some((kind, due)) => ctx.picture(&key).is_ok_and(|picture| {
                        kind.wanted(state_dir, &rules, &picture).as_deref() == Some(due.as_str())
                    }),
                    None => asked || retry || Self::by_itself(ctx, state_dir, &rules, &key),
                };
            if !wanted {
                ReviewPass::of(&key).advance(ctx, PassEvent::Drop, Who::App)?;
                Entry::del(ctx.conn, &key)?;
                Hold::clear(ctx.conn, &key)?;
            } else if let Some(mut entry) = Entry::get(ctx.conn, &key)? {
                entry.look(&ctx.picture(&key)?, ctx.now);
                entry.put(ctx.conn, &key)?;
            }
        }
        for (key, _) in keep::Keep::on(ctx.conn).notes(NOT_STARTED)? {
            if !Self::reviewable(ctx, &key) {
                keep::Keep::on(ctx.conn).note_del(NOT_STARTED, &key)?;
            }
        }
        for key in open {
            if !Self::reviewable(ctx, &key) {
                continue;
            }
            let pr = PullRequest::load(ctx, &key)?;
            let in_review = pr.is_in_review() && pr.kept().job.starts_with("review-");
            let picture = ctx.picture(&key)?;
            // another's PR waits on GitHub; yours, whatever it does now (while no session works on it), has a private
            // review of each head it never met
            let waiting = !picture.reviewed()
                && if picture.mine {
                    Start::holder(ctx, &key)?.is_none()
                } else {
                    pr.waits_for_github()
                };
            // yours, in any state, also has one for a change of its ticket, its references or its title or description
            let marked = picture.mine
                && Start::holder(ctx, &key)?.is_none()
                && Self::text_or_sources_changed(ctx, &key);
            if !in_review && !waiting && !marked {
                continue;
            }
            Self::queue_if_needed(ctx, state_dir, &rules, &key)?;
        }
        Ok(())
    }

    /// A mark is set: the ticket, a reference file or the title or description changed since the last pass.
    fn text_or_sources_changed(ctx: &Ctx, key: &str) -> bool {
        TicketPrint::marked(ctx.conn, key).is_some()
            || RefsChange::marked(ctx.conn, key).is_some()
            || TextPass::marked(ctx.conn, key).is_some()
    }

    /// A PR with a head not reviewed gets a pass by itself, if Auto review is on for its repo and it is not over the size
    /// limit; one that was stopped or ended on this head waits for a new head, for news (a reply, a review or a resolved
    /// thread after the last pass began: one pass, then the next news) or for a change of its ticket, references or text.
    fn queue_if_needed(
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
        let out_of_date = Self::text_or_sources_changed(ctx, key)
            || picture.staged_unread
            || picture.debate_unread;
        let told = picture.told();
        let news = told.names();
        if !out_of_date
            && news.is_empty()
            && ReviewPass::of(key).ended_head(ctx)?.as_deref() == Some(picture.head.as_str())
        {
            return Ok(());
        }
        if !Self::by_itself(ctx, state_dir, rules, key) {
            // no review will read the staged fixes or the answers: they go on
            prw_pr::debate::Debate::of(key).forget(ctx.conn)?;
            return keep::Keep::on(ctx.conn).note_del(prw_pr::engine::STAGED_UNREAD, key);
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

    /// While Automatic review and background sessions are on, a Claude Code that is not installed is in Errors at each
    /// check (a pass cannot start without it); the record closes once it is there or the sessions are off.
    fn lacking(state_dir: &StateDir) {
        let rules = Rules::read(state_dir);
        if rules.on && rules.background && env::claude().is_err() {
            let mut error = Report::new(
                LACKING_SOURCE,
                "warning",
                "Background reviews cannot start: Claude Code is not installed",
            );
            error.fix_hint = Some(
            "Install it: ⚙ Settings → Re-run setup → Check, Fix next to Claude Code. Or turn Automatic review off."
                .into(),
        );
            error.recovers = true;
            error.send(state_dir);
        } else {
            prw_errors::Record::recovered(state_dir, LACKING_SOURCE);
        }
    }
}
