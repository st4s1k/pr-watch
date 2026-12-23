use std::collections::BTreeMap;
use std::path::Path;

use prw_cards::cardthread::{
    CardThread, TellKind, TellState, TellTold, TellToldStatus, ThreadAnswer, ThreadAnswerPart,
    ThreadOwner, ThreadOwnerKind, ThreadWaiting,
};
use prw_cards::{ListedFinding, ReviewerThread};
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
use prw_types::{uncounted, PrNumber};

use crate::autofix::Wait;
use crate::holder::Held;
use crate::items::SAID_AT;
use crate::nudge::Nudge;
use crate::tell::{Heard, Tell};
use crate::Error;

const ANSWER: i64 = 20 * 60;
const IDLE: i64 = 10 * 60;

pub struct OwnThreadInput<'a> {
    pub key: &'a str,
    pub number: PrNumber,
    pub ticket: Option<&'a str>,
    pub branch: &'a str,
    pub head: &'a str,
    pub staged: bool,
    pub why: &'a str,
    pub state: Pr,
    pub findings: &'a [ListedFinding],
    pub comments: &'a [ReviewerThread],
}

pub struct ThreadPass<'a> {
    conn: &'a Db,
    state_dir: &'a StateDir,
    git: Option<&'a dyn Git>,
    checkouts: Option<Checkouts<'a>>,
    pass: Pass<'a>,
}

impl<'a> ThreadPass<'a> {
    pub fn open(
        conn: &'a Db,
        state_dir: &'a StateDir,
        git: Option<&'a dyn Git>,
        branches: Option<&'a dyn GitHost>,
        marks: &'a WaitMarks,
    ) -> Result<Self, Error> {
        let pass = Pass {
            live: Record::live(conn)?,
            looked: Looked::default(),
            marks,
        };
        let checkouts = git
            .zip(branches)
            .map(|(git, branches)| Checkouts::new(state_dir, git, branches));
        Ok(Self {
            conn,
            state_dir,
            git,
            checkouts,
            pass,
        })
    }

    pub fn for_pr(&self, now: i64, input: &OwnThreadInput<'_>) -> Result<CardThread, Error> {
        Lines::thread(
            self.conn,
            self.state_dir,
            self.git,
            self.checkouts.as_ref(),
            now,
            &self.pass,
            input,
        )
    }
}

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
    heard: Heard,
    stopped: bool,
    is_waiting: bool,
}

impl Pass<'_> {
    fn told<'r>(&self, conn: &Db, key: &str, session: &'r Record) -> Told<'r> {
        let tell = Tell::of(session.id.as_str(), key);
        Told {
            session,
            heard: tell.read_heard(conn).unwrap_or_default(),
            stopped: tell.stopped(conn).unwrap_or(false),
            is_waiting: self.marks.holds(session),
        }
    }
}

impl Told<'_> {
    fn heard_at(&self, one: &Open) -> Option<i64> {
        self.heard.at(&one.mark)
    }
}

impl Lines {
    fn open_work(conn: &Db, input: &OwnThreadInput<'_>) -> Vec<Open> {
        let mut open: Vec<Open> = input
            .findings
            .iter()
            .filter(|one| one.is_open())
            .map(|one| Open {
                id: one.id.clone(),
                mark: PrItem::of(input.key, &one.id).mark(conn),
                key: one.id.clone(),
                comment: false,
            })
            .collect();
        open.extend(
            input
                .comments
                .iter()
                .filter(|one| one.lifecycle.open)
                .map(|one| Open {
                    id: one.id.clone(),
                    mark: if one.heard.is_empty() {
                        one.id.clone()
                    } else {
                        one.heard.clone()
                    },
                    key: one.label.clone().unwrap_or_else(|| one.id.clone()),
                    comment: true,
                }),
        );
        open
    }

