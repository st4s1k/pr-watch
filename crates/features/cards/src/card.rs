use std::collections::BTreeMap;

use prw_core::config::Settings;
use prw_core::state::State;
use prw_core::table::Owner;
use prw_pr::autofix::FixOwner;
use prw_pr::call::Call;
use prw_pr::engine::{PrGate, PrivateHead, PASS_MARK, QUESTIONS, STOPPED_FROM};
use prw_pr::jobs::Job;
use prw_pr::look::Look;
use prw_pr::missing::Missing;
use prw_pr::picture::{Mark, Picture, StagedFlags, Thread};
use prw_pr::pr::{def as pr_def, Pr, LEGACY_WAITS_FOR_GITHUB};
use prw_pr::presses;
use prw_settings::prauto::PrAuto;
use prw_store::checkouts::FIX_STARTED;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_store::{door, keep};
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::{clock, TicketKey};
use serde_json::Value;

use crate::ask_notes::AskNotes;
use crate::asks::Asks;
use crate::handsteps::HandSteps;
use crate::holdconditions::HoldConditions;
use crate::items::{CardCall, Items};
use crate::merge_notes::MergeNotes;
use crate::push_notes::PushNotes;
use crate::ready::{plural, tally};
use crate::review_notes::ReviewNotes;

pub const PR: &str = "pr";
const ITEM: &str = "item";

