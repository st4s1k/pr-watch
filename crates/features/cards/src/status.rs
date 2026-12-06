use prw_core::account::Account;
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Owner, Registry};
use prw_core::wire::Failure;
use prw_core::{clock, door, keep};
use prw_pr::picture::Picture;
use prw_pr::pr::def;
use prw_settings::actions::interval_text;
use prw_settings::file::ConfigFile;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::card::Card;
use crate::deploys::Deploys;
use crate::github::{self, Failing};
use crate::merged;
use crate::mergeline::MergeLine;
use crate::ready::Ready;
use crate::recent::Recent;
use crate::team::Team;
use crate::turn::Turn;

fn behind_main(pic: &Picture) -> Value {
    if !(pic.main_diff.behind_main
        || pic.main_diff.conflicts
        || pic.stale_main_red()
        || pic.behind_by > 0)
    {
        return Value::Null;
    }
    let some = |text: &str| (!text.is_empty()).then_some(text.to_string());
    json!({
        "branch": pic.base, "main": some(&pic.tip).filter(|_| pic.base_pr.get() == 0), "forked": some(&pic.forked),
        "behind": pic.behind_by, "pr": (pic.base_pr.get() > 0).then_some(pic.base_pr), "conflicts": pic.main_diff.conflicts,
        "onMain": !pic.base.is_empty() && pic.base == pic.main,
    })
}

fn starts_by_itself(setup: &Value, repo: &str, card: &Card) -> bool {
    let review = &setup["auto_review"];
    let on = |switch: &Value| switch.as_bool().unwrap_or(true);
    on(&review["on"])
        && on(&review["mine"]["on"])
        && automatic_review(setup, repo)
        && !card.pic.reviewed()
        && ["queued", "background", "notStarted"]
            .iter()
            .all(|part| card.review.note[*part].is_null())
}

struct Timeline;

