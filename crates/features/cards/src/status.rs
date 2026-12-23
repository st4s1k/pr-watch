use prw_answers::cardsessions::LiveSession;
use prw_answers::mineparts::MainCi;
use prw_answers::recent::Doer;
use prw_answers::slices::TimelineEntry;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::table::Owner;
use prw_pr::picture::Picture;
use prw_pr::pr::def;
use prw_pr::presses;
use prw_settings::actions::interval_text;
use prw_settings::file::ConfigFile;
use prw_store::door;
use prw_store::loginnote::LoginNote;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::card::Card;
use crate::deploys::Deploys;
use crate::github::{self, Failing, GithubKind};
use crate::items::{CardCall, FixedFinding, HandedChange, ListedFinding};
use crate::merged;
use crate::mergeline::MergeLine;
use crate::pagestate::PageState;
use crate::place::Place;
use crate::ready::Ready;
use crate::recent::Recent;
use crate::reviewers::ReviewersRow;
use crate::reviewlinks::ReviewLinks;
use crate::tag::Tag;
use crate::team::Team;
use crate::teammate::{BehindMain, CiState, RepoState, ReviewDecision, TeammateCard};

fn behind_main(pic: &Picture) -> Value {
    BehindMain::of(pic).map_or(Value::Null, |behind| behind.json())
}

struct Timeline;

impl Timeline {
    const LINES: usize = 80;

    fn of(
        conn: &Db,
        reg: &Registry,
        cards: &[Card],
        watched: &[prw_types::settings::Repo],
    ) -> Result<Vec<TimelineEntry>, Failure> {
        Ok(door::MoveRow::newest_first(conn, Self::LINES)?
            .iter()
            .map(|row| {
                let repo = PrKey::repo_of(&row.key).unwrap_or(&row.key);
                let mut kind = "event";
                let mut url = None;
                let mut author = None;
                if row.tbl == prw_pr::engine::PR {
                    kind = Recent::kind_of(&row.event, &row.from);
                    let (_, number) = PrKey::parts_of(&row.key);
                    url = watched
                        .iter()
                        .find(|one| one.name.as_str() == repo)
                        .map(|one| one.pr_url(number));
                    let card = cards
                        .iter()
                        .find(|card| card.key == row.key)
                        .filter(|card| !card.pic.mine);
                    if let (Some(card), "new" | "push") = (card, kind) {
                        let name = &card.author_name;
                        author = Some(Doer {
                            login: card.pic.author.clone(),
                            name: (!name.is_empty()).then(|| name.clone()),
                            said: false,
                        });
                    }
                }
                TimelineEntry {
                    at: row.at.clone(),
                    kind: kind.to_string(),
                    text: Recent::said(row, reg.table(&row.tbl)),
                    repo: repo.to_string(),
                    url,
                    author,
                }
            })
            .collect())
    }
}

const STEP: &str = "step";
const STAGES: [(&str, &[&str]); 5] = [
    ("Read", &["read"]),
    ("Plan", &["plan", "plan_ready"]),
    ("Build", &["build"]),
    ("Test", &["test"]),
    ("PR", &["pr"]),
];

pub(crate) struct Shown<'a> {
    card: &'a Card,
    host: &'a str,
    repo: &'a str,
    last_read: Option<i64>,
}

impl<'a> Shown<'a> {
    pub(crate) fn new(card: &'a Card, host: &'a str, repo: &'a str) -> Self {
        Self {
            card,
            host,
            repo,
            last_read: None,
        }
    }

    fn with_last_read(mut self, at: Option<i64>) -> Self {
        self.last_read = at;
        self
    }

    fn steps(
        conn: &Db,
        reg: &Registry,
        ticket: Option<&prw_types::TicketKey>,
    ) -> Result<Vec<Value>, Failure> {
        let (Some(table), Some(ticket)) = (reg.table(STEP), ticket) else {
            return Ok(Vec::new());
        };
        let Some(kept) = door::Kept::read(conn, STEP, ticket.as_str())? else {
            return Ok(Vec::new());
        };
        let at = STAGES
            .iter()
            .position(|(_, states)| states.contains(&kept.state.as_str()));
        let def = table.state(&kept.state);
        let owner = def.map_or(Owner::Nobody, |state| state.owner);
        let words = def.map_or("", |state| state.word);
        Ok(STAGES
            .iter()
            .enumerate()
            .map(|(n, (name, _))| {
                let (state, said) = match at {
                    None => ("done", ""),
                    Some(at) if n < at => ("done", ""),
                    Some(at) if n == at => (if owner == Owner::You { "you" } else { "run" }, words),
                    Some(_) => ("wait", ""),
                };
                json!({"name": name, "state": state, "words": said})
            })
            .collect())
    }