#[cfg(any(test, feature = "mocks"))]
thread_local! {
    static ALL_IN_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndedFix {
    pub id: String,
    pub ended_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadSaid {
    pub state: String,
    pub why: String,
    pub reply: String,
    pub posted: Option<String>,
    pub pushed: Option<String>,
    pub unsure: bool,
}

impl ThreadSaid {
    pub fn json(&self) -> Value {
        serde_json::json!({
            "state": self.state,
            "why": self.why,
            "reply": self.reply,
            "posted": self.posted,
            "pushed": self.pushed,
            "unsure": self.unsure,
        })
    }
}

pub struct Card {
    pub key: String,
    pub repo: String,
    pub number: prw_types::PrNumber,
    pub state: Pr,
    pub word: String,
    pub owner: String,
    pub since: i64,
    pub read_at: i64,
    pub parked: bool,
    pub why: String,
    pub pic: Picture,
    pub items: Items,
    pub ended: bool,
    pub auto_fix: bool,
    pub review: ReviewNotes,
    pub push: PushNotes,
    pub merge: MergeNotes,
    pub asking: AskNotes,
    pub questions: Vec<String>,
    pub said: BTreeMap<String, ThreadSaid>,
    pub author_name: String,
    pub level: &'static str,
    pub level_why: String,
    pub auto_review: PrAuto,
    pub fix_starts: Option<u32>,
    pub fix_fault: Option<String>,
    pub ended_fixes: Vec<EndedFix>,
    pub stopped_left: Option<Pr>,
    pub gate: Option<PrGate>,
    pub hand: Option<prw_answers::handsteps::HandSteps>,
    pub missing: Vec<Missing>,
}

impl Card {
    pub fn hand_with(&mut self, passed: &[String]) {
        self.hand = HandSteps::of(&self.pic, passed, &self.merge.hand_ticked);
    }

    pub fn session_call(&self) -> Option<(Job, &Call)> {
        let job = Job::of_call(&self.why)?;
        let call = self
            .merge
            .call
            .as_ref()
            .filter(|_| self.state == Pr::YourCall)?;
        Some((job, call))
    }

    pub fn failing_checks_typed(&self) -> Vec<crate::teammate::FailingCheck> {
        let pic = &self.pic;
        let rerun = |name: &str| {
            self.merge
                .reruns
                .iter()
                .find(|(check, kept)| check == name && kept.head == pic.head_str())
                .map(|(_, kept)| crate::teammate::CheckRerun {
                    at: kept.at.clone(),
                    ok: kept.ok,
                    why: kept.why.clone(),
                    by: kept.by.clone(),
                })
        };
        let session = self
            .session_call()
            .filter(|(job, call)| *job == Job::Check && !call.session.is_empty())
            .map(|(_, call)| crate::teammate::CheckSession {
                name: call.session.clone(),
                at: call.at.clone(),
            });
        let required = pic.checks.rows.iter().map(|row| (row, true));
        let optional = pic.checks.optional.iter().map(|row| (row, false));
        required
            .chain(optional)
            .map(|(row, required)| crate::teammate::FailingCheck {
                name: row.name.clone(),
                required,
                url: row.url.clone(),
                at: row.at.clone(),
                run: row.run().map(str::to_string),
                can_rerun: presses::rerun(pic, row).is_ok(),
                rerun: rerun(&row.name),
                session: session.clone(),
            })
            .collect()
    }

    pub fn failing_checks(&self) -> Vec<Value> {
        self.failing_checks_typed()
            .iter()
            .map(crate::teammate::FailingCheck::json)
            .collect()
    }

    pub fn readers(&self) -> Vec<&str> {
        self.missing
            .iter()
            .filter_map(|missing| {
                if let Missing::Reader(login) = missing {
                    Some(login.as_str())
                } else {
                    None
                }
            })
            .collect()
    }

    fn waiter(&self) -> Option<&Missing> {
        if self.state != Pr::WaitsForApproval {
            return None;
        }
        match self.missing.first() {
            Some(
                missing @ (Missing::Reader(_)
                | Missing::TeammateReviewing(_)
                | Missing::TeammateStopped(_)),
            ) => Some(missing),
            _ => None,
        }
    }

    pub fn owner_name(&self) -> String {
        if let Some(
            Missing::Reader(login)
            | Missing::TeammateReviewing(login)
            | Missing::TeammateStopped(login),
        ) = self.waiter()
        {
            return login.clone();
        }
        Owner::name_of(&self.owner).into()
    }

    pub fn say(&self) -> String {
        match self.owner_name() {
            owner if owner.is_empty() => self.word.clone(),
            owner => format!("{} · {owner}", self.word),
        }
    }

    pub fn stage_words(&self) -> String {
        match self.state {
            Pr::ChecksRunning => {
                if self.pic.checks.pending > 0 {
                    format!("{} running", plural(self.pic.checks.pending, "check"))
                } else if !self.pic.missing_checks.is_empty() {
                    format!("waiting on {}", self.pic.missing_checks.join(", "))
                } else {
                    String::new()
                }
            }
            Pr::WaitsForApproval => {
                match self.waiter() {
                    Some(Missing::Reader(login)) => return format!("{login} to read your reply"),
                    Some(Missing::TeammateReviewing(login)) => {
                        return format!("{login} is reviewing");
                    }
                    Some(Missing::TeammateStopped(login)) => {
                        return format!(
                            "{login}'s review stopped · blocks merge until finished or dismissed"
                        );
                    }
                    _ => {}
                }
                let asks = Asks::of(self);
                let people = asks.people();
                if people.is_empty() {
                    "nobody asked yet".into()
                } else {
                    let since = asks.since(&people).map_or_else(String::new, |at| {
                        format!(" since {}", clock::month_day_time(at))
                    });
                    format!("{} asked{since}", people.len())
                }
            }
            Pr::ReadyToMerge => self
                .merge
                .held
                .as_ref()
                .map_or_else(|| "Auto-merge off".into(), |held| held.text.clone()),
            Pr::WaitingForGate => self
                .gate
                .as_ref()
                .map_or_else(String::new, |gate| gate.limit.clone()),
            _ => {
                let owner = self.owner_name();
                if owner.is_empty() || owner.eq_ignore_ascii_case(&self.word) {
                    String::new()
                } else {
                    owner
                }
            }
        }
    }

    pub fn needs_your_call(&self) -> bool {
        self.state.needs_your_call() || (self.state == Pr::MergeRefused && self.merge.refused_yours)
    }

    pub fn nothing_left(&self) -> bool {
        crate::ready::Ready::new(self).nothing_left()
    }

    pub(crate) fn last_activity(&self) -> i64 {
        match clock::parse(&self.pic.updated_at) {
            Some(updated) if self.state == Pr::CheckFailing => updated.max(self.since),
            Some(updated) => updated,
            None => self.since,
        }
    }

    pub fn open(&self) -> bool {
        !self.ended
    }

    pub fn unsettled(&self) -> u32 {
        self.pic.findings + self.items.unsettled()
    }

    pub fn found_any(&self) -> bool {
        self.pic.my_resolved > 0 || self.review.found_in_runs > 0 || self.items.any_finding()
    }

    pub fn open_findings(&self) -> u32 {
        self.unsettled() - self.items.for_you()
    }

    pub fn calls(&self) -> Vec<CardCall> {
        let comments = self
            .pic
            .threads
            .iter()
            .filter_map(|thread| {
                let said = self.said.get(&thread.id)?;
                (said.state == "your call").then_some((thread, said))
            })
            .map(|(thread, said)| {
                let label = self.pic.label(&thread.id);
                let why = if said.why.is_empty() {
                    "your session asks you"
                } else {
                    said.why.as_str()
                };
                CardCall {
                    key: format!("comment:{}:{why}", thread.id),
                    text: format!("{label} from {}: {why}", thread.by),
                    id: label,
                }
            });
        self.items
            .calls(self.since)
            .into_iter()
            .chain(comments)
            .collect()
    }

    pub fn all(conn: &Db, reg: &Registry) -> Result<Vec<Card>, Failure> {
        Self::all_on(conn, reg, &prw_pr::pictureshelf::PictureShelf::new())
    }

    pub fn all_on(
        conn: &Db,
        reg: &Registry,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Result<Vec<Card>, Failure> {
        Self::of_repos(conn, reg, shelf, |_| true)
    }

    fn read_picture(
        conn: &Db,
        key: &str,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Result<Picture, Failure> {
        let mut pic: Picture = shelf
            .kept(conn, key)
            .map(|picture| (*picture).clone())
            .unwrap_or_default();
        pic.settle_closed(conn);
        pic.read_app_draft(conn);
        pic.staged.fixes = Picture::fix_staged(conn, key)?;
        pic.private_head = PrivateHead::get(conn, key)?.and_then(|sha| sha.parse().ok());
        pic.marked = keep::Keep::on(conn)
            .note_get(PASS_MARK, key)?
            .and_then(|kept| serde_json::from_str::<Mark>(&kept).ok())
            .filter(|mark| mark.head == pic.head)
            .unwrap_or_default();
        pic.same_heads = Picture::same_heads_of(conn, key, pic.head_str())?;
        Ok(pic)
    }

    fn of_repos(
        conn: &Db,
        reg: &Registry,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        wanted: impl Fn(&str) -> bool,
    ) -> Result<Vec<Card>, Failure> {
        let table = reg.table(PR);
        let listed = door::KeyState::list(conn, reg, Some(ITEM))?;
        let mut cards = Vec::new();
        for kept in door::KeyState::list(conn, reg, Some(PR))? {
            let (repo, number) = PrKey::parts_of(&kept.key);
            if !wanted(repo) {
                continue;
            }
            let repo = repo.to_string();
            let pic = Self::read_picture(conn, &kept.key, shelf)?;
            let author_name = pic
                .author
                .parse::<prw_types::GitLogin>()
                .ok()
                .map(|login| keep::Keep::on(conn).name_of(&login))
                .transpose()?
                .flatten()
                .unwrap_or_else(|| pic.author.clone());
            let state = Pr::parse(&kept.state).ok_or_else(|| {
                refused(format!(
                    "{} is in {}, no state of the PR table",
                    kept.key, kept.state
                ))
            })?;
            let (word, owner) = if kept.state == LEGACY_WAITS_FOR_GITHUB {
                let state_def = pr_def(state);
                (state_def.word.to_string(), state_def.owner.word())
            } else {
                (kept.word, kept.owner)
            };
            let push = PushNotes::of(conn, &kept.key)?;
            let ended_fixes = Self::ended_fixes(conn, &kept.key)?;
            let fix_starts = (!ended_fixes.is_empty())
                .then_some(tally(ended_fixes.len()))
                .or(Self::fix_starts(conn, &kept.key)?);
            let stopped_left = if state == Pr::Stopped {
                keep::Keep::on(conn)
                    .note_get(STOPPED_FROM, &kept.key)?
                    .and_then(|id| Pr::parse(&id))
            } else {
                None
            };
            let gate = if state == Pr::WaitingForGate {
                PrGate::read(conn, &kept.key)?
            } else {
                None
            };
            cards.push(Card {
                hand: None,
                missing: Vec::new(),
                stopped_left,
                gate,
                questions: Self::blocking_questions(conn, pic.ticket.as_ref()),
                said: Self::said(conn, &kept.key, &pic.threads, &push.pushed)?,
                review: ReviewNotes::of(conn, &kept.key, pic.ticket.as_ref(), pic.head_str())?,
                merge: MergeNotes::of(conn, &kept.key, &pic, shelf)?,
                asking: AskNotes::of(conn, &kept.key)?,
                items: Items::of(conn, &kept.key, &listed)?,
                author_name,
                level: "",
                level_why: String::new(),
                auto_review: PrAuto::default(),
                fix_starts,
                fix_fault: None,
                ended_fixes,
                repo,
                number,
                ended: table
                    .and_then(|t| t.state(&kept.state))
                    .is_some_and(|s| s.end),
                since: clock::parse(&kept.since).unwrap_or(0),
                read_at: Self::picture_at(conn, &kept.key),
                state,
                word,
                owner,
                parked: kept.parked,
                why: kept.why,
                auto_fix: keep::Keep::on(conn)
                    .switch(&kept.key, "auto_fix")?
                    .unwrap_or(false),
                key: kept.key,
                pic,
                push,
            });
        }
        Ok(cards)
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn all_in_calls() -> usize {
        ALL_IN_CALLS.get()
    }

    pub fn all_in(conn: &Db, reg: &Registry, state_dir: &StateDir) -> Result<Vec<Card>, Failure> {
        Self::all_in_with(
            conn,
            reg,
            state_dir,
            &prw_pr::pictureshelf::PictureShelf::new(),
        )
    }

    pub fn all_in_with(
        conn: &Db,
        reg: &Registry,
        state_dir: &StateDir,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Result<Vec<Card>, Failure> {
        #[cfg(any(test, feature = "mocks"))]
        ALL_IN_CALLS.set(ALL_IN_CALLS.get() + 1);
        let settings = Settings::of(state_dir);
        let watched = settings.watched();
        let mut cards = Self::of_repos(conn, reg, shelf, |repo| {
            watched.iter().any(|one| one.name.as_str() == repo)
        })?;
        let auto_fix = settings.auto_fix();
        let look =
            Look::new(conn, reg, state_dir, &settings, clock::now()).with_pictures(shelf.clone());
        for card in &mut cards {
            if card.pic.mine && card.state != Pr::Merged {
                card.missing = Missing::of(&look.picture(&card.key)?);
            }
            card.auto_review =
                PrAuto::of(conn, &settings, &card.key, &card.pic.author, card.pic.mine);
            card.pic.staged.hold_push = StagedFlags::held(settings.auto_push(), card.push.auto);
            let level =
                prw_settings::level::Level::of_pr_in(conn, &settings, &card.key, &card.pic.author);
            card.level = level.pass();
            card.level_why = level.why;
            card.asking.set_groups(&settings, &card.repo);
            card.review.by_itself = Self::starts_by_itself(&settings, card.auto_review, &card.pic);
            HoldConditions::link(&mut card.merge.conditions, &watched);
            let fix = FixOwner::of(conn, auto_fix);
            if let Some(who) = fix.waits_on(&card.key, card.state.id(), card.since) {
                card.owner = who;
            } else if card.state == Pr::Fixing {
                card.fix_fault = fix.mac_fault(&card.key, card.since)?;
            }
        }
        Ok(cards)
    }

    pub(crate) fn private_review_coming(&self) -> bool {
        self.auto_review.on
            && !self.pic.reviewed()
            && self.review.note.queued.is_none()
            && self.review.note.background.is_none()
            && self.review.note.not_started.is_none()
    }

    pub(crate) fn starts_by_itself(settings: &Settings, auto: PrAuto, pic: &Picture) -> bool {
        auto.on
            && settings
                .review_max_lines()
                .is_none_or(|max| pic.size <= max)
    }

    fn ended_fixes(conn: &Db, key: &str) -> Result<Vec<EndedFix>, Failure> {
        Ok(keep::Keep::on(conn)
            .ended_fixes(key)?
            .into_iter()
            .map(|(id, ended_at)| EndedFix {
                id: id.to_string(),
                ended_at,
            })
            .collect())
    }

    fn fix_starts(conn: &Db, key: &str) -> Result<Option<u32>, Failure> {
        let under = format!("fix-{key}-");
        Ok(keep::Keep::on(conn)
            .notes_under(FIX_STARTED, &under)?
            .into_iter()
            .filter_map(|(job, count)| {
                Some((
                    job.strip_prefix(&under)?.parse::<u64>().ok()?,
                    count.parse().ok()?,
                ))
            })
            .max_by_key(|(version, _)| *version)
            .map(|(_, count)| count))
    }

    fn picture_at(conn: &Db, key: &str) -> i64 {
        keep::Keep::on(conn)
            .picture_at(PR, key)
            .ok()
            .flatten()
            .unwrap_or(0)
    }

    fn said(
        conn: &Db,
        key: &str,
        threads: &[Thread],
        pushed: &Value,
    ) -> Result<BTreeMap<String, ThreadSaid>, Failure> {
        let mut found = BTreeMap::new();
        let mut lasts = None;
        for thread in threads {
            let at = format!("{key}/{}", thread.id);
            let Some(said) = keep::Keep::on(conn).note_get("said", &at)? else {
                continue;
            };
            let (word, why) = said.split_once(": ").unwrap_or((&said, ""));
            if lasts.is_none() {
                lasts = Some(keep::Replies::on(conn).lasts(key)?);
            }
            let reply = lasts.as_ref().and_then(|found| found.get(&thread.id));
            let state = reply.map(|last| last.state);
            let posted = reply
                .filter(|last| last.state == keep::Say::Posted)
                .map(|last| clock::stamp(last.since));
            let carried = pushed["ids"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(thread.id.as_str())));
            found.insert(
                thread.id.clone(),
                ThreadSaid {
                    state: word.to_string(),
                    why: why.to_string(),
                    reply: reply
                        .map(|last| last.reply.body.clone())
                        .unwrap_or_default(),
                    posted,
                    pushed: pushed["sha"]
                        .as_str()
                        .filter(|_| carried)
                        .map(str::to_string),
                    unsure: state == Some(keep::Say::Unsure),
                },
            );
        }
        Ok(found)
    }

    fn blocking_questions(conn: &Db, ticket: Option<&TicketKey>) -> Vec<String> {
        let Some(ticket) = ticket else {
            return Vec::new();
        };
        keep::Keep::on(conn)
            .note_get(QUESTIONS, ticket.as_str())
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Vec<Value>>(&text).ok())
            .unwrap_or_default()
            .iter()
            .filter(|one| {
                !matches!(one["blocks"].as_str(), None | Some("" | "none"))
                    && one["answer"].is_null()
                    && one["decided"].is_null()
            })
            .map(|one| one["for"].as_str().unwrap_or_default().to_string())
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/card.rs"]
mod tests;
