use std::collections::BTreeMap;
use std::path::Path;

use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::session::Kind;
use prw_pr::debate::{Debate, Debated};
use prw_pr::engine::Beats;
use prw_pr::items::PrItem;
use prw_pr::pr::Pr;
use prw_sessions::owner::{Looked, Owner};
use prw_sessions::record::Record;
use prw_sessions::waitmarks::WaitMarks;
use prw_store::checkouts::{Checkouts, Leftovers, REBASE_STOPPED, UNSAVED};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock::stamp;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::uncounted;
use serde_json::{json, Value};

use crate::autofix::Wait;
use crate::holder::Held;
use crate::items::SAID_AT;
use crate::message::OPEN;
use crate::nudge::Nudge;
use crate::tell::{Tell, TOLD, TOLD_AT};
use crate::Error;

const ANSWER: i64 = 20 * 60;
const IDLE: i64 = 10 * 60;

pub struct Lines;

struct Pass<'a> {
    live: Vec<Record>,
    looked: Looked,
    marks: &'a WaitMarks,
}

struct Open {
    id: String,
    mark: String,
    key: String,
    comment: bool,
}

struct Told<'a> {
    session: &'a Record,
    heard: Vec<String>,
    at: Option<i64>,
    stopped: bool,
    is_waiting: bool,
}

impl Pass<'_> {
    fn told<'r>(&self, conn: &Db, key: &str, session: &'r Record) -> Told<'r> {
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
            stopped: Tell::of(session.id.as_str(), key)
                .stopped(conn)
                .unwrap_or(false),
            is_waiting: self.marks.holds(session),
        }
    }
}

impl Told<'_> {
    fn heard_at(&self, one: &Open) -> Option<i64> {
        self.at.filter(|_| self.heard.contains(&one.mark))
    }
}

