//! The whole board as one JSON object, the plugin's `BoardData` and `NoBoard` (hooks/model.ts): the story half from
//! `board.rs`, then the sessions, the stories, Jira and Slack, and the answers when no story is found. This file owns
//! the board's JSON: the Rust fields differ from it (`place` is `where`, a status is its word), so each type has its own
//! small function here and none derives serde. `ticketboard board <folder> <ask>` prints it.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::acceptance::{AccGroup, Acceptance, Planning};
use crate::board::{Bar, Board, Legend, PrRef, StoryHead};
use crate::checks::UrlCheck;
use crate::clock;
use crate::config::Config;
use crate::counts::{self, Counts};
use crate::facts::{strings, text, Facts};
use crate::jira::{asked, Card};
use crate::jirasync;
use crate::locate::{NotFound, Story};
use crate::model::Step;
use crate::names::Names;
use crate::news;
use crate::real::Real;
use crate::sessions::{slack_links, story_list, Me, Session, Sessions, SlackLink, StoryRow};
use crate::stack::{Chain, StackNode};
use crate::subtask::{Pr, Subtask};
use crate::words::Words;
use crate::Error;

/// A JSON list of `items`, each drawn by `one`.
fn list<T>(items: &[T], one: fn(&T) -> Value) -> Value {
    Value::Array(items.iter().map(one).collect())
}

fn step(s: &Step) -> Value {
    json!({"name": s.name, "state": s.state.word(), "fact": s.fact})
}

fn planning(p: &Planning) -> Value {
    json!({"done": p.done, "steps": list(&p.steps, step)})
}

fn story_head(s: &StoryHead) -> Value {
    json!({"key": s.key, "code": s.code, "title": s.title, "kind": s.kind, "folder": s.folder, "work": s.work})
}

/// A PR: what it needs is its `status`, `tone` and `todo`. Its comments, checks and deploy are the `news` (news.rs).
fn pr(p: &Pr) -> Value {
    json!({"number": p.number, "url": p.url, "state": p.state, "title": p.title, "follow": p.follow,
        "ci": p.ci, "ci_state": p.ci_state, "ci_failed": p.ci_failed, "ci_optional": p.ci_optional,
        "branch": p.branch, "base": p.base, "status": p.status, "tone": p.standing.tone().word(),
        "todo": p.standing.todo(p.number), "approvals": p.approvals, "changes": p.changes,
        "comments": p.comments, "threads": p.threads})
}

fn subtask(s: &Subtask) -> Value {
    let acs: Vec<Value> = s
        .acs
        .iter()
        .map(|(n, boxed, text)| json!({"n": n, "box": boxed, "text": text}))
        .collect();
    let repo = s.repo.as_ref().map(|r| r.display().to_string());
    let pr_link =
        s.pr.as_ref()
            .map(|p| json!({"number": p.number, "url": p.url, "state": p.state}));
    json!({"id": s.id, "part": s.part, "key": s.key, "title": s.title, "where": s.place, "repo": repo,
        "current": s.current, "active": s.active, "group": s.group.as_str(), "tone": s.tone.word(),
        "state": s.state, "brief": s.brief, "steps": list(&s.steps, step), "done": s.done, "now": s.now,
        "pr": pr_link, "prs": list(&s.prs, pr), "branch": s.branch, "has_branch": s.has_branch,
        "base": s.base, "drafted": s.drafted, "waits": s.waits, "next": s.next, "blocker": s.blocker,
        "acs": acs, "version": s.version})
}

fn bar(b: &Bar) -> Value {
    let segments: Vec<Value> = (b.segments.iter())
        .map(|(tone, steps)| json!({"tone": tone.word(), "steps": steps}))
        .collect();
    json!({"done": b.done, "now": b.now, "total": b.total, "segments": segments})
}

fn legend(l: &Legend) -> Value {
    json!({"label": l.label, "count": l.count, "tone": l.tone.word()})
}

fn acc_group(g: &AccGroup) -> Value {
    json!({"state": g.state, "mark": g.mark, "tone": g.tone.word(), "acs": g.acs, "what": g.what, "need": g.need})
}

/// The acceptance card: `table` only when it was read from WORK.md's table.
fn acceptance(a: &Acceptance) -> Value {
    let mut said = json!({"total": a.total, "met": a.met, "groups": list(&a.groups, acc_group),
        "summary": counts::acceptance(a)});
    if a.table {
        said["table"] = json!(true);
    }
    said
}

