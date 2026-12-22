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
use prw_sessions::sessionkey::SessionKey;
use prw_store::keep::Keep;
use prw_store::story::Story;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;

use crate::fixes::Fixes;
use crate::message::Open;
use crate::press::Press;

pub(crate) struct DraftReady;

enum Word {
    Told,
    NotReady,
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
            let word = Self::word(ctx, fixes, &key).unwrap_or_else(|why| {
                Word::Broke(format!("{key}: the ready word was not sent: {}", why.line))
            });
            match word {
                Word::Told | Word::NotReady => {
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
                    Errors::recovered(fixes.state_dir, &source);
                    log::action(&why);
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

    fn word(ctx: &Ctx, fixes: Fixes, key: &str) -> Result<Word, Failure> {
        if !PullRequest::read(ctx, key)?.is_some_and(|pr| pr.is_open()) {
            return Ok(Word::NotReady);
        }
        let pic = ctx.picture(key)?;
        if pic.flags.draft {
            return Ok(Word::NotReady);
        }
        Self::unsent(ctx, fixes, key, &pic)
    }

    fn unsent(ctx: &Ctx, fixes: Fixes, key: &str, pic: &Picture) -> Result<Word, Failure> {
        let text = format!(
            "PR Watch: {key} is ready for review on GitHub. PR Watch keeps the story's status comment: give its Summary, Differs from the ticket and Not changed now (\"The status comment\")."
        );
        let answers = Open::answers_to(ctx, key, pic, Some(fixes.git))?
            .and_then(|id| id.parse().ok())
            .map(|id| Record::get(ctx.conn, &id))
            .transpose()
            .map_err(usage)?
            .flatten();
        if let Some(session) = answers {
            return match Sender::new(fixes.state_dir, fixes.sessions).send(&session, &text) {
                Ok(Sent::Typed) => Ok(Word::Told),
                Ok(Sent::NotNow(_)) => Ok(Word::Waits),
                Err(why) => Err(usage(why)),
            };
        }
        if let Some(session) = Self::ended_session(ctx, key, pic)? {
            return Launcher::resume_only(
                fixes.state_dir,
                fixes.sessions,
                fixes.programs,
                &session.id,
                &text,
            )
            .map(|_| Word::Told)
            .map_err(usage);
        }
        Ok(Word::NoSession(format!(
            "{key}: no session heard that the PR is ready; PR Watch posts the story's status comment itself"
        )))
    }

    fn ended_session(ctx: &Ctx, key: &str, pic: &Picture) -> Result<Option<Record>, Failure> {
        let Some(own) = pic.ticket.as_ref() else {
            return Ok(None);
        };
        let story = Story::of(ctx.conn, own).key;
        let repo = key.parse::<PrKey>().ok().and_then(|pr| pr.repo_name());
        let fits = |kind: Kind| kind.on_ticket() || kind == Kind::Chat;
        let of_pr = |on: &SessionKey| {
            on.ticket()
                .is_some_and(|ticket| ticket == own || ticket == &story)
                && on
                    .part_repo()
                    .is_none_or(|part| repo.as_ref() == Some(part))
        };
        let ended = Record::all_that(
            ctx.conn,
            |session| session.state == "ended" && fits(session.kind) && of_pr(&session.key),
            |row| row.kind.is_none_or(fits) && row.key.as_ref().is_some_and(of_pr),
        )
        .map_err(usage)?;
        Ok(ended.into_iter().next())
    }
}

#[cfg(test)]
#[path = "tests/draftready.rs"]
mod tests;
