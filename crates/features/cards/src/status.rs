use crate::cardthread::CardThread;
use prw_answers::cardsessions::LiveSession;
use prw_answers::mineparts::MainCi;
use prw_answers::myprs::TicketClaim;
use prw_answers::recent::Doer;
use prw_answers::slices::TimelineEntry;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::table::Owner;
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
use crate::items::{CardCall, HandedChange};
use crate::merged;
use crate::mergeline::MergeLineState;
use crate::owncard::{OwnCard, OwnCardBuild, OwnReview, OwnStageStep};
use crate::pagestate::PageState;
use crate::place::Place;
use crate::push_notes::{ConflictPart, RebasePart};
use crate::ready::ReadyState;
use crate::recent::Recent;
use crate::reviewers::ReviewersRow;
use crate::tag::Tag;
use crate::teammate::{BehindMain, RepoState, TeammateCard};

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

struct SharedFacts<'a> {
    repo: &'a str,
    number: prw_types::PrNumber,
    title: &'a str,
    url: &'a str,
    branch: &'a str,
    head: &'a str,
    lines: u32,
    flags: crate::teammate::CardFlags,
    author: &'a str,
    author_name: &'a str,
    ticket: Option<&'a str>,
    ci: &'a crate::teammate::CiSummary,
    behind_main: Option<&'a BehindMain>,
    rebase: Value,
    merge_state: &'a str,
    missing_checks: &'a [String],
    review_decision: crate::teammate::ReviewDecision,
    state: prw_pr::pr::Pr,
    state_word: &'a str,
    owner: &'a str,
    state_name: &'a str,
    created_at: Option<&'a str>,
    since: i64,
    active_at: Option<i64>,
    why: &'a str,
    last_read: Option<i64>,
    note: &'a prw_answers::reviewnote::ReviewCardNote,
    changes_url: Option<&'a str>,
    stale_main: Option<&'a prw_pr::picture::StaleMain>,
    stopped: Value,
    sessions: &'a prw_answers::cardsessions::CardSessions,
    run: &'a prw_answers::cardrun::CardRunState,
}

