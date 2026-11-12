//! Ticket work: Start (the repo pick, a checkout of its own, the plan session), Stop, Resume and Build it's session.
//! Plan and build are one conversation: Build it takes the plan session's Claude id up again as the build kind. Every
//! click is one move of the ticket's step by you, with the version the page showed, written before anything starts.
use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_core::github::Github;
use prw_core::jira::adf;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::story::Story;
use prw_core::table::{Registry, Who};
use prw_core::{checkouts, keep, log};
use prw_sessions::end;
use prw_sessions::launch::{self, Started};
use prw_sessions::options::Job;
use prw_sessions::record::{self, Record};
use serde_json::{json, Value};

use crate::event::StepEvent;
use crate::ticket::Ticket;
use crate::{
    branches, button, claims, ended, finish, left, pick, pickcode, prs, read, startfiles, who,
};

const NOTE: &str = "ticket-work";

/// Where a ticket works: the watched repo's name (empty until one is picked) and its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub repo: String,
    pub folder: String,
}

pub fn work_of(conn: &Connection, key: &str) -> Option<Work> {
    let kept: Value =
        serde_json::from_str(&keep::note_get(conn, NOTE, key).ok().flatten()?).ok()?;
    Some(Work {
        repo: kept["repo"].as_str()?.into(),
        folder: kept["folder"].as_str()?.into(),
    })
}

pub fn keep_work(conn: &mut Connection, key: &str, work: &Work) -> Result<(), String> {
    keep::note_put(
        conn,
        NOTE,
        key,
        &json!({"repo": work.repo, "folder": work.folder}).to_string(),
    )
    .map_err(|failure| failure.line)
}

/// The repos of the parent's merged PRs that changed code (a docs-only PR says nothing of where the work is).
fn parent_repos(state_dir: &StateDir, conn: &Connection, parent: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for pr in prs::by_ticket(conn).get(parent).into_iter().flatten() {
        if pr.merged && !found.contains(&pr.repo) && changes_code(state_dir, &pr.repo, &pr.number) {
            found.push(pr.repo.clone());
        }
    }
    found
}

/// True when the PR changed a file that is not documentation; gh failing says no.
fn changes_code(state_dir: &StateDir, repo: &str, number: &str) -> bool {
    let (Some(watched), Ok(github), Ok(number)) = (
        state_dir.settings().repo(repo),
        Github::find(),
        number.parse::<u64>(),
    ) else {
        return false;
    };
    github.pr(&watched, number).files().is_ok_and(|files| {
        files.iter().any(|file| {
            !(file.ends_with(".md") || file.starts_with("docs/") || file.ends_with(".txt"))
        })
    })
}

/// The text of the ticket's first prompt: what it is, where it works, and your instructions for that repo.
fn brief(row: &Value, work: &Work, state_dir: &StateDir, (at_plan, rules): (bool, &str)) -> String {
    let (key, title) = (
        row["key"].as_str().unwrap_or(""),
        row["title"].as_str().unwrap_or(""),
    );
    let mut text = format!(
        "Ticket {key}: {title}\n{}\n",
        row["url"].as_str().unwrap_or("")
    );
    if work.repo.is_empty() {
        text.push_str("No repo is picked yet: name the one it belongs to with `prw repo`.\n");
    } else {
        text.push_str(&format!(
            "Repo: {} (your folder: {})\n",
            work.repo, work.folder
        ));
    }
    text.push_str(&format!(
        "The ticket's folder ($WORK): {}\n",
        state_dir.ticket_work(key).display()
    ));
    if at_plan {
        text.push_str(&format!(
            "{key} is already at Planning: skip `prw step {key} read` (it is refused), start at the survey.\n"
        ));
    }
    if finish::finishes(state_dir) {
        text.push_str("Finish in Jira: on.\n");
    }
    if !rules.is_empty() {
        text.push_str(rules);
        text.push('\n');
    }
    text
}

/// The folder of `repo` for `key`, made: none (and no repo) when none is named.
pub fn checkout(state_dir: &StateDir, repo: &str, key: &str) -> Result<Option<String>, String> {
    if repo.is_empty() {
        return Ok(None);
    }
    let watched = state_dir
        .settings()
        .repo(repo)
        .ok_or_else(|| format!("{repo} is not one of your repos"))?;
    let git = Git::find()?;
    checkouts::for_ticket(&git, state_dir, &watched, key)
        .map(|folder| Some(folder.display().to_string()))
}

fn started(started: launch::Started, key: &str) -> Result<String, String> {
    match started {
        launch::Started::Started(id) => Ok(format!("{key}: started, session {id}")),
        launch::Started::Has(id) => Ok(format!("{key}: session {id} already runs")),
    }
}

