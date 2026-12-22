use prw_core::log::{self, OrLog};
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::fact::Fact;
use prw_pr::met::Met;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_pr::waits::{Held, Mark};
use prw_store::chat::Chat;
use prw_store::claimed::{Claims, StoryPlace};
use prw_types::binary::Binary;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

pub struct Said<'a> {
    pub who: &'a str,
    pub what: &'a str,
    pub link: &'a str,
}

pub struct Waits;

impl Waits {
    fn place(ctx: &Ctx, key: &str, story: bool) -> Result<String, Failure> {
        if !story {
            return Ok(key.to_string());
        }
        let Some(ticket) = ctx.picture(key)?.ticket else {
            return Err(refused(format!(
                "{key} has no ticket: a mark on its story has nowhere to go"
            )));
        };
        match Claims(ctx.conn).story_place(&ticket)? {
            StoryPlace::Story(story) => Ok(story.to_string()),
            StoryPlace::Own => Ok(ticket.to_string()),
            StoryPlace::Unknown => Err(refused(format!(
                "{key}: Jira has not said yet which story {ticket} is on, so its other PRs would stay free. Try again after the next check, or wait on this PR alone, without --story"
            ))),
        }
    }

    fn other(repo: &str, word: &str) -> Result<String, Failure> {
        if word.contains('#') {
            word.parse::<PrKey>()?;
            return Ok(word.to_string());
        }
        Ok(PrKey::said(repo, word)?.to_string())
    }

    pub fn set(ctx: &mut Ctx, key: &str, said: &Said<'_>, story: bool) -> Result<String, Failure> {
        let at = Self::place(ctx, key, story)?;
        let mark = Mark {
            who: said.who.into(),
            what: said.what.into(),
            link: said.link.into(),
            by: prw_errors::Report::caller(),
            at: clock::stamp(ctx.now),
        };
        mark.put(ctx.conn, &at)?;
        Self::post_to_chat(ctx, key, &at, &mark, story);
        log::action(&format!("{key}: waits for {}: {}", mark.who, mark.what));
        Ok(if story {
            format!(
                "{at} waits for {}: Merge holds its PRs until you clear it\n",
                mark.who
            )
        } else {
            format!(
                "{key} and the PRs on it wait for {}: Merge holds them until you clear it\n",
                mark.who
            )
        })
    }

    fn post_to_chat(ctx: &mut Ctx, key: &str, at: &str, mark: &Mark, story: bool) {
        let targets: Vec<Picture> = if story {
            let open = at
                .parse::<prw_types::TicketKey>()
                .ok()
                .and_then(|story_key| Mark::story_open_prs(ctx.conn, &story_key).ok())
                .unwrap_or_default();
            if open.is_empty() {
                ctx.picture(key).ok().into_iter().collect()
            } else {
                open
            }
        } else {
            ctx.picture(key).ok().into_iter().collect()
        };
        let trimmed = mark.what.trim();
        let base = if trimmed.is_empty() {
            "Your go"
        } else {
            trimmed
        };
        let text = if mark.link.is_empty() {
            base.to_string()
        } else {
            format!("{base} ({})", mark.link)
        };
        let from = if mark.by.is_empty() {
            "PR Watch"
        } else {
            mark.by.as_str()
        };
        for picture in targets {
            if !mark.is_you(ctx.conn, &picture) {
                continue;
            }
            let mut args = json!({"pr": picture.key});
            if let Some(ticket) = &picture.ticket {
                args["key"] = json!(ticket.as_str());
            }
            let chat = match Chat::find_open_pr(ctx.conn, &picture.key) {
                Ok(Some(chat)) => chat,
                Err(why) => {
                    log::action(&format!("{}: wait chat skipped: {why}", picture.key));
                    continue;
                }
                Ok(None) => match Chat::open_record(ctx.conn, &args, ctx.now) {
                    Ok(chat) => chat,
                    Err(_) => continue,
                },
            };
            let duplicate = Chat::newest(ctx.conn, &chat.id, "ask").is_some_and(|last| {
                last["fields"]["wait"].as_str() == Some(at)
                    && last["fields"]["from"].as_str() == Some(from)
                    && last["text"].as_str() == Some(text.as_str())
            });
            if duplicate {
                continue;
            }
            Chat::add(
                ctx.conn,
                &chat.id,
                "session",
                "ask",
                &text,
                &json!({"from": from, "wait": at}),
                ctx.now,
            )
            .or_log("wait chat message");
        }
    }

    pub fn word(
        ctx: &mut Ctx,
        pr: &PrKey,
        said: &[&str],
        link: Option<&str>,
        story: bool,
        after: Option<&str>,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        if let Some(after) = after {
            let then = Self::other(pr.repo(), after)?;
            Mark::put_after(ctx.conn, &key, &then)?;
            log::action(&format!("{key}: merges after {then}"));
            return Ok(format!("{key} merges after {then}\n"));
        }
        let [who, what] = said else {
            return Err(usage(Binary::said(
                "usage: {bin} wait <repo> <pr> <who> <what> [--link <url>] [--story] | --after <pr>",
            )));
        };
        let said = Said {
            who,
            what,
            link: link.unwrap_or_default(),
        };
        Self::set(ctx, &key, &said, story)
    }

