//! The wait marks' words and presses. A mark says who or what a story or a PR waits for outside GitHub, and the merge
//! holds until it is cleared; `prw wait <repo> <pr> <who> <what> [--link <url>] [--story]` sets it (`--story`: every
//! PR of the ticket, else this PR and the ones built on it), `prw wait <repo> <pr> --after <pr>` makes a PR merge
//! after another of its ticket, `prw unwait <repo> <pr>` takes them off. POST /api/waits/set, /clear and /after/clear
//! are the card's.
use prw_core::clock;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::engine::Ctx;
use prw_pr::waits::Mark;
use serde_json::{json, Value};

/// A mark as it is asked for: who the merge waits for, what for, and a link or "".
pub struct Said<'a> {
    pub who: &'a str,
    pub what: &'a str,
    pub link: &'a str,
}

/// The wait marks' words and presses.
pub struct Waits;

impl Waits {
    /// The key a mark is kept under: the story of the PR's ticket for a whole story, else the PR.
    fn place(ctx: &Ctx, key: &str, story: bool) -> Result<String, Failure> {
        if !story {
            return Ok(key.to_string());
        }
        let ticket = ctx.picture(key)?.ticket;
        if ticket.is_empty() {
            return Err(refused(format!(
                "{key} has no ticket: a mark on its story has nowhere to go"
            )));
        }
        Ok(prw_core::claimed::Claims(ctx.conn)
            .story_of(&ticket)
            .unwrap_or(ticket))
    }

    /// `repo#pr`, or the number of a PR of the same repo.
    fn other(repo: &str, word: &str) -> Result<String, Failure> {
        if word.contains('#') {
            word.parse::<PrKey>()?;
            return Ok(word.to_string());
        }
        Ok(PrKey::said(repo, word)?.to_string())
    }

    /// Keep the mark, stamped with who runs this and when.
    pub fn set(ctx: &mut Ctx, key: &str, said: Said, story: bool) -> Result<String, Failure> {
        let at = Self::place(ctx, key, story)?;
        let mark = Mark {
            who: said.who.into(),
            what: said.what.into(),
            link: said.link.into(),
            by: prw_errors::Report::caller(),
            at: clock::stamp(ctx.now),
        };
        mark.put(ctx.conn, &at)?;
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

    /// `prw wait <repo> <pr> ...`: a mark, or `--after <pr>`.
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
            return Err(usage(
                "usage: prw wait <repo> <pr> <who> <what> [--link <url>] [--story] | --after <pr>",
            ));
        };
        let said = Said {
            who,
            what,
            link: link.unwrap_or_default(),
        };
        Self::set(ctx, &key, said, story)
    }

    /// Take every wait of the PR and of its story off. Says what it did.
    pub fn clear(ctx: &mut Ctx, key: &str, ticket: &str) -> Result<String, Failure> {
        let mut had = Mark::clear(ctx.conn, key)?;
        if !ticket.is_empty() {
            had |= Mark::clear(ctx.conn, ticket)?;
            if let Some(story) = prw_core::claimed::Claims(ctx.conn).story_of(ticket) {
                had |= Mark::clear(ctx.conn, &story)?;
            }
        }
        had |= Mark::clear_after(ctx.conn, key)?;
        if had {
            log::action(&format!("{key}: waits for nobody now"));
        }
        Ok(if had {
            format!("{key} waits for nobody now")
        } else {
            format!("{key} had no wait mark")
        })
    }

    pub fn unwait(ctx: &mut Ctx, pr: &PrKey) -> Result<String, Failure> {
        let key = pr.to_string();
        let ticket = ctx
            .picture(&key)
            .map(|picture| picture.ticket)
            .unwrap_or_default();
        Ok(format!("{}\n", Self::clear(ctx, &key, &ticket)?))
    }

    fn asked(request: &Value) -> Option<(String, u64)> {
        Some((
            request["repo"].as_str()?.to_string(),
            request["pr"].as_u64()?,
        ))
    }

    fn wrong(what: &str) -> (u16, Value) {
        (400, json!({"ok": false, "message": format!("send {what}")}))
    }

    /// POST /api/waits/set {"ticket", "repo", "pr", "who", "what", "link", "story"}.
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
        let key = PrKey::new(&repo, number).to_string();
        match Self::set(ctx, &key, said, request["story"].as_bool().unwrap_or(false)) {
            Ok(said) => (200, json!({"ok": true, "message": said.trim_end()})),
            Err(why) => (400, json!({"ok": false, "message": why.line})),
        }
    }

    /// POST /api/waits/clear {"ticket", "repo", "pr"}.
    pub fn press_clear(ctx: &mut Ctx, request: &Value) -> (u16, Value) {
        let Some((repo, number)) = Self::asked(request) else {
            return Self::wrong("{\"ticket\": <its ticket>, \"repo\": <name>, \"pr\": <number>}");
        };
        let key = PrKey::new(&repo, number).to_string();
        let ticket = request["ticket"].as_str().unwrap_or_default();
        match Self::clear(ctx, &key, ticket) {
            Ok(said) => (200, json!({"ok": true, "message": said})),
            Err(why) => (400, json!({"ok": false, "message": why.line})),
        }
    }

    /// POST /api/waits/after/clear {"repo", "pr"}.
    pub fn press_after_clear(ctx: &mut Ctx, request: &Value) -> (u16, Value) {
        let Some((repo, number)) = Self::asked(request) else {
            return Self::wrong("{\"repo\": <name>, \"pr\": <number>}");
        };
        let key = PrKey::new(&repo, number).to_string();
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