fn stack_node(n: &StackNode) -> Value {
    json!({"branch": n.branch, "number": n.number, "url": n.url, "key": n.key, "id": n.id, "mine": n.mine,
        "title": n.title})
}

fn chain(c: &Chain) -> Value {
    json!({"repo": c.repo, "base": c.base, "nodes": list(&c.nodes, stack_node)})
}

fn pr_ref(p: &PrRef) -> Value {
    json!({"number": p.number, "url": p.url, "status": p.status, "key": p.key})
}

/// A session as the card shows it: never `started` and `updated`, they only tell sessions apart.
fn session(s: &Session) -> Value {
    json!({"name": s.name, "sessionId": s.session_id, "pid": s.pid, "cwd": s.cwd, "repo": s.repo,
        "branch": s.branch, "status": s.status, "for_s": s.for_s, "socket": s.socket, "story": s.story})
}

fn me(me: &Option<Me>) -> Value {
    me.as_ref().map_or(
        Value::Null,
        |m| json!({"name": m.name, "sessionId": m.session_id}),
    )
}

fn story_row(s: &StoryRow) -> Value {
    json!({"key": s.key, "title": s.title, "status": s.status, "kind": s.kind, "subtasks": s.subtasks,
        "branches": s.branches, "sessions": s.sessions, "this": s.this, "shown": s.shown, "closed": s.closed})
}

fn slack_link(s: &SlackLink) -> Value {
    json!({"url": s.url, "file": s.file, "what": s.what})
}

fn url_check(c: &UrlCheck) -> Value {
    json!({"what": c.what, "want": c.want, "urls": c.urls})
}

/// The repos of a story: its own and the ones its subtasks work in.
pub fn story_repos(board: &Board) -> BTreeSet<String> {
    let repos = board.subtasks.iter().filter_map(|s| s.repo.as_deref());
    let mut found: BTreeSet<String> = repos.map(Words::basename).collect();
    found.insert(board.service.clone());
    found
}

/// The names of folders, for telling a repo's part from the repos beside it.
fn names(paths: Vec<PathBuf>) -> Vec<String> {
    paths.iter().map(|p| Words::basename(p)).collect()
}

fn names_json(
    repo: &str,
    shown: Option<(&String, Vec<&String>)>,
    stories: &[StoryRow],
    who: &Option<Me>,
) -> Value {
    let shown =
        shown.map(|(id, keys)| (id.as_str(), keys.into_iter().map(String::as_str).collect()));
    let listed: Vec<(&str, &str)> = stories
        .iter()
        .map(|s| (s.key.as_str(), s.title.as_str()))
        .collect();
    let me = who.as_ref().map(|m| m.name.as_str());
    Names::of(repo, shown, &listed, me).to_json()
}