    pub fn clear(ctx: &mut Ctx, key: &str, ticket: &str) -> Result<String, Failure> {
        let mut had = Mark::clear(ctx.conn, key)?;
        if let Ok(ticket) = ticket.parse::<prw_types::TicketKey>() {
            had |= Mark::clear(ctx.conn, ticket.as_str())?;
            if let Some(story) = prw_store::claimed::Claims(ctx.conn).story_of(&ticket) {
                had |= Mark::clear(ctx.conn, story.as_str())?;
            }
        }
        had |= Mark::clear_after(ctx.conn, key)?;
        if had {
            Self::resume_from_wait(ctx, key)?;
            log::action(&format!("{key}: waits for nobody now"));
        }
        Ok(if had {
            format!("{key} waits for nobody now")
        } else {
            format!("{key} had no wait mark")
        })
    }

    fn resume_from_wait(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let Some(pr) = PullRequest::read(ctx, key)? else {
            return Ok(());
        };
        if !pr.is_your_call() {
            return Ok(());
        }
        let picture = pr.picture(ctx)?;
        if picture.held.is_some() {
            return Ok(());
        }
        let target = Fact::first(&picture).state();
        if target != Pr::YourCall {
            pr.enter(ctx, target, Who::You, "wait cleared")?;
        }
        Ok(())
    }

    pub fn unwait(ctx: &mut Ctx, pr: &PrKey) -> Result<String, Failure> {
        let key = pr.to_string();
        let ticket = ctx
            .picture(&key)
            .ok()
            .and_then(|picture| picture.ticket)
            .map(|ticket| ticket.to_string())
            .unwrap_or_default();
        Ok(format!("{}\n", Self::clear(ctx, &key, &ticket)?))
    }

    fn asked(request: &Value) -> Option<(prw_types::reponame::RepoName, prw_types::PrNumber)> {
        Some((
            request["repo"].as_str()?.parse().ok()?,
            prw_types::PrNumber::new(request["pr"].as_u64()?),
        ))
    }

    fn wrong(what: &str) -> (u16, Value) {
        (400, json!({"ok": false, "message": format!("send {what}")}))
    }

    pub fn press_set(ctx: &mut Ctx, request: &Value) -> (u16, Value) {
        let (Some((repo, number)), Some(who)) = (
            Self::asked(request),
            request["who"].as_str().filter(|who| !who.is_empty()),
        ) else {
            return Self::wrong(
                "{\"repo\": <name>, \"pr\": <number>, \"who\": <who>, \"what\": <what>}",
            );
        };
        let said = Said {
            who,
            what: request["what"].as_str().unwrap_or_default(),
            link: request["link"].as_str().unwrap_or_default(),
        };
        let key = PrKey::new(repo, number).to_string();
        match Self::set(
            ctx,
            &key,
            &said,
            request["story"].as_bool().unwrap_or(false),
        ) {
            Ok(said) => (200, json!({"ok": true, "message": said.trim_end()})),
            Err(why) => (400, json!({"ok": false, "message": why.line})),
        }
    }

    pub fn press_clear(ctx: &mut Ctx, request: &Value) -> (u16, Value) {
        let Some((repo, number)) = Self::asked(request) else {
            return Self::wrong("{\"ticket\": <its ticket>, \"repo\": <name>, \"pr\": <number>}");
        };
        let key = PrKey::new(repo, number).to_string();
        let ticket = request["ticket"].as_str().unwrap_or_default();
        match Self::clear(ctx, &key, ticket) {
            Ok(said) => (200, json!({"ok": true, "message": said})),
            Err(why) => (400, json!({"ok": false, "message": why.line})),
        }
    }

    pub fn press_met(ctx: &mut Ctx, request: &Value) -> (u16, Value) {
        let (Some((repo, number)), Some(n)) = (Self::asked(request), request["n"].as_u64()) else {
            return Self::wrong("{\"repo\": <name>, \"pr\": <number>, \"n\": <condition, from 1>}");
        };
        let key = PrKey::new(repo, number).to_string();
        let held = ctx
            .picture(&key)
            .ok()
            .and_then(|picture| Held::of(ctx.conn, &picture).ok().flatten());
        let Some((place, mark)) = held.and_then(|held| held.mark.map(|mark| (held.place, mark)))
        else {
            return (
                400,
                json!({"ok": false, "message": format!("{key} has no hold")}),
            );
        };
        let conditions = mark.conditions();
        let Some(condition) = usize::try_from(n)
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|at| conditions.get(at))
        else {
            return (
                400,
                json!({"ok": false, "message": format!("no condition {n}")}),
            );
        };
        let met = Met {
            text: condition.text.clone(),
            by: prw_errors::Report::caller(),
            at: clock::stamp(ctx.now),
        };
        match Mark::put_met(ctx.conn, &place, &met) {
            Ok(()) => {
                log::action(&format!("{key}: {} is met, marked by {}", met.text, met.by));
                (
                    200,
                    json!({"ok": true, "message": format!("{} is met", met.text)}),
                )
            }
            Err(why) => (400, json!({"ok": false, "message": why.line})),
        }
    }

    pub fn press_after_clear(ctx: &mut Ctx, request: &Value) -> (u16, Value) {
        let Some((repo, number)) = Self::asked(request) else {
            return Self::wrong("{\"repo\": <name>, \"pr\": <number>}");
        };
        let key = PrKey::new(repo, number).to_string();
        match Mark::clear_after(ctx.conn, &key) {
            Ok(true) => (
                200,
                json!({"ok": true, "message": format!("{key} waits for no other PR now")}),
            ),
            Ok(false) => (
                200,
                json!({"ok": true, "message": format!("{key} waited for no other PR")}),
            ),
            Err(why) => (400, json!({"ok": false, "message": why.line})),
        }
    }
}

#[cfg(test)]
#[path = "tests/waits.rs"]
mod tests;
