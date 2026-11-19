//! The session lines of a PR of yours, as the card reads them: `thread.tell` (the session PR Watch tells about the PR and
//! how it stands) and `thread.owners` (who is on each open item, and since when). Both come from what the sessions and
//! the notes of `tell` keep; nothing is guessed. A card whose items nobody has heard says "waits".
use std::collections::BTreeMap;
use std::path::Path;

use prw_core::checkouts::Checkouts;
use prw_core::clock::stamp;
use prw_core::git::Git;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::uncounted;
use prw_pr::engine::Beats;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use serde_json::{json, Value};

use crate::autofix::Wait;
use crate::holder::Held;
use crate::items::SAID_AT;
use crate::message::OPEN;
use crate::nudge::Nudge;
use crate::tell::{Tell, TOLD, TOLD_AT};
use crate::Error;

/// Seconds a session has to answer what it was told before the card calls it stuck.
const ANSWER: i64 = 20 * 60;
/// Seconds an acked session may show no beat before the card says idle.
const IDLE: i64 = 10 * 60;

/// What the card says of a PR's fix session, from the cards and the kept notes.
pub struct Lines;

/// One open thing of the card: its id, the mark a session hears and reads it by (`Thread::mark` for a comment, else
/// the id), the key the page reads it by (a finding's id; a comment's label, `c1`) and whether it is a teammate's
/// comment.
struct Open {
    id: String,
    mark: String,
    key: String,
    comment: bool,
}

/// The session the card tells about: the one that holds the PR.
struct Told<'a> {
    session: &'a Record,
    heard: Vec<String>,
    at: Option<i64>,
    stopped: bool,
}