    fn owner(
        conn: &Db,
        key: &str,
        now: i64,
        telling: Option<&Told>,
        beside: Option<&str>,
        one: &Open,
    ) -> ThreadOwner {
        let waits = ThreadOwner {
            kind: ThreadOwnerKind::Waits,
            ..ThreadOwner::default()
        };
        if let Some(who) = beside {
            let told_at = Held::told(conn, key, &one.mark);
            return ThreadOwner {
                kind: ThreadOwnerKind::Holds,
                who: who.to_string(),
                since: Held::since(conn, key).map(stamp),
                told: told_at.map(stamp),
                answered: told_at.is_some_and(|_| Held::answered(conn, key, &one.mark)),
                comment: one.comment,
                ..ThreadOwner::default()
            };
        }
        let Some(told) = telling else {
            return waits;
        };
        let who = told.session.id.to_string();
        let read = keep::Keep::on(conn)
            .note_get("read", &format!("{key}/{}", one.mark))
            .ok()
            .flatten()
            .and_then(|at| at.parse::<i64>().ok());
        let waiting = told.session.event == "approval";
        let mut owner = match (read, told.heard_at(one)) {
            (Some(since), _) if waiting => ThreadOwner {
                kind: ThreadOwnerKind::Approval,
                who,
                since: Some(stamp(since)),
                ..ThreadOwner::default()
            },
            (Some(since), _) => {
                let start = since.max(told.session.began);
                let last = Beats::new(conn).of_session(who.as_str()).max(start);
                let idle = !told.is_waiting
                    && told.session.line.waits.is_empty()
                    && uncounted::awake(last, now) >= IDLE;
                let (kind, at) = if idle {
                    (ThreadOwnerKind::Idle, last)
                } else {
                    (ThreadOwnerKind::OnIt, start)
                };
                ThreadOwner {
                    kind,
                    who,
                    since: Some(stamp(at)),
                    ..ThreadOwner::default()
                }
            }
            (None, Some(at)) if waiting => ThreadOwner {
                kind: ThreadOwnerKind::Approval,
                who,
                since: Some(stamp(at)),
                ..ThreadOwner::default()
            },
            (None, Some(at)) if now - at > ANSWER => ThreadOwner {
                kind: ThreadOwnerKind::Stuck,
                who,
                since: Some(stamp(at)),
                nudged: Nudge::when(conn, key, &one.mark, at).map(stamp),
                ..ThreadOwner::default()
            },
            (None, Some(at)) => ThreadOwner {
                kind: ThreadOwnerKind::Sent,
                who,
                at: Some(stamp(at)),
                ..ThreadOwner::default()
            },
            (None, None) => waits,
        };
        if one.comment {
            owner.comment = true;
        }
        owner
    }

    fn moves(owners: &mut BTreeMap<String, ThreadOwner>, order: &[Open]) {
        for kind in [ThreadOwnerKind::Approval, ThreadOwnerKind::Stuck] {
            let ids: Vec<String> = order
                .iter()
                .map(|one| one.key.as_str())
                .filter(|key| owners[*key].kind == kind)
                .map(str::to_string)
                .collect();
            if let Some(first) = ids.first().cloned() {
                if let Some(owner) = owners.get_mut(&first) {
                    owner.acts = Some(kind);
                    owner.ids = ids;
                }
            }
        }
    }

    fn leftovers(
        state_dir: &StateDir,
        checkouts: Option<&Checkouts>,
        live: &[Record],
        input: &OwnThreadInput<'_>,
    ) -> Vec<String> {
        let (Ok(pr_key), Some(checkouts)) = (input.key.parse::<PrKey>(), checkouts) else {
            return Vec::new();
        };
        let place = state_dir.pr_worktree(&pr_key);
        if live.iter().any(|one| Path::new(&one.folder) == place) {
            return Vec::new();
        }
        let rebase_call = input.state == Pr::YourCall
            && input.why.starts_with(REBASE_STOPPED)
            && input.why.contains(UNSAVED);
        let scope = if rebase_call && !input.staged {
            Leftovers::AnyHead
        } else {
            Leftovers::OffHead
        };
        checkouts.leftovers(&pr_key, input.head.parse().ok().as_ref(), scope)
    }