    fn facts(&self) -> Value {
        let card = self.card;
        let pic = &card.pic;
        let url = format!("https://{}/{}/pull/{}", self.host, self.repo, card.number);
        let ci = CiState::of(pic).as_str();
        json!({
            "repo": card.repo, "number": card.number, "title": pic.title, "url": url, "branch": pic.branch,
            "head": pic.head_str(), "lines": pic.size, "draft": pic.flags.draft, "author": pic.author, "authorName": card.author_name,
            "ticket": pic.ticket.as_ref().map(prw_types::TicketKey::as_str),
            "ci": {"state": ci, "failing": card.failing_checks(), "pending": pic.checks.pending, "passed": pic.checks.passed,
                   "runningChecks": pic.checks.running.iter().map(|name| json!({"name": name, "required": true})).collect::<Vec<_>>()},
            "behindMain": behind_main(pic), "rebase": card.push.rebase_part(pic.head_str()),
            "mergeState": pic.merge_state, "missingChecks": pic.missing_checks,
            "reviewDecision": ReviewDecision::of(pic).as_str(),
            "state": card.state.id(), "stateWord": card.word, "owner": card.owner_name(), "stateName": card.say(),
            "createdAt": (!pic.created_at.is_empty()).then_some(&pic.created_at),
            "since": clock::stamp(card.since), "activeAt": clock::stamp(card.last_activity()), "parked": card.parked, "why": card.why,
            "stale": false, "lastRead": self.last_read.map(clock::stamp),
            "queued": card.review.note.queued_json(), "background": card.review.note.background_json(), "notStarted": card.review.note.not_started_json(),
            "claim": null, "past": null, "live": [], "changesUrl": (!pic.changes_url.is_empty()).then_some(&pic.changes_url),
            "staleMain": pic.stale_main,
            "stopped": card.stopped_left.map(|left| json!({"left": left.id(), "leftWord": def(left).word})),
            "pass": card.review.pass_state.as_ref().map(|(state, since)| json!({"state": state, "since": since})),
            "autoReview": card.auto_review.json(), "mergeAfter": card.merge.merge_after_line(pic),
            "myOpenThreads": pic.findings,
        })
    }