impl Lines {
    fn open_work(conn: &Db, key: &str, card: &Value) -> Vec<Open> {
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
                    mark: if comment {
                        heard.unwrap_or(id).into()
                    } else {
                        heard.map_or_else(|| PrItem::of(key, id).mark(conn), String::from)
                    },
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

    fn owner(
        conn: &Db,
        key: &str,
        now: i64,
        telling: Option<&Told>,
        beside: Option<&str>,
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
        let Some(told) = telling else {
            return waits;
        };
        let who = &told.session.id;
        let read = keep::Keep::on(conn)
            .note_get("read", &format!("{key}/{}", one.mark))
            .ok()
            .flatten()
            .and_then(|at| at.parse::<i64>().ok());
        let waiting = told.session.event == "approval";
        let mut owner = match (read, told.heard_at(one)) {
            (Some(since), _) if waiting => {
                json!({"kind": "approval", "who": who, "since": stamp(since)})
            }
            (Some(since), _) => {
                let start = since.max(told.session.began);
                let last = Beats::new(conn).of_session(who.as_str()).max(start);
                let idle = !told.is_waiting
                    && told.session.line.waits.is_empty()
                    && uncounted::awake(last, now) >= IDLE;
                let kind = if idle { "idle" } else { "on it" };
                let at = if idle { last } else { start };
                json!({"kind": kind, "who": who, "since": stamp(at)})
            }
            (None, Some(at)) if waiting => {
                json!({"kind": "approval", "who": who, "since": stamp(at)})
            }
            (None, Some(at)) if now - at > ANSWER => {
                json!({"kind": "stuck", "who": who, "since": stamp(at),
                    "nudged": Nudge::when(conn, key, &one.mark, at).map(stamp)})
            }
            (None, Some(at)) => json!({"kind": "sent", "who": who, "at": stamp(at)}),
            (None, None) => waits,
        };
        if one.comment {
            owner["comment"] = json!(true);
        }
        owner
    }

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

    fn leftovers(
        state_dir: &StateDir,
        checkouts: Option<&Checkouts>,
        live: &[Record],
        key: &str,
        card: &Value,
    ) -> Vec<String> {
        let (Ok(pr_key), Some(checkouts)) = (key.parse::<PrKey>(), checkouts) else {
            return Vec::new();
        };
        let place = state_dir.pr_worktree(&pr_key);
        let head = card["head"].as_str().unwrap_or_default();
        if live.iter().any(|one| Path::new(&one.folder) == place) {
            return Vec::new();
        }
        let staged = card["staged"].as_bool().unwrap_or(false);
        let why = card["why"].as_str().unwrap_or_default();
        let rebase_call = card["state"].as_str() == Some(Pr::YourCall.id())
            && why.starts_with(REBASE_STOPPED)
            && why.contains(UNSAVED);
        let scope = if rebase_call && !staged {
            Leftovers::AnyHead
        } else {
            Leftovers::OffHead
        };
        checkouts.leftovers(&pr_key, head.parse().ok().as_ref(), scope)
    }

    fn answers(
        conn: &Db,
        key: &str,
        who: &str,
        debating: &[Debated],
    ) -> Result<BTreeMap<String, Value>, Error> {
        let notes = keep::Keep::on(conn);
        let mut answers = BTreeMap::new();
        for (id, kind) in notes.items_of(key)? {
            let at = if kind == "check" {
                notes.note_get(SAID_AT, &format!("{key}/{id}"))?
            } else if let Some(debated) = debating.iter().find(|one| one.id == id) {
                debated.unread_since.clone()
            } else {
                continue;
            };
            if let Some(text) = PrItem::of(key, &id).said(conn)? {
                let said = json!({"who": who, "at": at, "parts": [{"kind": "text", "text": text}]});
                answers.insert(id, json!([said]));
            }
        }
        Ok(answers)
    }

    fn waiting(debating: &[Debated]) -> BTreeMap<&str, Value> {
        debating
            .iter()
            .filter_map(|one| {
                Some((
                    one.id.as_str(),
                    json!({"since": one.unread_since.as_ref()?}),
                ))
            })
            .collect()
    }

    fn thread(
        conn: &Db,
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        checkouts: Option<&Checkouts>,
        now: i64,
        pass: &Pass<'_>,
        card: &Value,
    ) -> Result<Value, Error> {
        let repo = card["repo"].as_str().unwrap_or_default();
        let number = prw_types::PrNumber::new(card["number"].as_u64().unwrap_or(0));
        let key = repo
            .parse()
            .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number))
            .to_string();
        let session = Tell::holder(conn, &key).unwrap_or(None);
        let told = session.as_ref().map(|one| pass.told(conn, &key, one));
        let auto = Wait::on(conn, state_dir, &key)?;
        let state = match (&told, auto) {
            (None, true) => "none",
            (None | Some(_), false) => "off",
            (Some(told), true) if told.stopped => "stopped",
            (Some(told), true) if told.session.kind == Kind::Fix => "started",
            (Some(_), true) => "telling",
        };
        let work = Self::open_work(conn, &key, card);
        let leftovers = Self::leftovers(state_dir, checkouts, &pass.live, &key, card);
        let ticket: Option<prw_types::TicketKey> =
            card["ticket"].as_str().and_then(|t| t.parse().ok());
        let branch = card["branch"].as_str().unwrap_or_default();
        let holder = Owner::of(&key, ticket.as_ref(), branch, git)
            .holder_in(&pass.looked, conn, state_dir)
            .unwrap_or(None);
        let silent = Held {
            conn,
            key: &key,
            ticket: ticket.as_ref(),
        }
        .silent(
            holder.as_ref(),
            &work.iter().map(|one| one.mark.clone()).collect::<Vec<_>>(),
            now,
        );
        let beside = holder
            .filter(|_| {
                !silent
                    && told
                        .as_ref()
                        .is_none_or(|told| told.session.kind == Kind::Fix)
            })
            .map(|one| Owner::called(&one).to_string());
        let telling = told.as_ref().filter(|told| !told.stopped);
        let told_at: BTreeMap<&str, String> = work
            .iter()
            .filter_map(|one| Some((one.key.as_str(), stamp(telling?.heard_at(one)?))))
            .collect();
        let mut owners: BTreeMap<String, Value> = work
            .iter()
            .map(|one| {
                let one_owner = Self::owner(conn, &key, now, telling, beside.as_deref(), one);
                (one.key.clone(), one_owner)
            })
            .collect();
        Self::moves(&mut owners, &work);
        let said = told.as_ref().map(|told| {
            let held = told.session.event == "approval";
            json!({"at": told.at.map(stamp), "status": if held { "held" } else { "told" }, "name": told.session.id})
        });
        let heard: Option<Vec<&str>> = told.as_ref().map(|told| {
            told.heard
                .iter()
                .map(|id| {
                    let bare = id.split('@').next().unwrap_or(id.as_str());
                    work.iter()
                        .find(|one| one.mark == *id || one.id == bare)
                        .map_or(bare, |one| one.key.as_str())
                })
                .collect()
        });
        let who = session
            .as_ref()
            .map_or("your session", |one| one.id.as_str());
        let debating = Debate::of(&key).debating(conn)?;
        let threads = Self::answers(conn, &key, who, &debating)?;
        let waiting = Self::waiting(&debating);
        let tell = if told.is_none() && work.is_empty() && leftovers.is_empty() {
            Value::Null
        } else {
            json!({
                "state": state, "stopped": told.as_ref().is_some_and(|told| told.stopped), "name": session.as_ref().map(|one| &one.id), "session": session.as_ref().map(|one| &one.id),
                "ours": session.as_ref().is_some_and(|one| one.kind == Kind::Fix), "ticket": card["ticket"], "number": card["number"],
                "ids": heard,
                "told": said.filter(|said| !said["at"].is_null()), "holds": beside, "leftovers": leftovers,
            })
        };
        Ok(json!({
            "owners": owners, "tell": tell, "threads": threads, "told": told_at, "waiting": waiting,
        }))
    }

    pub fn on_cards(
        conn: &Db,
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        branches: Option<&dyn GitHost>,
        now: i64,
        marks: &WaitMarks,
        status: &mut Value,
    ) -> Result<(), Error> {
        let pass = Pass {
            live: Record::live(conn)?,
            looked: Looked::default(),
            marks,
        };
        let checkouts = git
            .zip(branches)
            .map(|(git, branches)| Checkouts::new(state_dir, git, branches));
        for card in status["myPrs"].as_array_mut().into_iter().flatten() {
            card["thread"] =
                Self::thread(conn, state_dir, git, checkouts.as_ref(), now, &pass, card)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/thread.rs"]
mod tests;