    fn answers(
        conn: &Db,
        key: &str,
        who: &str,
        debating: &[Debated],
    ) -> Result<BTreeMap<String, Vec<ThreadAnswer>>, Error> {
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
                let said = ThreadAnswer {
                    who: who.to_string(),
                    at,
                    parts: vec![ThreadAnswerPart::Text { text }],
                };
                answers.insert(id, vec![said]);
            }
        }
        Ok(answers)
    }

    fn waiting(debating: &[Debated]) -> BTreeMap<String, ThreadWaiting> {
        debating
            .iter()
            .filter_map(|one| {
                Some((
                    one.id.clone(),
                    ThreadWaiting {
                        since: one.unread_since.clone()?,
                        why: String::new(),
                    },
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
        input: &OwnThreadInput<'_>,
    ) -> Result<CardThread, Error> {
        let key = input.key;
        let session = Tell::holder(conn, key).unwrap_or(None);
        let told = session.as_ref().map(|one| pass.told(conn, key, one));
        let auto = Wait::on(conn, state_dir, key)?;
        let state = match (&told, auto) {
            (None, true) => TellKind::None,
            (None | Some(_), false) => TellKind::Off,
            (Some(told), true) if told.stopped => TellKind::Stopped,
            (Some(told), true) if told.session.kind == Kind::Fix => TellKind::Started,
            (Some(_), true) => TellKind::Telling,
        };
        let work = Self::open_work(conn, input);
        let leftovers = Self::leftovers(state_dir, checkouts, &pass.live, input);
        let ticket: Option<prw_types::TicketKey> = input.ticket.and_then(|t| t.parse().ok());
        let holder = Owner::of(key, ticket.as_ref(), input.branch, git)
            .holder_in(&pass.looked, conn, state_dir)
            .unwrap_or(None);
        let silent = Held {
            conn,
            key,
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
        let told_at: BTreeMap<String, String> = work
            .iter()
            .filter_map(|one| Some((one.key.clone(), stamp(telling?.heard_at(one)?))))
            .collect();
        let mut owners: BTreeMap<String, ThreadOwner> = work
            .iter()
            .map(|one| {
                let one_owner = Self::owner(conn, key, now, telling, beside.as_deref(), one);
                (one.key.clone(), one_owner)
            })
            .collect();
        Self::moves(&mut owners, &work);
        let who = session
            .as_ref()
            .map_or("your session", |one| one.id.as_str());
        let debating = Debate::of(key).debating(conn)?;
        let threads = Self::answers(conn, key, who, &debating)?;
        let waiting = Self::waiting(&debating);
        let tell = Self::tell_state(
            state,
            session.as_ref(),
            told.as_ref(),
            &work,
            leftovers,
            beside,
            input,
        );
        Ok(CardThread {
            owners,
            tell,
            threads,
            told: told_at,
            waiting,
        })
    }

    fn tell_state(
        state: TellKind,
        session: Option<&Record>,
        told: Option<&Told<'_>>,
        work: &[Open],
        leftovers: Vec<String>,
        beside: Option<String>,
        input: &OwnThreadInput<'_>,
    ) -> Option<TellState> {
        if told.is_none() && work.is_empty() && leftovers.is_empty() {
            return None;
        }
        let said = told.and_then(|told| {
            let at = stamp(told.heard.latest()?);
            let held = told.session.event == "approval";
            Some(TellTold {
                at,
                status: if held {
                    TellToldStatus::Held
                } else {
                    TellToldStatus::Told
                },
                name: told.session.id.to_string(),
            })
        });
        let heard: Option<Vec<String>> = told.map(|told| {
            told.heard
                .marks()
                .map(|id| {
                    let bare = id.split('@').next().unwrap_or(id);
                    work.iter()
                        .find(|one| one.mark == id || one.id == bare)
                        .map_or(bare, |one| one.key.as_str())
                        .to_string()
                })
                .collect()
        });
        Some(TellState {
            state,
            stopped: told.is_some_and(|told| told.stopped),
            name: session.map(|one| one.id.to_string()),
            session: session.map(|one| one.id.to_string()),
            ours: session.is_some_and(|one| one.kind == Kind::Fix),
            ticket: input.ticket.map(str::to_string),
            number: input.number,
            ids: heard,
            told: said,
            holds: beside,
            leftovers,
        })
    }
}

#[cfg(test)]
#[path = "tests/thread.rs"]
mod tests;