/// The ask's clock when it has one, else the local `HH:MM` of now.
fn now_of(facts: &dyn Facts, ask: &Value) -> String {
    let given = text(ask, "now");
    if !given.is_empty() {
        return given;
    }
    let minutes = clock::local_minutes(facts.now_ms().div_euclid(1000));
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The Jira card of the story, or null while Jira is read apart (`seen` is no object).
fn jira_of(facts: &dyn Facts, at: &Story, ask: &Value) -> Value {
    let Some(seen) = jirasync::times(&ask["seen"]) else {
        return Value::Null;
    };
    let mut card = Card::read(facts, at, &seen).to_json();
    if let Some(card) = card.as_object_mut() {
        card.remove("story"); // the board's card is the story's own
    }
    card
}

/// The board of a story that was found.
fn found(facts: &dyn Facts, at: &Story, ask: &Value) -> Value {
    let planned = strings(&ask["planned"][&at.story_key]);
    let board = Board::read(facts, at, &planned);
    let (sessions, who, closed) = Sessions::list(facts, &story_repos(&board));
    let local = facts.local(&at.root);
    let (stories, no_story) = story_list(
        facts,
        &at.tickets,
        &at.service,
        &at.head,
        &at.story_key,
        &local,
        &sessions,
    );
    let beside = names(facts.siblings(&at.own));
    let repo = Words::repo_part(&Words::basename(&at.own), &beside); // the session's name says its own repo
    let story = &board.story;
    let id = if story.code.is_empty() {
        &story.key
    } else {
        &story.code
    };
    let keys = std::iter::once(&story.key).chain(board.subtasks.iter().map(|s| &s.key));
    let sessions_names = names_json(&repo, Some((id, keys.collect())), &stories, &who);
    let mut said = json!({"ok": true, "now": now_of(facts, ask), "service": board.service,
        "branch": board.branch, "pinned": board.pinned, "repo": repo,
        "story": story_head(&board.story), "planning": planning(&board.planning),
        "subtasks": list(&board.subtasks, subtask), "bar": bar(&board.bar),
        "legend": list(&board.legend, legend), "counts": Counts::of(&board, &sessions).to_json(),
        "acceptance": acceptance(&board.acceptance),
        "stack": list(&board.stack, chain), "next": board.next, "waits": board.waits,
        "attention": list(&board.attention, pr_ref), "approved": list(&board.approved, pr_ref),
        "sessions": list(&sessions, session), "me": me(&who), "news": news::json(&board.subtasks, &who),
        "stories": list(&stories, story_row), "no_story": no_story,
        "jira": jira_of(facts, at, ask), "slack": list(&slack_links(facts, &at.folder), slack_link),
        "checks": list(&board.checks, url_check), "buttons": {"work": board.story.work},
        "status": board.status, "names": sessions_names});
    if board.away {
        said["away"] = json!(true);
    }
    if closed > 0 {
        said["closed_terminals"] = json!(closed);
    }
    said
}

/// No story to draw. Outside a service repo, only who this session is (for the pick it keeps); outside git, only why;
/// else the repo's stories still, to pick one from.
fn not_found(facts: &dyn Facts, not: &NotFound) -> Value {
    if not.away == Some(true) {
        let (_, who, _) = Sessions::list(facts, &BTreeSet::new());
        return json!({"ok": false, "why": not.why, "me": me(&who)});
    }
    let (Some(root), Some(service), Some(head), Some(tickets)) =
        (&not.root, &not.service, &not.head, &not.tickets)
    else {
        return json!({"ok": false, "why": not.why});
    };
    let (sessions, who, _) = Sessions::list(facts, &BTreeSet::from([service.clone()]));
    let local = facts.local(root);
    let (stories, no_story) = story_list(facts, tickets, service, head, "", &local, &sessions);
    let repo = Words::repo_part(service, &names(facts.siblings(root)));
    let names = names_json(&repo, None, &stories, &who);
    json!({"ok": false, "why": not.why, "service": service, "repo": repo,
        "stories": list(&stories, story_row), "no_story": no_story, "me": me(&who), "names": names})
}

pub fn signature(said: &Value) -> String {
    let mut shown = said.clone();
    if let Some(fields) = shown.as_object_mut() {
        for left_out in ["now", "sessions", "sig"] {
            fields.remove(left_out);
        }
    }
    if let Some(counts) = shown.get_mut("counts").and_then(Value::as_object_mut) {
        counts.remove("busy");
    }
    Words::hash(&shown.to_string())
}

/// The board of the story of the session's folder `cwd`. The ask is `{"key": "", "seen": {..}|null, "now": "12:52",
/// "planned": {"ABC-100": ["Read"]}}`: a picked key (or ""), what Jira's tickets were last marked read at (null: Jira
/// is read apart), the clock when the caller has one, and the planning steps a session was seen doing.
pub fn board(facts: &dyn Facts, cwd: &Path, tickets: &Path, ask: &Value) -> Value {
    let mut said = match Story::locate(facts, cwd, &text(ask, "key"), tickets) {
        Ok(at) => found(facts, &at, ask),
        Err(not) => not_found(facts, &not),
    };
    said["sig"] = json!(signature(&said));
    said
}

/// `ticketboard board <folder> <ask>`: the board, one JSON line. The ask also says `"fresh": true` (ask GitHub again,
/// past its cache) and `"wait_ms": 120000` (the hooks' wait for GitHub: an answer is kept just under it; 30 s when left out).
pub(crate) fn word(config: &Config, folder: &str, ask: &str) -> Result<String, Error> {
    let ask = asked(ask)?;
    let real = Real::open(config)?.asked(&ask);
    let said = board(&real, Path::new(folder), &config.tickets_dir, &ask);
    Ok(format!("{said}\n"))
}

#[cfg(test)]
#[path = "tests/answer.rs"]
mod tests;