    fn review_part(&self, findings: &[ListedFinding]) -> Value {
        let card = self.card;
        let pic = &card.pic;
        let head = [&pic.private_head, &pic.ended_head]
            .into_iter()
            .flatten()
            .next();
        if head.is_none() && card.review.reviewed_at.is_empty() && findings.is_empty() {
            return Value::Null;
        }
        let reviewed = head.map(ToString::to_string).unwrap_or_default();
        let last = card.review.last_pass.as_ref();
        let is_new = |id: &str| last.is_some_and(|pass| pass.new.iter().any(|one| one == id));
        let closed =
            |row: &FixedFinding| last.is_none_or(|pass| pass.fixed.iter().any(|id| id == &row.id));
        let links = ReviewLinks::of(self.host, self.repo, &reviewed);
        let findings: Vec<Value> = findings
            .iter()
            .cloned()
            .map(|mut row| {
                if is_new(&row.id) {
                    row.since = Some("new".into());
                }
                row.link = links.url_for(row.file.as_deref(), row.line);
                row.json()
            })
            .collect();
        let fixed: Vec<Value> = card
            .items
            .fixed()
            .into_iter()
            .filter(closed)
            .map(|mut row| {
                row.link = links.url_for(row.file.as_deref(), row.line);
                row.json()
            })
            .collect();
        let mut shown = json!({
            "findings": findings, "summary": card.review.summary, "head": head, "fixed": fixed, "carried": card.push.carried(pic.head_str()),
            "reviewedAt": (!card.review.reviewed_at.is_empty()).then_some(&card.review.reviewed_at),
            "ticket": pic.ticket.as_ref().map(prw_types::TicketKey::as_str),
            "noTicket": pic.ticket.is_none(),
        });
        if let Some(pass) = last.filter(|pass| !pass.previous.is_empty()) {
            shown["previousHead"] = json!(pass.previous);
            shown["recheck"] = json!(pass.recheck);
        }
        card.review.criteria_into(&mut shown);
        shown["acs"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .for_each(|row| links.add(row));
        shown
    }

    pub(crate) fn mine(&self, steps: &[Value], auto: bool, by_itself: bool) -> Value {
        let card = self.card;
        let pic = &card.pic;
        let mut card_json = self.facts();
        let calls: Vec<Value> = card.calls().iter().map(CardCall::json).collect();
        let handed: Vec<Value> = card.items.handed().iter().map(HandedChange::json).collect();
        let extra = json!({
            "commits": (pic.commits > 0).then_some(pic.commits),
            "review": self.review_part(&card.items.listed()), "current": pic.reviewed(), "edited": false,
            "changedSince": (!card.review.changed_since.is_empty()).then_some(&card.review.changed_since), "startsByItself": by_itself, "ready": Ready::new(card).json(),
            "thread": {"owners": [], "tell": null}, "calls": calls, "handed": handed, "staged": pic.staged.fixes,
            "endedFix": card.ended_fixes.iter().map(|fix| json!({
                "id": fix.id,
                "endedAt": (fix.ended_at > 0).then(|| clock::stamp(fix.ended_at)),
            })).collect::<Vec<_>>(),
            "merge": MergeLine::new(card).json(auto, card_json["url"].as_str().unwrap_or("")), "autoFix": json!({"on": card.auto_fix}), "fixPush": card.push.line(card.state, pic.head_str(), pic.staged.hold_push),
            "conflict": card.push.conflict_part(pic.head_str()), "fork": pic.branch_state.fork,
            "can": {"solve": presses::solve(card.state, pic).is_ok(), "rebase": presses::rebase_now(card.state, pic).is_ok()},
            "settle": card.items.settle(pic).json(), "solve": null, "wait": card.merge.wait(pic.ticket.as_ref()),
            "fromReviewers": Team::new(card).json(), "steps": steps,
            "reviewers": ReviewersRow::of(card, clock::now()).json(),
            "mine": true, "hand": card.hand,
        });
        card_json
            .as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(extra.as_object().cloned().unwrap_or_default()));
        card_json
    }

    fn theirs(&self) -> Value {
        let pr = TeammateCard::from_card(self.card, self.host, self.repo, self.last_read);
        Self::theirs_json(&pr)
    }