/// The words of the ticket's story for the pick: its title, components and "Deployable:" line, from its read row.
fn story_text(rows: &[&Value], row: &Value) -> String {
    let parent = row["parent"]["key"].as_str().unwrap_or("");
    rows.iter()
        .find(|one| !parent.is_empty() && one["key"] == parent)
        .map(|story| {
            pick::own_text(
                story["title"].as_str().unwrap_or(""),
                &texts(&story["components"]),
                &adf::plain(&story["descriptionDoc"]),
            )
        })
        .unwrap_or_default()
}

fn texts(list: &Value) -> Vec<&str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// The watched repo `row` belongs to, "" for none: the words of the ticket, its story and its parent's PRs name it, then
/// the code its words name, then a lone watched repo.
pub fn pick_repo(state_dir: &StateDir, conn: &Connection, row: &Value) -> String {
    let watched = state_dir.settings().watched();
    let names: Vec<&str> = watched.iter().map(|repo| repo.name.as_str()).collect();
    let text = adf::plain(&row["descriptionDoc"]);
    let title = row["title"].as_str().unwrap_or("");
    let own = pick::own_text(title, &texts(&row["components"]), &text);
    let story = story_text(&read::all(&read::kept(conn)), row);
    let parent = row["parent"]["key"].as_str().unwrap_or("");
    let from_parent = parent_repos(state_dir, conn, parent);
    let from_parent: Vec<&str> = from_parent.iter().map(String::as_str).collect();
    let by_code = || pickcode::repo(&watched, &format!("{title} {text}"));
    pick::repo(&names, &own, &story, &from_parent)
        .map(String::from)
        .or_else(by_code)
        .or_else(|| (names.len() == 1).then(|| names[0].to_string()))
        .unwrap_or_default()
}

/// The repo and checkout `row`'s plan works in: the repo picked, its folder made.
fn prepare(state_dir: &StateDir, conn: &Connection, row: &Value) -> Result<Work, String> {
    let key = row["key"].as_str().unwrap_or("");
    let picked = pick_repo(state_dir, conn, row);
    let folder = checkout(state_dir, &picked, key)?;
    Ok(Work {
        repo: picked,
        folder: folder.unwrap_or_default(),
    })
}

/// The plan session of `row`, launched in `work`'s folder with the ticket and your instructions for that repo.
fn launch_plan(
    state_dir: &StateDir,
    row: &Value,
    work: &Work,
    at_plan: bool,
) -> Result<String, String> {
    let key = row["key"].as_str().unwrap_or("");
    let folder = state_dir.ticket_work(key);
    std::fs::create_dir_all(&folder)
        .map_err(|why| format!("{} cannot be made: {why}", folder.display()))?;
    let rules = startfiles::write(state_dir, &work.repo, &folder)?;
    let input = brief(row, work, state_dir, (at_plan, &rules));
    let job = Job {
        kind: Kind::Plan,
        repo: &work.repo,
        pr: "",
        ticket: key,
        folder: Some(work.folder.clone())
            .filter(|folder| !folder.is_empty())
            .map(Into::into),
        input: &input,
        short: false,
    };
    launch::start(state_dir, &job).and_then(|got| started(got, key))
}

/// The line saying a branch on origin names `key` (someone is on it by hand); none when no branch does. A branch that
/// cannot be looked up is no answer: an error.
fn on_origin(state_dir: &StateDir, key: &str) -> Result<Option<String>, String> {
    let found = branches::naming(state_dir, key)
        .map_err(|why| format!("{key}: its branches on origin cannot be read: {why}"))?;
    Ok((!found.is_empty()).then(|| {
        format!(
            "{key}: someone is on it, a branch on origin names it ({})",
            found.join(", ")
        )
    }))
}

/// What pr-watch.db shows of someone, not PR Watch, on `key`: a PR of any state that names it (the ticket's own PRs
/// included), else an open PR of a teammate that names it. A line names what was found.
pub fn on_it_by_pr(conn: &Connection, key: &str) -> Option<String> {
    if let Some(pr) = prs::by_ticket(conn)
        .get(key)
        .and_then(|list| prs::shown(list))
    {
        return Some(format!("{key}: on it by hand: {} #{}", pr.repo, pr.number));
    }
    who::teammate_pr(conn, key)
}

/// The one check of "someone is already on it" (dev/specs/ticket-states.md, decision 3), minus the claims: a PR
/// (`on_it_by_pr`), else a branch on origin that names it. A ticket PR Watch's own session worked on has its own
/// branch, so with a session of PR Watch's on it only a PR counts. A line names what was found; none when nobody is
/// on it; an error when a branch cannot be looked up. With `own_pr_counts` false (a give-back) a PR of yours is no
/// one else on the ticket: only a teammate's PR, else a branch on origin with no PR of yours and no session, counts.
pub fn found(
    state_dir: &StateDir,
    conn: &Connection,
    key: &str,
    own_pr_counts: bool,
) -> Result<Option<String>, String> {
    let by_pr = if own_pr_counts {
        on_it_by_pr(conn, key)
    } else {
        who::teammate_pr(conn, key)
    };
    if by_pr.is_some() {
        return Ok(by_pr);
    }
    if prs::by_ticket(conn).contains_key(key) || !button::no_session(conn, key) {
        return Ok(None);
    }
    on_origin(state_dir, key)
}

