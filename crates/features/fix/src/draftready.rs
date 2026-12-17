use prw_cards::Card;
use prw_core::config::Settings;
use prw_core::log;
use prw_core::session::Kind;
use prw_errors::{Record as Errors, Report};
use prw_pr::engine::{AppReady, Ctx, APP_DRAFT, APP_READY};
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::launch::Launcher;
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::keep::Keep;
use prw_store::story::Story;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::fixes::Fixes;
use crate::message::Open;
use crate::press::Press;

pub(crate) struct DraftReady;

enum Word {
    Told,
    Waits,
    Broke(String),
    NoSession(String),
}

impl DraftReady {
    pub(crate) fn run(ctx: &mut Ctx, fixes: Fixes) -> Result<(), Failure> {
        let marked = Self::keys(ctx, APP_DRAFT)?;
        if !marked.is_empty() {
            for card in Card::all_in(ctx.conn, ctx.reg, ctx.state_dir)? {
                let free = marked.contains(&card.key) && !ctx.reg.is_running(&card.key);
                if free && Self::due(&card) {
                    Self::one(ctx, fixes, &card);
                }
            }
        }
        Self::words(ctx, fixes)
    }

    fn keys(ctx: &Ctx, kind: &str) -> Result<Vec<String>, Failure> {
        Ok(Keep::on(ctx.conn)
            .notes(kind)?
            .into_iter()
            .map(|(key, _)| key)
            .collect())
    }

    fn words(ctx: &mut Ctx, fixes: Fixes) -> Result<(), Failure> {
        for key in Self::keys(ctx, APP_READY)? {
            let source = format!("ready-word:{key}");
            let open = PullRequest::is_open_at(ctx, &key);
            let pic = ctx
                .picture(&key)
                .ok()
                .filter(|pic| open && !pic.flags.draft);
            let Some(pic) = pic else {
                AppReady::clear(ctx.conn, &key)?;
                Errors::recovered(fixes.state_dir, &source);
                continue;
            };
            match Self::unsent(ctx, fixes, &key, &pic) {
                Word::Told => {
                    AppReady::clear(ctx.conn, &key)?;
                    Errors::recovered(fixes.state_dir, &source);
                }
                Word::Waits => {}
                Word::Broke(why) => {
                    log::action(&why);
                    let mut error = Report::new(&source, "warning", &why);
                    error.fix_hint = Some("The next check tries again.".into());
                    error.recovers = true;
                    error.send(fixes.state_dir);
                }
                Word::NoSession(why) => {
                    AppReady::clear(ctx.conn, &key)?;
                    log::action(&why);
                    let mut error = Report::new(&source, "warning", &why);
                    error.fix_hint =
                        Some("Tell the ticket's session to post the status comment.".into());
                    error.send(fixes.state_dir);
                }
            }
        }
        Ok(())
    }

    fn due(card: &Card) -> bool {
        card.pic.by_app() && card.pic.flags.draft && card.state.is_waiting() && card.nothing_left()
    }

    fn one(ctx: &mut Ctx, fixes: Fixes, card: &Card) {
        let Ok(pr) = card.key.parse::<PrKey>() else {
            return;
        };
        let Some(repo) = pr
            .repo_name()
            .and_then(|name| Settings::of(fixes.state_dir).repo(&name))
        else {
            return;
        };
        let source = format!("ready:{}", card.key);
        let (done, said) = Press::ready(ctx, fixes, &repo, &pr, &card.key);
        if !done {
            log::action(&said);
            let mut error = Report::new(&source, "warning", &said);
            error.fix_hint = Some("The next check tries again.".into());
            error.recovers = true;
            error.send(fixes.state_dir);
            return;
        }
        Errors::recovered(fixes.state_dir, &source);
    }

    fn unsent(ctx: &Ctx, fixes: Fixes, key: &str, pic: &Picture) -> Word {
        let text = format!(
            "PR Watch: {key} is ready for review on GitHub. Post the story's status comment now (\"The status comment\")."
        );
        if let Some(session) = Open::answers_to(ctx, key, pic, Some(fixes.git)).and_then(|id| {
            let id = id.parse().ok()?;
            Record::get(ctx.conn, &id).ok().flatten()
        }) {
            return match Sender::new(fixes.state_dir, fixes.sessions).send(&session, &text) {
                Ok(Sent::Typed) => Word::Told,
                Ok(Sent::NotNow(_)) => Word::Waits,
                Err(why) => Word::Broke(format!("{key}: the ready word was not sent: {why}")),
            };
        }
        if let Some(session) = Self::ended_session(ctx, key, pic) {
            return match Launcher::resume_only(
                fixes.state_dir,
                fixes.sessions,
                fixes.programs,
                fixes.jira,
                &session.id,
                &text,
            ) {
                Ok(()) => Word::Told,
                Err(why) => Word::Broke(format!("{key}: the ready word was not sent: {why}")),
            };
        }
        Word::NoSession(format!(
            "{key}: no session heard that the PR is ready, so no status comment is owed to the story"
        ))
    }

    fn ended_session(ctx: &Ctx, key: &str, pic: &Picture) -> Option<Record> {
        let own = pic.ticket.as_ref()?;
        let story = Story::of(ctx.conn, own).key;
        let repo = key.parse::<PrKey>().ok().and_then(|pr| pr.repo_name());
        Record::all(ctx.conn).ok()?.into_iter().find(|session| {
            session.state == "ended"
                && (session.kind.on_ticket() || session.kind == Kind::Chat)
                && session
                    .key
                    .ticket()
                    .is_some_and(|ticket| ticket == own || ticket == &story)
                && session
                    .key
                    .part_repo()
                    .is_none_or(|part| repo.as_ref() == Some(part))
        })
    }
}

#[cfg(test)]
#[path = "tests/draftready.rs"]
mod tests;