    pub(crate) fn theirs_json(pr: &TeammateCard) -> Value {
        let mut card_json = Self::theirs_facts(pr);
        let extra = Self::theirs_extra(pr);
        card_json
            .as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(extra.as_object().cloned().unwrap_or_default()));
        if let Some(solve) = &pr.sessions.solve {
            card_json["solve"] = json!({"who": solve.who, "at": solve.at});
        }
        card_json
    }

    fn theirs_facts(pr: &TeammateCard) -> Value {
        let mut background = pr.note.background_json();
        if let Some(provider) = &pr.sessions.provider {
            provider.write_into(&mut background);
        }
        if let Some(progress) = &pr.run.progress {
            if background.is_object() {
                background["progress"] = progress.json();
            }
        }
        let reviewed = pr
            .run
            .reviewed
            .as_ref()
            .map_or(Value::Null, prw_answers::cardrun::ReviewedRun::json);
        let past = pr
            .sessions
            .past
            .as_ref()
            .map_or(Value::Null, |past| past.json(&reviewed));
        let live: Vec<Value> = pr.sessions.live.iter().map(LiveSession::json).collect();
        json!({
            "repo": pr.repo,
            "number": pr.number,
            "title": pr.title,
            "url": pr.url,
            "branch": pr.branch,
            "head": pr.head,
            "lines": pr.lines,
            "draft": pr.flags.draft,
            "author": pr.author,
            "authorName": pr.author_name,
            "ticket": pr.ticket,
            "ci": {
                "state": pr.ci.state.as_str(),
                "failing": pr.ci.failing.iter().map(crate::teammate::FailingCheck::json).collect::<Vec<_>>(),
                "pending": pr.ci.pending,
                "passed": pr.ci.passed,
                "runningChecks": pr.ci.running_checks.iter().map(|name| json!({"name": name, "required": true})).collect::<Vec<_>>(),
            },
            "behindMain": pr.behind_main.as_ref().map(BehindMain::json),
            "rebase": pr.rebase,
            "mergeState": pr.merge_state,
            "missingChecks": pr.missing_checks,
            "reviewDecision": pr.review_decision.as_str(),
            "state": pr.state.id(),
            "stateWord": pr.state_word,
            "owner": pr.owner,
            "stateName": pr.state_name,
            "createdAt": pr.created_at,
            "since": clock::stamp(pr.since),
            "activeAt": pr.active_at.map(clock::stamp),
            "parked": pr.flags.parked,
            "why": pr.why,
            "stale": false,
            "lastRead": pr.last_read.map(clock::stamp),
            "queued": pr.note.queued_json(),
            "background": background,
            "notStarted": pr.note.not_started_json(),
            "claim": null,
            "past": past,
            "live": live,
            "changesUrl": pr.changes_url,
            "staleMain": pr.stale_main,
            "stopped": pr.stopped,
        })
    }

    fn theirs_extra(pr: &TeammateCard) -> Value {
        let lock = pr
            .run
            .lock
            .as_ref()
            .map_or(Value::Null, prw_answers::cardrun::RunLock::json);
        json!({
            "pass": pr.pass.as_ref().map(|pass| json!({"state": pass.state, "since": pass.since})),
            "autoReview": pr.auto_review.as_ref().map(|auto| json!({"on": auto.on, "words": auto.words})),
            "mergeAfter": pr.merge_after.as_ref().map(|line| json!({
                "lead": line.lead, "key": line.key, "url": line.url, "rest": line.rest, "text": line.text, "hover": line.hover,
            })),
            "myOpenThreads": pr.my_open_threads,
            "section": pr.section.id(),
            "tag": pr.tag.map(Tag::json),
            "needsYou": pr.needs_you,
            "move": pr.can_move,
            "reason": pr.reason,
            "lock": lock,
            "liveLock": pr.live_lock,
            "readyAt": pr.ready_at,
            "level": pr.level,
            "levelWhy": pr.level_why,
            "approvalDropped": pr.approval_dropped,
            "stops": pr.stops,
            "base": pr.base,
            "defaultBranch": pr.default_branch,
        })
    }
}

fn host_of(host: &str) -> &str {
    if host.is_empty() {
        "github.com"
    } else {
        host
    }
}

pub struct Status<'a> {
    state_dir: &'a StateDir,
    conn: &'a prw_store::store::Db,
    reg: &'a Registry,
}

impl<'a> Status<'a> {
    pub fn of(state_dir: &'a StateDir, conn: &'a prw_store::store::Db, reg: &'a Registry) -> Self {
        Self {
            state_dir,
            conn,
            reg,
        }
    }
    fn resolve_host_login(&self, host: &str, now: i64, account: Option<&dyn GitHost>) -> String {
        if let Some(cached) = prw_core::login::LoginCache::get(host, now) {
            return cached.to_string();
        }
        let notes = LoginNote::on(self.conn);
        if let Some(kept) = notes.name(host) {
            if let Some((at, _)) = notes.fresh(host, now) {
                prw_core::login::LoginCache::put(host, kept.clone(), at);
            }
            return kept.to_string();
        }
        account
            .and_then(|a| prw_core::login::LoginCache::resolve(host, a, now).ok())
            .map(|login| login.to_string())
            .unwrap_or_default()
    }