/// `found`, and a claim on it (or on its story) too: what every way into Starting asks first.
pub fn on_it(state_dir: &StateDir, conn: &Connection, key: &str) -> Result<Option<String>, String> {
    match claims::held(conn, key) {
        Some(line) => Ok(Some(line)),
        None => found(state_dir, conn, key, true),
    }
}

/// Start on `key`: its repo picked, a checkout of its own, the step read, the plan session launched. A start that
/// cannot launch leaves nothing kept. On a stopped ticket Start is Resume.
pub fn start(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    key: &str,
    version: &Value,
    now: i64,
) -> Result<String, String> {
    start_by(state_dir, reg, conn, (key, Who::You), version, now)
}

/// Start on `key` as `who`: you, or the app when Plan by itself starts it.
pub fn start_by(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    (key, who): (&str, Who),
    version: &Value,
    now: i64,
) -> Result<String, String> {
    let ticket = Ticket::of(conn, key);
    let pinned = ticket.pinned(version)?;
    match ticket.step_word().as_deref() {
        None => {}
        Some("stopped") if who == Who::You => {
            return resume(state_dir, reg, conn, key, version, now)
        }
        Some(_) if who == Who::You && ended::of(state_dir, conn, key).is_some() => {
            return ended::resume(state_dir, conn, key)
        }
        Some(state) => return Err(format!("{key} is already {}", state.replace('_', " "))),
    }
    if let Some(line) = claims::held(conn, key) {
        return Err(line);
    }
    if let Some(line) = ticket.pr_hold(conn) {
        return Err(line); // a PR in any state: not started
    }
    if let Some(line) = who::teammate_pr(conn, key) {
        return Err(line);
    }
    let data = read::kept(conn);
    let rows = read::all(&data);
    let row = rows
        .iter()
        .find(|row| row["key"] == key)
        .ok_or_else(|| format!("{key} is not among your tickets: the check reads Jira"))?;
    if row["mine"] != true {
        return Err(format!("{key} is not yours in Jira"));
    }
    if who == Who::You && row["category"] == read::PROGRESS {
        if let Some(line) = on_origin(state_dir, key)? {
            return Err(line);
        }
    }
    let work = prepare(state_dir, conn, row)?;
    ticket.move_as((conn, reg), (StepEvent::Read, who), pinned, now)?;
    keep_work(conn, key, &work)?;
    left::keep_sprint(conn, row);
    match launch_plan(state_dir, row, &work, false) {
        Ok(said) => {
            log::action(&format!("tickets: {key} started in {}", work.repo));
            Ok(said)
        }
        Err(why) => {
            let _ = ticket.forget(conn);
            Err(why)
        }
    }
}

/// The ticket's step is plan and no session works on it: the conversation it had goes on, or, with none, its plan
/// session starts. Done for a subtask whose sibling ended and for a ticket you let go.
pub fn begin_plan(
    state_dir: &StateDir,
    conn: &mut Connection,
    row: &Value,
) -> Result<String, String> {
    let key = row["key"].as_str().unwrap_or("");
    if !Ticket::of(conn, key).sessions(conn).is_empty() {
        return Ok(format!("{key}: a session works on it"));
    }
    if let Some(line) = on_it(state_dir, conn, key)? {
        return Err(line);
    }
    if let Some(session) = last_session(conn, key) {
        session.go_on(
            state_dir,
            "Go on with the plan: the ticket is yours to work on again.",
        )?;
        return Ok(format!("{key}: session {} goes on", session.id));
    }
    let work = match work_of(conn, key) {
        Some(work) => work,
        None => {
            let work = prepare(state_dir, conn, row)?;
            keep_work(conn, key, &work)?;
            left::keep_sprint(conn, row);
            work
        }
    };
    launch_plan(state_dir, row, &work, true)
}

/// Stop on `key`: the step stops, its plan and build sessions end. Its branch, folder and plan stay.
pub fn stop(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    key: &str,
    version: &Value,
    now: i64,
) -> Result<String, String> {
    let ticket = Ticket::of(conn, key);
    let pinned = ticket.pinned(version)?;
    ticket.move_as((conn, reg), (StepEvent::Stop, Who::You), pinned, now)?;
    let ended: Vec<String> = Ticket::of(conn, key)
        .sessions(conn)
        .iter()
        .filter_map(|session| {
            end::close(conn, state_dir, session)
                .ok()
                .map(|()| session.id.clone())
        })
        .collect();
    Ok(format!("{key}: stopped, {} session(s) ended", ended.len()))
}

