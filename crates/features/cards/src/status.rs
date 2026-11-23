//! /api/status (the cards part), /api/summary and `prw cards --json`.

use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Owner, Registry};
use prw_core::wire::Failure;
use prw_core::{clock, door};
use prw_pr::picture::Picture;
use prw_settings::actions::interval_text;
use prw_settings::file::ConfigFile;
use serde_json::{json, Value};

use crate::card::Card;
use crate::github::{self, Failing};
use crate::merged;
use crate::mergeline::MergeLine;
use crate::ready::Ready;
use crate::recent::Recent;
use crate::team::Team;
use crate::turn::Turn;

/// The red line of a PR that lacks its base: the base, its short head (main's, not another PR's branch), where the
/// branch left it, how many commits it lacks and the PR whose branch the base is.
fn behind_main(pic: &Picture) -> Value {
    if !(pic.behind_main || pic.conflicts || pic.stale_main_red() || pic.behind_by > 0) {
        return Value::Null;
    }
    let some = |text: &str| (!text.is_empty()).then_some(text.to_string());
    json!({
        "branch": pic.base, "main": some(&pic.tip).filter(|_| pic.base_pr == 0), "forked": some(&pic.forked),
        "behind": pic.behind_by, "pr": (pic.base_pr > 0).then_some(pic.base_pr), "conflicts": pic.conflicts,
        "onMain": !pic.base.is_empty() && pic.base == pic.main,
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
            .all(|part| card.review.note[*part].is_null())
}

/// The status answer's timeline.
struct Timeline;

impl Timeline {
    /// The last check's moves, newest first. A move of a PR has its kind of line, its address and, for a new PR or a push,
    /// the author's name (a PR of yours has none: you did it).
    fn of(
        conn: &Connection,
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
                let from = if row.from.is_empty() { "new".to_string() } else { row.from.clone() };
                let repo = PrKey::repo_of(&row.key).unwrap_or(&row.key);
                let mut line = json!({"at": row.at, "kind": "event", "text": format!("{}: {from} → {} ({})", row.key, row.to, row.by), "repo": repo});
                if row.tbl == prw_pr::engine::PR {
                    let kind = Recent::kind_of(&row.event, &row.from);
                    line["kind"] = json!(kind);
                    let (_, number) = PrKey::parts_of(&row.key);
                    line["url"] = json!(watched.iter().find(|one| one.name == repo).map(|one| one.pr_url(number)));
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
/// The steps strip's stages and the step states that stand at each.
const STAGES: [(&str, &[&str]); 5] = [
    ("Read", &["read"]),
    ("Plan", &["plan", "plan_ready"]),
    ("Build", &["build"]),
    ("Test", &["test"]),
    ("PR", &["pr"]),
];

/// One card as /api/status shows it, on the host and under the repo name that GitHub knows it by.
struct Shown<'a> {
    card: &'a Card,
    host: &'a str,
    repo: &'a str,
}

impl<'a> Shown<'a> {
    fn new(card: &'a Card, host: &'a str, repo: &'a str) -> Self {
        Self { card, host, repo }
    }

    /// A ticket's steps under its card, Read to PR: the strip the card shows while the ticket works. They come from the
    /// ticket's kept step; a ticket with none kept has no steps. A stage is `done` behind the step, `you` or `run` at it
    /// (by its owner), and `wait` ahead of it.
    fn steps(conn: &Connection, reg: &Registry, ticket: &str) -> Result<Vec<Value>, Failure> {
        let (Some(table), false) = (reg.table(STEP), ticket.is_empty()) else {
            return Ok(Vec::new());
        };
        let Some(kept) = door::Kept::read(conn, STEP, ticket)? else {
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

    /// A card's facts as the cards read them, and the owner's words.
    fn facts(&self) -> Value {
        let card = self.card;
        let pic = &card.pic;
        let url = format!("https://{}/{}/pull/{}", self.host, self.repo, card.number);
        // the page reads green, red, running and none (ui/minesay), not GitHub's words; none is no dot
        let ci = match (pic.checks.total, pic.checks.failing, pic.checks.pending) {
            (0, 0, 0) => "none",
            (_, 0, 0) if !pic.checks.optional.is_empty() => "amber",
            (_, 0, 0) => "green",
            (_, 0, _) => "running",
            _ => "red",
        };
        json!({
            "repo": card.repo, "number": card.number, "title": pic.title, "url": url, "branch": pic.branch,
            "head": pic.head, "lines": pic.size, "draft": pic.draft, "author": pic.author, "authorName": card.author_name,
            "ticket": (!pic.ticket.is_empty()).then_some(&pic.ticket),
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
        })
    }

    /// The private review as the card reads it: its findings, the head it read and when it ended, the findings fixed,
    /// and the ticket the PR is for. A head the review did not read is null.
    fn review_part(&self, findings: &[Value]) -> Value {
        let card = self.card;
        let pic = &card.pic;
        let head = [&pic.private_head, &pic.ended_head]
            .into_iter()
            .find(|head| !head.is_empty());
        let mut shown = json!({
            "findings": findings, "text": "", "head": head, "fixed": card.items.fixed(), "carried": card.push.carried(&pic.head),
            "reviewedAt": (!card.review.reviewed_at.is_empty()).then_some(&card.review.reviewed_at),
            "ticket": (!pic.ticket.is_empty()).then_some(&pic.ticket),
        });
        card.review.criteria_into(&mut shown);
        shown
    }

    /// A PR of yours: its steps, ready lines, findings, threads, teammates' comments and what it waits for. `by_itself`:
    /// the check that read it starts its review.
    fn mine(&self, steps: Vec<Value>, auto: bool, by_itself: bool) -> Value {
        let card = self.card;
        let pic = &card.pic;
        let mut card_json = self.facts();
        let extra = json!({
            "commits": (pic.commits > 0).then_some(pic.commits),
            "review": self.review_part(&card.items.listed()), "current": pic.reviewed(), "edited": false,
            "changedSince": (!card.review.changed_since.is_empty()).then_some(&card.review.changed_since), "startsByItself": by_itself, "ready": Ready::new(card).json(),
            "thread": {"owners": [], "tell": null}, "calls": card.calls(), "handed": card.items.handed(), "unpushed": null, "staged": pic.staged_fixes,
            "merge": MergeLine::new(card).json(auto, card_json["url"].as_str().unwrap_or("")), "autoFix": json!({"on": card.auto_fix}), "fixPush": card.push.line(card.state, &pic.head),
            "settle": card.items.settle(pic), "solve": null, "wait": card.merge.wait(&pic.ticket),
            "fromReviewers": Team::new(card).json(), "steps": steps,
            "myOpenThreads": pic.findings, "mine": true,
        });
        card_json
            .as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(extra.as_object().cloned().unwrap_or_default()));
        card_json
    }

    /// A PR of someone else, in the review bands (Your turn, Reviewing now and the rest).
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
            "approvalDropped": dropped, "quiet": turn.quiet_by_hand(), "base": pic.base, "defaultBranch": pic.main,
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
    let cards = Card::all_in(conn, reg, state_dir)?;
    let settings = Settings::of(state_dir);
    let (watched, auto_merge) = (settings.watched(), settings.auto_merge());
    let setup = ConfigFile::of(state_dir).read_or_empty();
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
            let steps = Shown::steps(conn, reg, &card.pic.ticket)?;
            mine_cards.push((
                (card.pic.updated_at.clone(), card.since),
                Shown::new(card, host, &repo.repo).mine(
                    steps,
                    auto_merge,
                    starts_by_itself(&setup, &repo.repo, card),
                ),
            ));
        }
        let prs: Vec<Value> = own
            .iter()
            .filter(|card| !card.pic.mine)
            .map(|card| Shown::new(card, host, &repo.repo).theirs())
            .collect();
        let failing = Failing::of(conn, &repo.name);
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
        "timeline": Timeline::of(conn, &cards, &watched)?, "limits": {"lockSlow": clock::LOCK_SLOW, "lockStuck": clock::LOCK_STUCK, "ageOld": clock::AGE_OLD},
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

/// The header's check buttons, in seconds (0 is manual).
pub(crate) const CHECK_PRESETS: [i64; 6] = [0, 60, 300, 900, 1800, 3600];

/// /api/summary: what the menu bar shows, with no GitHub call.
pub fn summary(
    state_dir: &StateDir,
    conn: &prw_core::store::Connection,
    reg: &Registry,
) -> Result<Value, Failure> {
    let cards = Card::all_in(conn, reg, state_dir)?;
    let setup = ConfigFile::of(state_dir).read_or_empty();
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
    let setup = ConfigFile::of(state_dir).read_or_empty();
    let cards = Card::all_in(conn, reg, state_dir)?
        .iter()
        .map(|card| -> Result<Value, Failure> {
            let repo = watched.iter().find(|repo| repo.name == card.repo);
            let (host, name) = repo.map_or(("github.com", card.repo.as_str()), |repo| {
                (host_of(&repo.host), repo.repo.as_str())
            });
            let mut one = if card.pic.mine {
                Shown::new(card, host, name).mine(
                    Shown::steps(conn, reg, &card.pic.ticket)?,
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