    fn repo_row(
        &self,
        repo: &prw_types::settings::Repo,
        cards: &[Card],
        setup: &Value,
        auto_merge: bool,
        mine_cards: &mut Vec<(i64, Value)>,
    ) -> Result<(RepoState, Option<i64>, Option<i64>), Failure> {
        let own: Vec<&Card> = cards
            .iter()
            .filter(|card| card.repo == repo.name.as_str() && card.open())
            .collect();
        let host = host_of(&repo.host);
        let read_at = Failing::read_well(self.conn, repo.name.as_str())
            .or_else(|| own.iter().map(|card| card.read_at).max());
        let server_gone = Failing::server_gone(self.conn, host);
        let failing = Failing::of(self.conn, repo.name.as_str());
        let last_read = Failing::last_good_read(
            self.conn,
            repo.name.as_str(),
            server_gone.is_some(),
            read_at,
        );
        for card in own.iter().filter(|card| card.pic.mine) {
            let steps = Shown::steps(self.conn, self.reg, card.pic.ticket.as_ref())?;
            mine_cards.push((
                card.last_activity(),
                Shown::new(card, host, repo.repo.as_str())
                    .with_last_read(last_read)
                    .mine(&steps, auto_merge, card.private_review_coming()),
            ));
        }
        let prs: Vec<TeammateCard> = own
            .iter()
            .filter(|card| !card.pic.mine)
            .map(|card| TeammateCard::from_card(card, host, repo.repo.as_str(), last_read))
            .collect();
        let tried = failing.as_ref().map(|one| one.tried);
        let (error, error_kind, error_since) = if let Some(gone_since) = server_gone {
            let why = failing
                .as_ref()
                .map_or_else(|| format!("could not reach {host}"), |one| one.why.clone());
            (Some(why), Some(GithubKind::Offline), Some(gone_since))
        } else if let Some(one) = failing.as_ref() {
            (
                Some(one.why.clone()),
                Some(GithubKind::of(one.kind)),
                Some(one.since),
            )
        } else {
            (None, None, None)
        };
        let main_ci = prw_pr::mainred::Main::of(repo.name.as_str())
            .ci(self.conn)
            .and_then(|value| serde_json::from_value::<MainCi>(value).ok());
        let row = RepoState {
            name: repo.name.to_string(),
            host: host.to_string(),
            repo: repo.repo.to_string(),
            branch: prw_pr::mainred::BRANCH.to_string(),
            prs,
            main_ci,
            auto_review: automatic_review(setup, repo.repo.as_str()),
            waiting: read_at.is_none(),
            fetched_at: read_at,
            as_of: read_at,
            slow: Failing::is_slow(self.conn, repo.name.as_str()),
            error,
            error_kind,
        };
        Ok((row, error_since, tried))
    }

    pub fn json(
        &self,
        now: i64,
        account: Option<&dyn GitHost>,
        passed: &dyn Fn(&str) -> Vec<String>,
    ) -> Result<PageState, Failure> {
        let mut cards = Card::all_in(self.conn, self.reg, self.state_dir)?;
        for card in &mut cards {
            card.hand_with(&passed(
                card.pic
                    .ticket
                    .as_ref()
                    .map_or("", prw_types::TicketKey::as_str),
            ));
        }
        let settings = Settings::of(self.state_dir);
        let (watched, auto_merge) = (settings.watched(), settings.auto_merge());
        let setup = ConfigFile::of(self.state_dir).read_or_empty();
        let mut repos = Vec::new();
        let mut since_by_repo = Vec::new();
        let mut tried: Option<i64> = None;
        let mut mine_cards: Vec<(i64, Value)> = Vec::new();
        for repo in &watched {
            let (row, error_since, repo_tried) =
                self.repo_row(repo, &cards, &setup, auto_merge, &mut mine_cards)?;
            tried = tried.max(repo_tried);
            since_by_repo.push(error_since);
            repos.push(row);
        }
        mine_cards.sort_by_key(|(active, _)| std::cmp::Reverse(*active));
        let deploys = Deploys::of(self.conn);
        let logins: RefCell<BTreeMap<String, String>> = RefCell::new(BTreeMap::new());
        let merged_prs = merged::list(&cards, now, settings.merged_keep(), |card| {
            let repo = watched
                .iter()
                .find(|repo| repo.name.as_str() == card.repo)?;
            let host = host_of(&repo.host);
            let name = repo.repo.as_str();
            let me = repo.me.as_ref().map_or_else(
                || {
                    logins
                        .borrow_mut()
                        .entry(host.to_string())
                        .or_insert_with(|| self.resolve_host_login(host, now, account))
                        .clone()
                },
                ToString::to_string,
            );
            Some(merged::Place {
                url: format!("https://{host}/{name}/pull/{}", card.number),
                me,
                deploys: if card.pic.mine {
                    deploys.chips(&card.key)
                } else {
                    Vec::new()
                },
            })
        });
        let github = github::block(&repos, &since_by_repo, tried, now);
        let loading = !repos.is_empty() && repos.iter().all(|repo| repo.waiting);
        let timeline = Timeline::of(self.conn, self.reg, &cards, &watched)?;
        let header = crate::pageheader::PageHeader {
            configured: self.state_dir.config().is_file(),
            loading,
            config_problem: ConfigFile::of(self.state_dir).problem(),
            github,
            ..crate::pageheader::PageHeader::default()
        };
        let rest = json!({
            "title": setup["title"].as_str().unwrap_or("PR Watch"), "now": clock::stamp(now),
            "myPrs": mine_cards.into_iter().map(|(_, card)| card).collect::<Vec<_>>(),
            "limits": {"lockSlow": clock::LOCK_SLOW, "lockStuck": clock::LOCK_STUCK, "ageOld": clock::AGE_OLD},
            "autoFix": switch(&setup, "auto_fix", true), "autoPush": switch(&setup, "auto_push", true),
            "mineReview": json!({"on": setup["auto_review"]["mine"]["on"].as_bool().unwrap_or(true)}),
        });
        Ok(PageState {
            header,
            repos,
            rest,
            merged: merged_prs,
            timeline,
        })
    }