macro_rules! shared_facts {
    ($pr:expr, $rebase:expr, $stopped:expr) => {
        SharedFacts {
            repo: &$pr.repo,
            number: $pr.number,
            title: &$pr.title,
            url: &$pr.url,
            branch: &$pr.branch,
            head: &$pr.head,
            lines: $pr.lines,
            flags: $pr.flags,
            author: &$pr.author,
            author_name: &$pr.author_name,
            ticket: $pr.ticket.as_deref(),
            ci: &$pr.ci,
            behind_main: $pr.behind_main.as_ref(),
            rebase: $rebase,
            merge_state: &$pr.merge_state,
            missing_checks: &$pr.missing_checks,
            review_decision: $pr.review_decision,
            state: $pr.state,
            state_word: &$pr.state_word,
            owner: &$pr.owner,
            state_name: &$pr.state_name,
            created_at: $pr.created_at.as_deref(),
            since: $pr.since,
            active_at: $pr.active_at,
            why: &$pr.why,
            last_read: $pr.last_read,
            note: &$pr.note,
            changes_url: $pr.changes_url.as_deref(),
            stale_main: $pr.stale_main.as_ref(),
            stopped: $stopped,
            sessions: &$pr.sessions,
            run: &$pr.run,
        }
    };
}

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

    fn steps(
        conn: &Db,
        reg: &Registry,
        ticket: Option<&prw_types::TicketKey>,
    ) -> Result<Vec<OwnStageStep>, Failure> {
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
                OwnStageStep {
                    name,
                    state,
                    words: said.to_string(),
                }
            })
            .collect())
    }

    pub(crate) fn own_json(pr: &OwnCard) -> Value {
        let mut card_json = Self::own_facts(pr);
        let extra = Self::own_extra(pr);
        card_json
            .as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(extra.as_object().cloned().unwrap_or_default()));
        if let Some(lock) = &pr.run.lock {
            card_json["lock"] = lock.json();
        }
        if pr.ticket_claim.is_some() || pr.mine_state.is_some() {
            card_json["ticketClaim"] = pr
                .ticket_claim
                .as_ref()
                .map_or(Value::Null, TicketClaim::json);
        }
        if let Some(state) = &pr.mine_state {
            card_json["mineState"] = state.json();
            card_json["mineSteps"] = json!(pr.mine_steps);
            card_json["mineFold"] = serde_json::to_value(&pr.mine_fold).unwrap_or(Value::Null);
        }
        card_json
    }

    fn shared_facts(shared: &SharedFacts<'_>) -> Value {
        let mut background = shared.note.background_json();
        if let Some(provider) = &shared.sessions.provider {
            provider.write_into(&mut background);
        }
        if let Some(progress) = &shared.run.progress {
            if background.is_object() {
                background["progress"] = progress.json();
            }
        }
        let reviewed = shared
            .run
            .reviewed
            .as_ref()
            .map_or(Value::Null, prw_answers::cardrun::ReviewedRun::json);
        let past = shared
            .sessions
            .past
            .as_ref()
            .map_or(Value::Null, |past| past.json(&reviewed));
        let live: Vec<Value> = shared.sessions.live.iter().map(LiveSession::json).collect();
        let ci = json!({
            "state": shared.ci.state.as_str(),
            "failing": shared.ci.failing.iter().map(crate::teammate::FailingCheck::json).collect::<Vec<_>>(),
            "pending": shared.ci.pending,
            "passed": shared.ci.passed,
            "runningChecks": shared.ci.running_checks.iter().map(|name| json!({"name": name, "required": true})).collect::<Vec<_>>(),
        });
        json!({
            "repo": shared.repo,
            "number": shared.number,
            "title": shared.title,
            "url": shared.url,
            "branch": shared.branch,
            "head": shared.head,
            "lines": shared.lines,
            "draft": shared.flags.draft,
            "author": shared.author,
            "authorName": shared.author_name,
            "ticket": shared.ticket,
            "ci": ci,
            "behindMain": shared.behind_main.map(BehindMain::json),
            "rebase": shared.rebase,
            "mergeState": shared.merge_state,
            "missingChecks": shared.missing_checks,
            "reviewDecision": shared.review_decision.as_str(),
            "state": shared.state.id(),
            "stateWord": shared.state_word,
            "owner": shared.owner,
            "stateName": shared.state_name,
            "createdAt": shared.created_at,
            "since": clock::stamp(shared.since),
            "activeAt": shared.active_at.map(clock::stamp),
            "parked": shared.flags.parked,
            "why": shared.why,
            "stale": false,
            "lastRead": shared.last_read.map(clock::stamp),
            "queued": shared.note.queued_json(),
            "background": background,
            "notStarted": shared.note.not_started_json(),
            "claim": null,
            "past": past,
            "live": live,
            "changesUrl": shared.changes_url,
            "staleMain": shared.stale_main,
            "stopped": shared.stopped,
        })
    }

    fn own_facts(pr: &OwnCard) -> Value {
        let rebase = pr.rebase.as_ref().map_or(Value::Null, RebasePart::json);
        let stopped = pr.stopped.as_ref().map_or(
            Value::Null,
            |stopped| json!({"left": stopped.left, "leftWord": stopped.left_word}),
        );
        let mut out = Self::shared_facts(&shared_facts!(pr, rebase, stopped));
        out["pass"] = pr.pass.as_ref().map_or(
            Value::Null,
            |pass| json!({"state": pass.state, "since": pass.since}),
        );
        out["autoReview"] = pr.auto_review.as_ref().map_or(
            Value::Null,
            |auto| json!({"on": auto.on, "words": auto.words}),
        );
        out["mergeAfter"] = pr.merge_after.as_ref().map_or(Value::Null, |line| {
            json!({
                "lead": line.lead, "key": line.key, "url": line.url,
                "rest": line.rest, "text": line.text, "hover": line.hover,
            })
        });
        out["myOpenThreads"] = json!(pr.my_open_threads);
        out
    }

    fn own_extra(pr: &OwnCard) -> Value {
        let thread = pr
            .thread
            .as_ref()
            .map_or_else(|| json!({"owners": [], "tell": null}), CardThread::json);
        let solve = pr
            .sessions
            .solve
            .as_ref()
            .map(|solve| json!({"who": solve.who, "at": solve.at}));
        json!({
            "commits": pr.commits,
            "review": pr.review.as_ref().map(OwnReview::json),
            "current": pr.current,
            "edited": pr.edited,
            "changedSince": pr.changed_since,
            "startsByItself": pr.starts_by_itself,
            "ready": pr.ready.as_ref().map(ReadyState::json),
            "thread": thread,
            "calls": pr.calls.iter().map(CardCall::json).collect::<Vec<_>>(),
            "handed": pr.handed.iter().map(HandedChange::json).collect::<Vec<_>>(),
            "staged": pr.own_flags.staged,
            "endedFix": pr.ended_fix.iter().map(|fix| json!({
                "id": fix.id,
                "endedAt": fix.ended_at,
            })).collect::<Vec<_>>(),
            "merge": pr.merge.as_ref().map(MergeLineState::json),
            "autoFix": {"on": pr.own_flags.auto_fix},
            "fixPush": pr.fix_push.json(),
            "conflict": pr.conflict.as_ref().map(ConflictPart::json),
            "fork": pr.own_flags.fork,
            "can": {"solve": pr.can.solve, "rebase": pr.can.rebase},
            "settle": pr.settle.json(),
            "solve": solve,
            "wait": pr.wait.json(),
            "fromReviewers": pr.from_reviewers.json(),
            "steps": pr.steps.iter().map(OwnStageStep::json).collect::<Vec<_>>(),
            "reviewers": pr.reviewers.as_ref().map(ReviewersRow::to_json),
            "mine": true,
            "hand": pr.hand,
        })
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
        Self::shared_facts(&shared_facts!(pr, pr.rebase.clone(), json!(pr.stopped)))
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
        mine_cards: &mut Vec<(Option<i64>, OwnCard)>,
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
                Some(card.last_activity()),
                OwnCard::from_card(OwnCardBuild {
                    card,
                    host,
                    repo: repo.repo.as_str(),
                    last_read,
                    steps,
                    auto_merge,
                    by_itself: card.private_review_coming(),
                }),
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
        let mut mine_cards: Vec<(Option<i64>, OwnCard)> = Vec::new();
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
        let title = setup
            .as_object()
            .and_then(|map| map.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("PR Watch")
            .to_string();
        let mine_review = setup
            .as_object()
            .and_then(|map| map.get("auto_review"))
            .and_then(Value::as_object)
            .and_then(|map| map.get("mine"))
            .and_then(Value::as_object)
            .and_then(|map| map.get("on"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        Ok(PageState {
            header,
            repos,
            my_prs: mine_cards.into_iter().map(|(_, card)| card).collect(),
            title,
            now,
            auto_fix: switch_on(&setup, "auto_fix", true),
            auto_push: switch_on(&setup, "auto_push", true),
            mine_review,
            merged: merged_prs,
            timeline,
            update: None,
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
                    let own = OwnCard::from_card(OwnCardBuild {
                        card,
                        host,
                        repo: name,
                        last_read: None,
                        steps,
                        auto_merge,
                        by_itself: card.private_review_coming(),
                    });
                    Shown::own_json(&own)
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
    setup
        .as_object()
        .and_then(|map| map.get("repos"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|entry| {
            entry
                .as_object()
                .and_then(|map| map.get("repo"))
                .and_then(Value::as_str)
                == Some(repo)
        })
        .and_then(|entry| {
            entry
                .as_object()
                .and_then(|map| map.get("auto_review"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(true)
}

fn switch_on(setup: &Value, name: &str, default: bool) -> bool {
    setup
        .as_object()
        .and_then(|map| map.get(name))
        .and_then(Value::as_object)
        .and_then(|map| map.get("on"))
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

pub(crate) const CHECK_PRESETS: [i64; 6] = [0, 60, 300, 900, 1800, 3600];

#[cfg(test)]
#[path = "tests/status.rs"]
mod tests;
