//! /api/status (the cards part), /api/summary and `prw cards --json`.

use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::wire::Failure;
use prw_core::{clock, door};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_settings::actions::interval_text;
use serde_json::{json, Value};

use crate::read::{self, Card};
use crate::{github, merged, steps};

fn config(state_dir: &StateDir) -> Value {
    std::fs::read_to_string(state_dir.config())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The failing required checks as the card lists them: the name, GitHub's page, when it ended and the Actions run.
fn failing(pic: &Picture) -> Vec<Value> {
    pic.checks
        .rows
        .iter()
        .map(|row| json!({"name": row.name, "required": true, "url": row.url, "at": row.at, "run": row.run()}))
        .collect()
}

/// The red line of a PR that lacks its base: the base, its short head (main's, not another PR's branch), where the
/// branch left it, how many commits it lacks and the PR whose branch the base is.
fn behind_main(pic: &Picture) -> Value {
    let red = pic
        .stale_main
        .as_ref()
        .is_some_and(|stale| stale.state == "red");
    if !(pic.behind_main || pic.conflicts || red || pic.behind_by > 0) {
        return Value::Null;
    }
    let some = |text: &str| (!text.is_empty()).then_some(text.to_string());
    json!({
        "branch": pic.base, "main": some(&pic.tip).filter(|_| pic.base_pr == 0), "forked": some(&pic.forked),
        "behind": pic.behind_by, "pr": (pic.base_pr > 0).then_some(pic.base_pr), "conflicts": pic.conflicts,
    })
}

/// One finding as the card lists it: what the private review wrote, and your mark in the box's words.
fn finding(item: &read::Item) -> Value {
    let said = |name: &str| item.detail[name].clone();
    json!({
        "id": item.id, "title": said("title"), "file": said("file"), "line": said("line"), "where": said("where"),
        "problem": said("problem"), "fix": said("fix"), "severity": said("severity"), "ac": said("ac"), "existing": said("existing"),
        "state": item.state, "mark": prw_pr::items::mark_of(&item.state), "why": item.said,
    })
}

/// Whether the check that read the card queues its private review at its end: no review of this head (a draft or a
/// card in Fixing too), none in line or running or held back, and the switches (Automatic review, the repo's own,
/// Private review) are on.
fn starts_by_itself(setup: &Value, repo: &str, card: &Card) -> bool {
    let review = &setup["auto_review"];
    let on = |switch: &Value| switch.as_bool().unwrap_or(true);
    on(&review["on"])
        && on(&review["mine"]["on"])
        && automatic_review(setup, repo)
        && !card.pic.reviewed()
        && ["queued", "background", "notStarted"]
            .iter()
            .all(|part| card.review[*part].is_null())
}

impl Card {
    /// What the last rebase did to the PR, while it is about the PR's head: a push that made this head, or a skip of it.
    fn rebase_part(&self) -> Value {
        let last = &self.rebase;
        let about = match last["state"].as_str() {
            Some("rebased") => last["newHead"] == self.pic.head,
            Some("skipped") => last["head"] == self.pic.head,
            _ => false,
        };
        if !about {
            return Value::Null;
        }
        let mut shown = last.clone();
        if let Some(fields) = shown.as_object_mut() {
            fields.retain(|name, _| !["head", "main", "newHead"].contains(&name.as_str()));
        }
        shown
    }

    /// A card's facts as the cards read them, and the owner's words.
    fn facts(&self, host: &str, repo: &str) -> Value {
        let pic = &self.pic;
        let url = format!("https://{host}/{repo}/pull/{}", self.number);
        // the page reads green, red, running and none (ui/minesay), not GitHub's words; none is no dot
        let ci = match (pic.checks.total, pic.checks.failing, pic.checks.pending) {
            (0, 0, 0) => "none",
            (_, 0, 0) => "green",
            (_, 0, _) => "running",
            _ => "red",
        };
        json!({
            "repo": self.repo, "number": self.number, "title": pic.title, "url": url, "branch": pic.branch,
            "head": pic.head, "lines": pic.size, "draft": pic.draft, "author": pic.author, "authorName": self.author_name,
            "ticket": (!pic.ticket.is_empty()).then_some(&pic.ticket),
            "ci": {"state": ci, "failing": failing(pic), "pending": pic.checks.pending},
            "behindMain": behind_main(pic), "rebase": self.rebase_part(),
            "mergeState": pic.merge_state, "missingChecks": pic.missing_checks,
            "reviewDecision": if pic.approvals > 0 { "APPROVED" } else if pic.waits.iter().any(|w| w == "changes requested") { "CHANGES_REQUESTED" } else { "" },
            "state": self.state.id(), "stateWord": self.word, "owner": self.owner_name(), "stateName": self.say(),
            "createdAt": (!pic.created_at.is_empty()).then_some(&pic.created_at),
            "since": clock::stamp(self.since), "activeAt": clock::stamp(self.since), "parked": self.parked, "why": self.why,
            "stale": false, "queued": self.review["queued"], "background": self.review["background"], "notStarted": self.review["notStarted"],
            "claim": null, "past": null, "live": [], "changesUrl": (!pic.changes_url.is_empty()).then_some(&pic.changes_url),
            "staleMain": pic.stale_main,
        })
    }

    /// The card's Auto-push switch, and its Push step's line: the push made at this head (its sha and the items it fixed),
    /// else why nothing is pushed, when the fixes wait for your push.
    fn fix_push(&self) -> Value {
        let mut push = json!({"on": self.auto_push});
        let hold = if self.state == Pr::Staged {
            Some("Fixes staged, waiting for you: Auto-push is off".to_string())
        } else if self.state == Pr::Pushing && !self.push_hold.is_empty() {
            Some(format!("Fixes staged, the push waits: {}", self.push_hold))
        } else {
            None
        };
        if let Some(says) = hold {
            push["holding"] = json!(true);
            push["says"] = json!(says);
            push["line"] = json!({"text": says, "needs": true});
        } else if !self.push_lost.is_empty() && self.push_lost == self.pic.head {
            push["line"] = json!({"text": "not pushed: pushed meanwhile", "needs": false});
        } else if let Some(sha) = self.pushed["sha"]
            .as_str()
            .filter(|sha| *sha == self.pic.head)
        {
            push["line"] = json!({
                "text": format!("pushed {}", sha.chars().take(7).collect::<String>()), "needs": false, "sha": sha,
                "ids": self.pushed["ids"], "others": [],
            });
        }
        push
    }

    /// The private review moved to the head a rebase pushed because no patch changed: the head it was on, the base and
    /// its head. Null for any other head.
    fn carried(&self) -> Value {
        let last = &self.rebase;
        let here = last["state"] == "rebased"
            && last["carried"] == true
            && last["newHead"] == self.pic.head;
        if !here {
            return Value::Null;
        }
        let short = |name: &str| {
            last[name]
                .as_str()
                .map(|sha| sha.chars().take(7).collect::<String>())
        };
        json!({"from": short("head"), "base": last["base"], "main": short("main")})
    }

    /// The private review as the card reads it: its findings, the head it read and when it ended, the findings fixed,
    /// and the ticket the PR is for. A head the review did not read is null.
    fn review_part(&self, findings: &[Value]) -> Value {
        let pic = &self.pic;
        let head = [&pic.private_head, &pic.ended_head]
            .into_iter()
            .find(|head| !head.is_empty());
        let fixed: Vec<Value> = self
        .items
        .iter()
        .filter(|item| item.kind == "finding")
        .filter(|item| ["done", "fixed locally"].contains(&prw_pr::items::mark_of(&item.state)))
        .map(|item| {
            let said = |name: &str| item.detail[name].clone();
            json!({"id": item.id, "file": said("file"), "line": said("line"), "problem": said("problem")})
        })
        .collect();
        let mut shown = json!({
            "findings": findings, "text": "", "head": head, "fixed": fixed, "carried": self.carried(),
            "reviewedAt": (!self.reviewed_at.is_empty()).then_some(&self.reviewed_at),
            "ticket": (!pic.ticket.is_empty()).then_some(&pic.ticket),
        });
        // the ticket's criteria, as the review wrote them: the page draws the rows, the heading and the ticket they are in
        for name in ["acs", "acs_from", "acs_key", "acs_numbered", "noCriteria"] {
            if !self.criteria[name].is_null() {
                shown[name] = self.criteria[name].clone();
            }
        }
        shown
    }

    /// A PR of yours: its steps, ready lines, findings, threads, teammates' comments and what it waits for. `by_itself`:
    /// the check that read it starts its review.
    fn mine(
        &self,
        host: &str,
        repo: &str,
        (steps, auto, by_itself): (Vec<Value>, bool, bool),
    ) -> Value {
        let mut card_json = self.facts(host, repo);
        let findings: Vec<Value> = self
            .items
            .iter()
            .filter(|item| item.kind == "finding")
            .map(finding)
            .collect();
        let extra = json!({
            "commits": (self.pic.commits > 0).then_some(self.pic.commits),
            "review": self.review_part(&findings), "current": self.pic.reviewed(), "edited": false,
            "changedSince": (!self.changed_since.is_empty()).then_some(&self.changed_since), "startsByItself": by_itself, "ready": self.ready(),
            "thread": {"owners": [], "tell": null}, "calls": self.calls(), "handed": self.handed(), "unpushed": null,
            "merge": self.line(auto), "autoFix": json!({"on": self.auto_fix}), "fixPush": self.fix_push(),
            "settle": self.settle(), "solve": null, "wait": self.wait(),
            "fromReviewers": self.from_reviewers(), "steps": steps,
            "myOpenThreads": self.pic.findings, "mine": true,
        });
        card_json
            .as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(extra.as_object().cloned().unwrap_or_default()));
        card_json
    }

    /// A PR of someone else, in the review bands (Your turn, Reviewing now and the rest).
    fn to_review(&self, host: &str, repo: &str) -> Value {
        let mut card_json = self.facts(host, repo);
        let turn = self.turn();
        let dropped = self.dropped.as_ref().filter(|head| {
            **head == self.pic.head && !self.pic.approved_by_me() && !self.pic.asks_changes_by_me()
        });
        let ready_at = self
            .offered
            .as_deref()
            .filter(|head| *head == self.pic.head && !self.offered_at.is_empty())
            .map(|_| &self.offered_at);
        let extra = json!({
            "turn": turn, "reason": self.reason(turn), "waitingForReview": self.base() == "me", "lock": null,
            "liveLock": self.lock_live || self.lock().is_some(), "readyAt": ready_at, "level": self.level, "levelWhy": self.level_why,
            "approvalDropped": dropped, "quiet": self.quiet_by_hand(),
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

pub fn status(
    state_dir: &StateDir,
    conn: &prw_core::store::Connection,
    reg: &Registry,
    now: i64,
) -> Result<Value, Failure> {
    let cards = read::all_in(conn, reg, state_dir)?;
    let settings = Settings::of(state_dir);
    let (watched, auto_merge) = (settings.watched(), settings.auto_merge());
    let setup = config(state_dir);
    let mut repos = Vec::new();
    let mut tried: Option<i64> = None;
    let mut mine_cards: Vec<((String, i64), Value)> = Vec::new();
    for repo in &watched {
        let own: Vec<&Card> = cards
            .iter()
            .filter(|card| card.repo == repo.name && card.open())
            .collect();
        let host = host_of(&repo.host);
        let read_at = own.iter().map(|card| card.read_at).max();
        for card in own.iter().filter(|card| card.pic.mine) {
            let steps = steps::of(conn, reg, &card.pic.ticket)?;
            mine_cards.push((
                (card.pic.updated_at.clone(), card.since),
                card.mine(
                    host,
                    &repo.repo,
                    (
                        steps,
                        auto_merge,
                        starts_by_itself(&setup, &repo.repo, card),
                    ),
                ),
            ));
        }
        let prs: Vec<Value> = own
            .iter()
            .filter(|card| !card.pic.mine)
            .map(|card| card.to_review(host, &repo.repo))
            .collect();
        let failing = github::failing(conn, &repo.name);
        tried = tried.max(failing.as_ref().map(|one| one.tried));
        repos.push(json!({
            "name": repo.name, "host": host, "repo": repo.repo, "branch": prw_pr::mainred::BRANCH, "prs": prs, "stale": false,
            "mainCi": prw_pr::mainred::Main::of(&repo.name).ci(conn),
            "autoReview": automatic_review(&setup, &repo.repo),
            "waiting": read_at.is_none(), "fetchedAt": read_at.map(clock::stamp), "asOf": read_at.map(clock::stamp),
            "error": failing.as_ref().map(|one| &one.why), "errorKind": failing.as_ref().map(|one| one.kind),
        }));
    }
    mine_cards.sort_by(|(a, _), (b, _)| b.cmp(a));
    let merged_prs = merged::list(&cards, (now, settings.merged_keep()), |card| {
        let repo = watched.iter().find(|repo| repo.name == card.repo);
        let (host, name) = repo.map_or(("github.com", card.repo.as_str()), |repo| {
            (host_of(&repo.host), repo.repo.as_str())
        });
        merged::Place {
            url: format!("https://{host}/{name}/pull/{}", card.number),
            me: repo.map(|repo| repo.me.clone()).unwrap_or_default(),
        }
    });
    let github = github::block(&repos, tried);
    let loading = !repos.is_empty() && repos.iter().all(|repo| repo["waiting"] == true);
    Ok(json!({
        "configured": state_dir.config().is_file(), "loading": loading,
        "title": setup["title"].as_str().unwrap_or("PR Watch"), "now": clock::stamp(now),
        "github": github, "repos": repos, "myPrs": mine_cards.into_iter().map(|(_, card)| card).collect::<Vec<_>>(), "merged": merged_prs,
        "timeline": timeline(conn)?, "limits": {"lockSlow": clock::LOCK_SLOW, "lockStuck": clock::LOCK_STUCK, "ageOld": clock::AGE_OLD},
        "autoFix": switch(&setup, "auto_fix", true), "autoPush": switch(&setup, "auto_push", true),
        "mineReview": json!({"on": setup["auto_review"]["mine"]["on"].as_bool().unwrap_or(true)}), "autoMerge": switch(&setup, "auto_merge", false),
    }))
}

/// A repo's own Automatic review switch: on unless the config turned it off there.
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

/// The last check's moves, newest first.
fn timeline(conn: &prw_core::store::Connection) -> Result<Vec<Value>, Failure> {
    let moves = door::moves(conn, 0)?;
    Ok(moves
        .iter()
        .rev()
        .filter(|row| !row.refused)
        .take(80)
        .map(|row| {
            let from = if row.from.is_empty() { "new".to_string() } else { row.from.clone() };
            json!({"at": row.at, "kind": "event", "text": format!("{}: {from} → {} ({})", row.key, row.to, row.by), "repo": PrKey::repo_of(&row.key).unwrap_or(&row.key)})
        })
        .collect())
}

/// The header's check buttons, in seconds (0 is manual).
const CHECK_PRESETS: [i64; 6] = [0, 60, 300, 900, 1800, 3600];

/// /api/summary: what the menu bar shows, with no GitHub call.
pub fn summary(
    state_dir: &StateDir,
    conn: &prw_core::store::Connection,
    reg: &Registry,
) -> Result<Value, Failure> {
    let cards = read::all_in(conn, reg, state_dir)?;
    let setup = config(state_dir);
    let interval = setup["check_interval"].as_i64().unwrap_or(60);
    let open = cards.iter().filter(|card| card.open());
    let your_turn = open
        .clone()
        .filter(|card| !card.pic.mine && card.base() == "me")
        .count();
    let needs = open
        .filter(|card| card.pic.mine && card.state.needs_your_call())
        .count();
    Ok(json!({
        "configured": state_dir.config().is_file(), "off": false, "paused": false, "since": null,
        "manual": interval == 0, "checking": false, "critical": false,
        "interval": interval, "presets": CHECK_PRESETS.map(|seconds| json!({"seconds": seconds, "text": interval_text(seconds)})),
        "yourTurn": your_turn, "needsYou": needs, "update": null, "running": [],
    }))
}

/// `prw cards --json`: the cards of the PRs prw keeps, versioned, for tools outside PR Watch.
pub fn public(
    state_dir: &StateDir,
    conn: &prw_core::store::Connection,
    reg: &Registry,
) -> Result<Value, Failure> {
    let settings = Settings::of(state_dir);
    let (watched, auto_merge) = (settings.watched(), settings.auto_merge());
    let setup = config(state_dir);
    let cards = read::all_in(conn, reg, state_dir)?
        .iter()
        .map(|card| -> Result<Value, Failure> {
            let repo = watched.iter().find(|repo| repo.name == card.repo);
            let (host, name) = repo.map_or(("github.com", card.repo.as_str()), |repo| {
                (host_of(&repo.host), repo.repo.as_str())
            });
            let mut one = if card.pic.mine {
                card.mine(
                    host,
                    name,
                    (
                        steps::of(conn, reg, &card.pic.ticket)?,
                        auto_merge,
                        starts_by_itself(&setup, name, card),
                    ),
                )
            } else {
                card.to_review(host, name)
            };
            one["key"] = json!(card.key);
            Ok(one)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({"version": 1, "cards": cards}))
}