    pub fn summary(&self) -> Result<Value, Failure> {
        let cards = Card::all_in(self.conn, self.reg, self.state_dir)?;
        let interval = Settings::of(self.state_dir).check_interval();
        let open = cards.iter().filter(|card| card.open());
        let your_turn = open
            .clone()
            .filter(|card| !card.pic.mine && Place::new(card).needs_you())
            .count();
        let needs = open
            .filter(|card| card.pic.mine && card.needs_your_call())
            .count();
        Ok(json!({
            "configured": self.state_dir.config().is_file(), "off": false, "paused": false, "since": null,
            "checking": false, "critical": false,
            "interval": interval, "presets": CHECK_PRESETS.map(|seconds| json!({"seconds": seconds, "text": interval_text(seconds)})),
            "yourTurn": your_turn, "needsYou": needs, "update": null, "running": [],
        }))
    }

    pub fn public(&self) -> Result<Value, Failure> {
        let settings = Settings::of(self.state_dir);
        let (watched, auto_merge) = (settings.watched(), settings.auto_merge());
        let cards = Card::all_in(self.conn, self.reg, self.state_dir)?
            .iter()
            .filter_map(|card| -> Option<Result<Value, Failure>> {
                let repo = watched
                    .iter()
                    .find(|repo| repo.name.as_str() == card.repo)?;
                let (host, name) = (host_of(&repo.host), repo.repo.as_str());
                let mut one = if card.pic.mine {
                    let steps = match Shown::steps(self.conn, self.reg, card.pic.ticket.as_ref()) {
                        Ok(steps) => steps,
                        Err(err) => return Some(Err(err)),
                    };
                    Shown::new(card, host, name).mine(
                        &steps,
                        auto_merge,
                        card.private_review_coming(),
                    )
                } else {
                    Shown::new(card, host, name).theirs()
                };
                one["key"] = json!(card.key);
                Some(Ok(one))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(json!({"version": 1, "cards": cards}))
    }
}

fn automatic_review(setup: &Value, repo: &str) -> bool {
    setup["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["repo"] == repo)
        .and_then(|entry| entry["auto_review"].as_bool())
        .unwrap_or(true)
}

fn switch(setup: &Value, name: &str, default: bool) -> Value {
    json!({"on": setup[name]["on"].as_bool().unwrap_or(default)})
}

pub(crate) const CHECK_PRESETS: [i64; 6] = [0, 60, 300, 900, 1800, 3600];

#[cfg(test)]
#[path = "tests/status.rs"]
mod tests;