impl Timeline {
    fn of(
        conn: &Connection,
        reg: &Registry,
        cards: &[Card],
        watched: &[prw_core::settings::Repo],
    ) -> Result<Vec<Value>, Failure> {
        let moves = door::MoveRow::since(conn, 0)?;
        Ok(moves
            .iter()
            .rev()
            .filter(|row| !row.refused)
            .take(80)
            .map(|row| {
                let repo = PrKey::repo_of(&row.key).unwrap_or(&row.key);
                let mut line = json!({"at": row.at, "kind": "event", "text": Recent::said(row, reg.table(&row.tbl)), "repo": repo});
                if row.tbl == prw_pr::engine::PR {
                    let kind = Recent::kind_of(&row.event, &row.from);
                    line["kind"] = json!(kind);
                    let (_, number) = PrKey::parts_of(&row.key);
                    line["url"] = json!(watched
                        .iter()
                        .find(|one| one.name.as_str() == repo)
                        .map(|one| one.pr_url(number)));
                    let card = cards.iter().find(|card| card.key == row.key).filter(|card| !card.pic.mine);
                    if let (Some(card), "new" | "push") = (card, kind) {
                        let name = &card.author_name;
                        line["author"] = json!({"login": card.pic.author, "name": (!name.is_empty()).then_some(name), "said": false});
                    }
                }
                line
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

struct Shown<'a> {
    card: &'a Card,
    host: &'a str,
    repo: &'a str,
}

impl<'a> Shown<'a> {
    fn new(card: &'a Card, host: &'a str, repo: &'a str) -> Self {
        Self { card, host, repo }
    }

    fn steps(
        conn: &Connection,
        reg: &Registry,
        ticket: Option<&prw_core::TicketKey>,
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
        let ci = match (pic.checks.total, pic.checks.failing, pic.checks.pending) {
            (0, 0, 0) => "none",
            (_, 0, 0) if !pic.checks.optional.is_empty() => "amber",
            (_, 0, 0) => "green",
            (_, 0, _) => "running",
            _ => "red",
        };
        json!({
            "repo": card.repo, "number": card.number, "title": pic.title, "url": url, "branch": pic.branch,
            "head": pic.head, "lines": pic.size, "draft": pic.flags.draft, "author": pic.author, "authorName": card.author_name,
            "ticket": pic.ticket.as_ref().map(prw_core::TicketKey::as_str),
            "ci": {"state": ci, "failing": card.failing_checks(), "pending": pic.checks.pending, "passed": pic.checks.passed},
            "behindMain": behind_main(pic), "rebase": card.push.rebase_part(&pic.head),
            "mergeState": pic.merge_state, "missingChecks": pic.missing_checks,
            "reviewDecision": if pic.approvals > 0 { "APPROVED" } else if pic.waits.iter().any(|w| w == "changes requested") { "CHANGES_REQUESTED" } else { "" },
            "state": card.state.id(), "stateWord": card.word, "owner": card.owner_name(), "stateName": card.say(),
            "createdAt": (!pic.created_at.is_empty()).then_some(&pic.created_at),
            "since": clock::stamp(card.since), "activeAt": clock::stamp(card.since), "parked": card.parked, "why": card.why,
            "stale": false, "queued": card.review.note["queued"], "background": card.review.note["background"], "notStarted": card.review.note["notStarted"],
            "claim": null, "past": null, "live": [], "changesUrl": (!pic.changes_url.is_empty()).then_some(&pic.changes_url),
            "staleMain": pic.stale_main,
            "stopped": card.stopped_left.map(|left| json!({"left": left.id(), "leftWord": def(left).word})),
            "pass": card.review.pass_state.as_ref().map(|(state, since)| json!({"state": state, "since": since})),
        })
    }

    fn review_part(&self, findings: &[Value]) -> Value {
        let card = self.card;
        let pic = &card.pic;
        let head = [&pic.private_head, &pic.ended_head]
            .into_iter()
            .find(|head| !head.is_empty());
        let mut shown = json!({
            "findings": findings, "text": "", "head": head, "fixed": card.items.fixed(), "carried": card.push.carried(&pic.head),
            "reviewedAt": (!card.review.reviewed_at.is_empty()).then_some(&card.review.reviewed_at),
            "ticket": pic.ticket.as_ref().map(prw_core::TicketKey::as_str),
        });
        card.review.criteria_into(&mut shown);
        shown
    }

    fn mine(&self, steps: &[Value], auto: bool, by_itself: bool) -> Value {
        let card = self.card;
        let pic = &card.pic;
        let mut card_json = self.facts();
        let extra = json!({
            "commits": (pic.commits > 0).then_some(pic.commits),
            "review": self.review_part(&card.items.listed()), "current": pic.reviewed(), "edited": false,
            "changedSince": (!card.review.changed_since.is_empty()).then_some(&card.review.changed_since), "startsByItself": by_itself, "ready": Ready::new(card).json(),
            "thread": {"owners": [], "tell": null}, "calls": card.calls(), "handed": card.items.handed(), "unpushed": null, "staged": pic.staged.fixes,
            "endedFix": card.ended_fixes.iter().map(|fix| json!({
                "id": fix.id,
                "endedAt": (fix.ended_at > 0).then(|| clock::stamp(fix.ended_at)),
            })).collect::<Vec<_>>(),
            "merge": MergeLine::new(card).json(auto, card_json["url"].as_str().unwrap_or("")), "autoFix": json!({"on": card.auto_fix}), "fixPush": card.push.line(card.state, &pic.head),
            "settle": card.items.settle(pic), "solve": null, "wait": card.merge.wait(pic.ticket.as_ref()),
            "fromReviewers": Team::new(card).json(), "steps": steps,
            "myOpenThreads": pic.findings, "mine": true, "hand": card.hand,
        });
        card_json
            .as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(extra.as_object().cloned().unwrap_or_default()));
        card_json
    }

    fn theirs(&self) -> Value {
        let card = self.card;
        let (pic, turn) = (&card.pic, Turn::new(card));
        let mut card_json = self.facts();
        let word = turn.word();
        let dropped = card.review.dropped.as_ref().filter(|head| {
            **head == pic.head && !pic.approved_by_me() && !pic.asks_changes_by_me()
        });
        let extra = json!({
            "turn": word, "reason": turn.reason(word), "waitingForReview": turn.base() == "me", "lock": null,
            "liveLock": card.review.lock_live || turn.lock().is_some(), "readyAt": card.review.ready_at(&pic.head), "level": card.level, "levelWhy": card.level_why,
            "approvalDropped": dropped, "stopped": card.review.stopped.as_ref().filter(|_| card.review.pass_state.as_ref().is_none_or(|(s, _)| s == "ended")),
            "quiet": turn.quiet_by_hand(), "base": pic.base, "defaultBranch": pic.main,
        });
        card_json
            .as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(extra.as_object().cloned().unwrap_or_default()));
        card_json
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
    conn: &'a prw_core::store::Connection,
    reg: &'a Registry,
}

impl<'a> Status<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        conn: &'a prw_core::store::Connection,
        reg: &'a Registry,
    ) -> Self {
        Self {
            state_dir,
            conn,
            reg,
        }
    }
    pub fn json(
        &self,
        now: i64,
        account: Option<&dyn Account>,
        passed: &dyn Fn(&str) -> Vec<String>,
    ) -> Result<Value, Failure> {
        let mut cards = Card::all_in(self.conn, self.reg, self.state_dir)?;
        for card in &mut cards {
            card.hand_with(&passed(
                card.pic
                    .ticket
                    .as_ref()
                    .map_or("", prw_core::TicketKey::as_str),
            ));
        }
        let settings = Settings::of(self.state_dir);
        let (watched, auto_merge) = (settings.watched(), settings.auto_merge());
        let setup = ConfigFile::of(self.state_dir).read_or_empty();
        let mut repos = Vec::new();
        let mut tried: Option<i64> = None;
        let mut mine_cards: Vec<((String, i64), Value)> = Vec::new();
        for repo in &watched {
            let own: Vec<&Card> = cards
                .iter()
                .filter(|card| card.repo == repo.name.as_str() && card.open())
                .collect();
            let host = host_of(&repo.host);
            let read_at = own.iter().map(|card| card.read_at).max();
            for card in own.iter().filter(|card| card.pic.mine) {
                let steps = Shown::steps(self.conn, self.reg, card.pic.ticket.as_ref())?;
                mine_cards.push((
                    (card.pic.updated_at.clone(), card.since),
                    Shown::new(card, host, repo.repo.as_str()).mine(
                        &steps,
                        auto_merge,
                        starts_by_itself(&setup, repo.repo.as_str(), card),
                    ),
                ));
            }
            let prs: Vec<Value> = own
                .iter()
                .filter(|card| !card.pic.mine)
                .map(|card| Shown::new(card, host, repo.repo.as_str()).theirs())
                .collect();
            let failing = Failing::of(self.conn, repo.name.as_str());
            tried = tried.max(failing.as_ref().map(|one| one.tried));
            repos.push(json!({
                "name": repo.name, "host": host, "repo": repo.repo, "branch": prw_pr::mainred::BRANCH, "prs": prs, "stale": false,
                "mainCi": prw_pr::mainred::Main::of(repo.name.as_str()).ci(self.conn),
                "autoReview": automatic_review(&setup, repo.repo.as_str()),
                "waiting": read_at.is_none(), "fetchedAt": read_at.map(clock::stamp), "asOf": read_at.map(clock::stamp),
                "error": failing.as_ref().map(|one| &one.why), "errorKind": failing.as_ref().map(|one| one.kind),
            }));
        }
        mine_cards.sort_by(|(a, _), (b, _)| b.cmp(a));
        let deploys = Deploys::of(self.conn);
        let logins: RefCell<BTreeMap<String, String>> = RefCell::new(BTreeMap::new());
        let merged_prs = merged::list(&cards, now, settings.merged_keep(), |card| {
            let repo = watched.iter().find(|repo| repo.name.as_str() == card.repo);
            let (host, name) = repo.map_or(("github.com", card.repo.as_str()), |repo| {
                (host_of(&repo.host), repo.repo.as_str())
            });
            let me = repo
                .map(|repo| repo.me.as_str())
                .filter(|me| !me.is_empty())
                .map_or_else(
                    || {
                        logins
                            .borrow_mut()
                            .entry(host.to_string())
                            .or_insert_with(|| {
                                keep::Keep::on(self.conn)
                                    .note_get("github_login", host)
                                    .ok()
                                    .flatten()
                                    .filter(|login| !login.trim().is_empty())
                                    .or_else(|| {
                                        account
                                            .and_then(|a| a.login(host).ok())
                                            .map(|login| login.trim().to_string())
                                            .filter(|login| !login.is_empty())
                                    })
                                    .unwrap_or_default()
                            })
                            .clone()
                    },
                    str::to_string,
                );
            merged::Place {
                url: format!("https://{host}/{name}/pull/{}", card.number),
                me,
                deploys: if card.pic.mine {
                    deploys.chips(&card.key)
                } else {
                    Value::Null
                },
            }
        });
        let github = github::block(&repos, tried);
        let loading = !repos.is_empty() && repos.iter().all(|repo| repo["waiting"] == true);
        Ok(json!({
            "configured": self.state_dir.config().is_file(), "loading": loading,
            "title": setup["title"].as_str().unwrap_or("PR Watch"), "now": clock::stamp(now),
            "github": github, "repos": repos, "myPrs": mine_cards.into_iter().map(|(_, card)| card).collect::<Vec<_>>(), "merged": merged_prs,
            "timeline": Timeline::of(self.conn, self.reg, &cards, &watched)?, "limits": {"lockSlow": clock::LOCK_SLOW, "lockStuck": clock::LOCK_STUCK, "ageOld": clock::AGE_OLD},
            "autoFix": switch(&setup, "auto_fix", true), "autoPush": switch(&setup, "auto_push", true),
            "mineReview": json!({"on": setup["auto_review"]["mine"]["on"].as_bool().unwrap_or(true)}), "autoMerge": switch(&setup, "auto_merge", false),
        }))
    }

    pub fn summary(&self) -> Result<Value, Failure> {
        let cards = Card::all_in(self.conn, self.reg, self.state_dir)?;
        let setup = ConfigFile::of(self.state_dir).read_or_empty();
        let interval = setup["check_interval"].as_i64().unwrap_or(60);
        let open = cards.iter().filter(|card| card.open());
        let your_turn = open
            .clone()
            .filter(|card| !card.pic.mine && Turn::new(card).base() == "me")
            .count();
        let needs = open
            .filter(|card| card.pic.mine && card.needs_your_call())
            .count();
        Ok(json!({
            "configured": self.state_dir.config().is_file(), "off": false, "paused": false, "since": null,
            "manual": interval == 0, "checking": false, "critical": false,
            "interval": interval, "presets": CHECK_PRESETS.map(|seconds| json!({"seconds": seconds, "text": interval_text(seconds)})),
            "yourTurn": your_turn, "needsYou": needs, "update": null, "running": [],
        }))
    }

    pub fn public(&self) -> Result<Value, Failure> {
        let settings = Settings::of(self.state_dir);
        let (watched, auto_merge) = (settings.watched(), settings.auto_merge());
        let setup = ConfigFile::of(self.state_dir).read_or_empty();
        let cards = Card::all_in(self.conn, self.reg, self.state_dir)?
            .iter()
            .map(|card| -> Result<Value, Failure> {
                let repo = watched.iter().find(|repo| repo.name.as_str() == card.repo);
                let (host, name) = repo.map_or(("github.com", card.repo.as_str()), |repo| {
                    (host_of(&repo.host), repo.repo.as_str())
                });
                let mut one = if card.pic.mine {
                    Shown::new(card, host, name).mine(
                        &Shown::steps(self.conn, self.reg, card.pic.ticket.as_ref())?,
                        auto_merge,
                        starts_by_itself(&setup, name, card),
                    )
                } else {
                    Shown::new(card, host, name).theirs()
                };
                one["key"] = json!(card.key);
                Ok(one)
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