impl<'a> Told<'a> {
    /// What the session was told and answered of the PR's work.
    pub fn of(conn: &Connection, key: &str, session: &'a Record) -> Told<'a> {
        let note = format!("{}/{key}", session.id);
        let get = |kind: &str| keep::Keep::on(conn).note_get(kind, &note).ok().flatten();
        Told {
            session,
            heard: get(TOLD)
                .map(|ids| {
                    ids.split(',')
                        .filter(|id| !id.is_empty())
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default(),
            at: get(TOLD_AT).and_then(|at| at.parse().ok()),
            stopped: Tell::of(&session.id, key).stopped(conn),
        }
    }
}

impl Lines {
    /// The card's open work: the findings the fix session still answers, then the teammates' comments that are open.
    fn open_work(card: &Value) -> Vec<Open> {
        let findings = card["review"]["findings"].as_array().into_iter().flatten();
        let threads = card["fromReviewers"]["threads"]
            .as_array()
            .into_iter()
            .flatten();
        let work = |list: Vec<&Value>, comment: bool| {
            list.into_iter()
                .filter_map(|one| {
                    Some((
                        one["id"].as_str()?,
                        one["label"].as_str(),
                        one["heard"].as_str(),
                    ))
                })
                .map(|(id, label, heard)| Open {
                    id: id.into(),
                    mark: heard.unwrap_or(id).into(),
                    key: label.unwrap_or(id).into(),
                    comment,
                })
                .collect::<Vec<_>>()
        };
        let mut open = work(
            findings
                .filter(|one| OPEN.contains(&one["state"].as_str().unwrap_or_default()))
                .collect(),
            false,
        );
        open.extend(work(
            threads.filter(|one| one["open"] == true).collect(),
            true,
        ));
        open
    }

    /// How the session stands on one open thing. While `beside` (the name of your session that holds the ticket) is set,
    /// the open work is that session's round, whoever PR Watch told.
    fn owner(
        conn: &Connection,
        (key, now): (&str, i64),
        (told, beside): (Option<&Told>, Option<&str>),
        one: &Open,
    ) -> Value {
        let waits = json!({"kind": "waits"});
        if let Some(who) = beside {
            let mut owner =
                json!({"kind": "holds", "who": who, "since": Held::since(conn, key).map(stamp)});
            if let Some(at) = Held::told(conn, key, &one.mark) {
                owner["told"] = json!(stamp(at));
                owner["answered"] = json!(Held::answered(conn, key, &one.mark));
            }
            if one.comment {
                owner["comment"] = json!(true);
            }
            return owner;
        }
        let Some(told) = told.filter(|told| !told.stopped) else {
            return waits;
        };
        let who = &told.session.id;
        // a comment is heard and read by its mark (`id@comment`): the newest reply of a teammate
        let heard = told
            .heard
            .iter()
            .find(|heard| heard.split('@').next() == Some(one.id.as_str()))
            .unwrap_or(&one.id);
        let read = keep::Keep::on(conn)
            .note_get("read", &format!("{key}/{heard}"))
            .ok()
            .flatten()
            .and_then(|at| at.parse::<i64>().ok());
        let waiting = told.session.event == "approval";
        let mut owner = match (read, told.at.filter(|_| told.heard.contains(heard))) {
            (Some(since), _) if waiting => {
                json!({"kind": "approval", "who": who, "since": stamp(since)})
            }
            (Some(since), _) => {
                let last = Beats::new(conn).of_session(who).max(since);
                let idle =
                    told.session.line.waits.is_empty() && uncounted::awake(last, now) >= IDLE;
                let kind = if idle { "idle" } else { "on it" };
                let at = if idle { last } else { since };
                json!({"kind": kind, "who": who, "since": stamp(at)})
            }
            (None, Some(at)) if waiting => {
                json!({"kind": "approval", "who": who, "since": stamp(at)})
            }
            (None, Some(at)) if now - at > ANSWER => {
                json!({"kind": "stuck", "who": who, "since": stamp(at),
                    "nudged": Nudge::when(conn, key, &one.id, at).map(stamp)})
            }
            (None, Some(at)) => json!({"kind": "sent", "who": who, "at": stamp(at)}),
            (None, None) => waits,
        };
        if one.comment {
            owner["comment"] = json!(true);
        }
        owner
    }

    /// The first item of a kind that asks something carries its move and the ids it covers (the page draws it there).
    fn moves(owners: &mut BTreeMap<String, Value>, order: &[Open]) {
        for kind in ["approval", "stuck"] {
            let ids: Vec<&str> = order
                .iter()
                .map(|one| one.key.as_str())
                .filter(|key| owners[*key]["kind"] == kind)
                .collect();
            if let Some(first) = ids.first() {
                if let Some(owner) = owners.get_mut(*first) {
                    owner["acts"] = json!(kind);
                    owner["ids"] = json!(ids);
                }
            }
        }
    }

    /// The files of the card's checkout that hold unsaved changes behind its head, with no live session working in it.
    fn leftovers(state_dir: &StateDir, live: &[Record], key: &str, card: &Value) -> Vec<String> {
        let (Ok(pr_key), Ok(git)) = (key.parse::<PrKey>(), Git::find()) else {
            return Vec::new();
        };
        let place = Checkouts::new(state_dir).pr_worktree(&pr_key);
        let head = card["head"].as_str().unwrap_or_default();
        if live.iter().any(|one| Path::new(&one.folder) == place) {
            return Vec::new();
        }
        Checkouts::new(state_dir).leftovers(&git, &pr_key, head)
    }

    /// Your session's word on each failing check, as a finding's thread the page draws under the check (`check:<name>`).
    fn check_words(conn: &Connection, key: &str, who: &str) -> Value {
        let words: BTreeMap<String, Value> = keep::Keep::on(conn)
            .items_of(key)
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, kind)| kind == "check")
            .filter_map(|(id, _)| {
                let note = format!("{key}/{id}");
                let text = keep::Keep::on(conn)
                    .note_get("said", &note)
                    .ok()
                    .flatten()?;
                let at = keep::Keep::on(conn).note_get(SAID_AT, &note).ok().flatten();
                let said = json!({"who": who, "at": at, "parts": [{"kind": "text", "text": text}]});
                Some((id, json!([said])))
            })
            .collect();
        json!(words)
    }

    /// `thread` of one card of yours.
    fn thread(
        conn: &Connection,
        state_dir: &StateDir,
        now: i64,
        live: &[Record],
        card: &Value,
    ) -> Result<Value, Error> {
        let repo = card["repo"].as_str().unwrap_or_default();
        let key = PrKey::new(repo, card["number"].as_u64().unwrap_or(0)).to_string();
        let session = Tell::holder(conn, &key);
        let told = session.as_ref().map(|one| Told::of(conn, &key, one));
        let auto = Wait::on(conn, state_dir, &key)?;
        let state = match (&told, auto) {
            (None, true) => "none",
            (None, false) | (Some(_), false) => "off",
            (Some(told), true) if told.stopped => "stopped",
            (Some(told), true) if told.session.kind == Kind::Fix => "started",
            (Some(_), true) => "telling",
        };
        let work = Self::open_work(card);
        let leftovers = Self::leftovers(state_dir, live, &key, card);
        // your session holds the ticket: the card names it, and the round is its, until it stays silent and the fix session
        // takes the PR (never under a claim)
        let ticket = card["ticket"].as_str().unwrap_or_default();
        let silent = Held {
            conn,
            key: &key,
            ticket,
        }
        .silent(
            &work.iter().map(|one| one.mark.clone()).collect::<Vec<_>>(),
            now,
        );
        let beside = Some(())
            .filter(|()| {
                !silent
                    && told
                        .as_ref()
                        .is_none_or(|told| told.session.kind == Kind::Fix)
            })
            .and_then(|()| {
                let branch = card["branch"].as_str().unwrap_or_default();
                Owner::of(&key, ticket, branch).session(conn, state_dir)
            });
        let mut owners: BTreeMap<String, Value> = work
            .iter()
            .map(|one| {
                let one_owner =
                    Self::owner(conn, (&key, now), (told.as_ref(), beside.as_deref()), one);
                (one.key.clone(), one_owner)
            })
            .collect();
        Self::moves(&mut owners, &work);
        let said = told.as_ref().map(|told| {
            let held = told.session.event == "approval";
            json!({"at": told.at.map(stamp), "status": if held { "held" } else { "told" }, "name": told.session.id})
        });
        // what the page reads a heard id by: a comment's label
        let heard: Option<Vec<&str>> = told.as_ref().map(|told| {
            told.heard
                .iter()
                .map(|id| {
                    work.iter()
                        .find(|one| one.id == *id)
                        .map_or(id.as_str(), |one| one.key.as_str())
                })
                .collect()
        });
        // a card nobody is told about and nothing waits on has no line
        let who = session
            .as_ref()
            .map_or("your session", |one| one.id.as_str());
        let threads = Self::check_words(conn, &key, who);
        if told.is_none() && work.is_empty() {
            return Ok(json!({"owners": owners, "tell": null, "threads": threads}));
        }
        let tell = json!({
            "state": state, "name": session.as_ref().map(|one| &one.id), "session": session.as_ref().map(|one| &one.id),
            "ours": session.as_ref().is_some_and(|one| one.kind == Kind::Fix), "ticket": card["ticket"], "number": card["number"],
            "branch": card["branch"], "ids": heard,
            "told": said.filter(|said| !said["at"].is_null()), "also": [], "waits": false,
            "holds": beside, "leftovers": leftovers,
        });
        Ok(json!({"owners": owners, "tell": tell, "threads": threads}))
    }

    /// Puts `thread` on every card of yours in the status.
    pub fn on_cards(
        conn: &Connection,
        state_dir: &StateDir,
        now: i64,
        status: &mut Value,
    ) -> Result<(), Error> {
        let live = Record::live(conn)?;
        for card in status["myPrs"].as_array_mut().into_iter().flatten() {
            card["thread"] = Self::thread(conn, state_dir, now, &live, card)?;
        }
        Ok(())
    }
}