/// The session of `key` that goes on: its build once Build it started one (the plan's record stays, ended), else its
/// plan; the newest of the kind.
pub fn last_session(conn: &Connection, key: &str) -> Option<Record> {
    record::all(conn)
        .ok()?
        .into_iter()
        .filter(|one| one.key == key && one.kind.on_ticket())
        .max_by_key(|one| (one.kind == Kind::Build, one.began))
}

/// Resume on a stopped `key`: the step reads again, its conversation goes on (`claude --resume`, the same id).
pub fn resume(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    key: &str,
    version: &Value,
    now: i64,
) -> Result<String, String> {
    let ticket = Ticket::of(conn, key);
    let pinned = ticket.pinned(version)?;
    let session =
        last_session(conn, key).ok_or_else(|| format!("{key} has no session to resume"))?;
    if let Some(line) = on_it(state_dir, conn, key)? {
        return Err(line);
    }
    ticket.move_as((conn, reg), (StepEvent::Resume, Who::You), pinned, now)?;
    let said = format!("{key}: resumed, session {} goes on", session.id);
    match session.go_on(state_dir, "Go on where you stopped.") {
        Ok(()) => Ok(said),
        Err(why) => {
            let _ = ticket.move_as((conn, reg), (StepEvent::Stop, Who::You), None, now);
            Err(why)
        }
    }
}

impl Work {
    /// Build it puts the ticket's folder on the plan's base (`Base: API-5443`): the session's tests need the base
    /// PR's code, and its own `git checkout` is refused. Only a folder with no tracked change moves (untracked files
    /// stay). The session still starts when the move fails; `prw pr-staged` says so again.
    pub fn on_base(&self, base: &str, key: &str) {
        if self.folder.is_empty() {
            return;
        }
        let folder = Path::new(&self.folder);
        let target = format!("origin/{base}");
        let moved = Git::find().and_then(|git| {
            let run = |args: &[&str]| git.run(folder, args).map_err(said);
            run(&["fetch", "--quiet", "origin"])?;
            run(&["rev-parse", "--verify", "--quiet", &target])?;
            if !run(&["status", "--porcelain", "--untracked-files=no"])?.is_empty() {
                return Ok(());
            }
            run(&["checkout", "--quiet", "--detach", &target]).map(drop)
        });
        if let Err(why) = moved {
            log::action(&format!(
                "tickets: {key}: folder not put on {target}: {why}"
            ));
        }
    }
}

/// Build it, after the step moved to Building: the plan session's conversation goes on as the build session.
pub fn build_session(
    state_dir: &StateDir,
    conn: &mut Connection,
    key: &str,
) -> Result<String, String> {
    let input =
        "Build it: your user said yes to the plan. Go on with the build, as the prw:prw-pr-implement skill says.";
    let Some(session) = last_session(conn, key) else {
        return Ok(format!(
            "{key}: building; no session of PR Watch's is on it to go on"
        ));
    };
    for live in Ticket::of(conn, key).sessions(conn) {
        end::close(conn, state_dir, &live)?;
    }
    if session.kind == Kind::Build {
        launch::resume_with(state_dir, &session.id, input)?;
        return Ok(format!("{key}: building, session {} goes on", session.id));
    }
    // the plan's conversation goes on in a session of its own, named for what it is; the plan's record stays ended
    let job = Job {
        kind: Kind::Build,
        repo: session.repo(),
        pr: "",
        ticket: &session.key,
        folder: Some(session.folder.clone())
            .filter(|folder| !folder.is_empty())
            .map(PathBuf::from),
        input,
        short: false,
    };
    let (Started::Started(id) | Started::Has(id)) =
        launch::start_from(state_dir, &job, &session.claude)?;
    Ok(format!(
        "{key}: building, session {id} goes on from {}",
        session.id
    ))
}

/// Tell the ticket's session (live: the text goes in; ended: its conversation is taken up again with it). A subtask
/// with no session of its own is worked by its story's, which hears it.
pub fn tell(
    state_dir: &StateDir,
    conn: &mut Connection,
    key: &str,
    text: &str,
) -> Result<String, String> {
    let session = last_session(conn, key)
        .or_else(|| last_session(conn, &Story::of(conn, key).key))
        .ok_or_else(|| format!("{key} has no session"))?;
    let text = &prw_sessions::story::added(state_dir, &session, text);
    if Ticket::of(conn, &session.key)
        .sessions(conn)
        .iter()
        .any(|one| one.id == session.id)
    {
        state_dir.send_to_session(&session.host, text)?;
    } else {
        session.go_on(state_dir, text)?;
    }
    Ok(session.id)
}
