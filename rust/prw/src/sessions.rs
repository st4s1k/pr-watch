//! The words of a session's host and your terminal: `host`, `attach`, `send`, `screen`, `sessions` and the job's
//! `sessions start` and `sessions tell`. The work is prw-core's session module and prw-sessions; this file turns words
//! into calls and answers into text or JSON.
use std::path::{Path, PathBuf};

use prw_core::session::{attach, client, start};
use prw_core::wire::{json, refused, usage, Args, Reply};
use prw_core::{paths, store};
use prw_guard::Kind;
use prw_sessions::launch::{self, Started};
use prw_sessions::options::Job;
use prw_sessions::record;
use serde_json::{json, Value};

/// `prw host <id> [--job ..] [--ticket ..] [--pr ..] -- <command>`
pub fn host(state_dir: &Path, args: &Args, id: &str, command: &[String]) -> Reply {
    let job = start::Job {
        job: args.flag("--job").unwrap_or_default(),
        ticket: args.flag("--ticket").unwrap_or_default(),
        pr: args.flag("--pr").unwrap_or_default(),
    };
    start::run(state_dir, id, &job, &start::Setup::default(), command).map_err(usage)?;
    Ok(format!("session {id} started\n"))
}

/// `prw attach <id>`: ends when you detach; exits with the program's own code when it ended.
pub fn attach(state_dir: &Path, id: &str) -> Reply {
    match attach::run(state_dir, id).map_err(refused)? {
        Some(0) | None => Ok(String::new()),
        Some(code) => Err(refused(format!("session {id} ended with code {code}"))),
    }
}

/// `prw send <id> <text>`
pub fn send(state_dir: &Path, id: &str, text: &str) -> Reply {
    client::send(state_dir, id, text).map_err(refused)?;
    Ok(format!("sent to {id}\n"))
}

/// `prw screen <id> [--json]`
pub fn screen(state_dir: &Path, args: &Args, id: &str) -> Reply {
    let screen = client::screen(state_dir, id).map_err(refused)?;
    if args.json() {
        return Ok(json(screen));
    }
    let lines = screen["lines"].as_array().into_iter().flatten();
    Ok(lines
        .filter_map(Value::as_str)
        .map(|line| format!("{line}\n"))
        .collect())
}

/// `prw sessions [--json]`: id, job, ticket, PR, since, attached or not.
pub fn list(state_dir: &Path, args: &Args) -> Reply {
    let mut sessions = client::list(state_dir);
    let records =
        record::live(&store::open(&paths::db(state_dir)).map_err(usage)?).map_err(usage)?;
    for session in &mut sessions {
        let mine = records.iter().find(|record| session["id"] == record.host);
        if let (Some(record), Some(fields)) = (mine, session.as_object_mut()) {
            for (name, value) in [
                ("kind", &record.kind),
                ("key", &record.key),
                ("claude", &record.claude),
                ("state", &record.state),
            ] {
                fields.insert(name.into(), json!(value));
            }
        }
    }
    if args.json() {
        return Ok(json(json!({ "sessions": sessions })));
    }
    let field = |session: &Value, name: &str| session[name].as_str().unwrap_or("-").to_string();
    Ok(sessions
        .iter()
        .map(|session| {
            let attached = if session["attached"] == true {
                "attached"
            } else {
                "detached"
            };
            format!(
                "{}  {}  {}  {}  {}  {attached}\n",
                field(session, "id"),
                field(session, "job"),
                field(session, "ticket"),
                field(session, "pr"),
                field(session, "since"),
            )
        })
        .collect())
}

/// `prw sessions start <kind> [--repo ..] [--pr ..] [--ticket ..] [--folder ..] [--input ..]`: the session of a job.
pub fn start_job(state_dir: &Path, args: &Args, kind: &str) -> Reply {
    let kind = Kind::parse(kind)
        .ok_or_else(|| usage(format!("{kind} is no kind of session: {}", Kind::names())))?;
    let flag = |name| args.flag(name).unwrap_or_default();
    let job = Job {
        kind,
        repo: flag("--repo"),
        pr: flag("--pr"),
        ticket: flag("--ticket"),
        folder: args.flag("--folder").map(PathBuf::from),
        input: flag("--input"),
    };
    let started = launch::start(state_dir, &job).map_err(usage)?;
    let (result, id, text) = match &started {
        Started::Started(id) => ("started", id.as_str(), format!("session {id} started\n")),
        Started::Has(id) => (
            "has",
            id.as_str(),
            format!("session {id} already holds it\n"),
        ),
        Started::Waits { live, cap } => (
            "waits",
            "",
            format!("waits its turn: {live} sessions run, the cap is {cap}\n"),
        ),
    };
    if !args.json() {
        return Ok(text);
    }
    let mut answer = json!({ "result": result, "id": id });
    if let Started::Waits { live, cap } = started {
        answer["live"] = json!(live);
        answer["cap"] = json!(cap);
    }
    Ok(json(answer))
}

/// `prw sessions tell <repo#pr> <text>`: a message for a PR goes to the session whose record holds it.
pub fn tell(state_dir: &Path, pr: &str, text: &str) -> Reply {
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    record::reap(&mut conn, state_dir).map_err(usage)?;
    let session = record::of_pr(&conn, pr)
        .map_err(usage)?
        .ok_or_else(|| refused(format!("no session holds {pr}")))?;
    client::send(state_dir, &session.host, text).map_err(refused)?;
    Ok(format!("told {}\n", session.id))
}
