//! A session of yours on a PR or a ticket: your own Claude in your folder of the repo, with a first prompt PR Watch hands it. It is
//! no job of PR Watch's: no guard, no hooks, none of PR Watch's marks, and no limit of Settings › Usage holds it. It
//! has a record (kind `mine`) so the PR or ticket knows it, the Sessions sheet lists it and the page's terminal opens it.
use std::path::Path;

use prw_core::prkey::PrKey;
use prw_core::session::start::Launch;
use prw_core::session::{env, start, Kind};
use prw_core::statedir::StateDir;
use prw_core::{clock, store};

use crate::options::Job;
use crate::record::{self, Claim, Record};
use crate::Session;

/// Opens your session on `<repo>#<number>` in `folder` with `prompt`, or takes the one it had up again; returns its id.
pub fn open(
    state_dir: &StateDir,
    pr: &PrKey,
    folder: &Path,
    prompt: &str,
) -> Result<String, String> {
    let wanted = Record {
        id: format!(
            "{}-{}-{}",
            pr.repo().to_lowercase(),
            pr.number(),
            Kind::Mine
        ),
        pr: pr.to_string(),
        ..Record::default()
    };
    launch_yours(state_dir, wanted, "", (folder, prompt))
}

/// Opens your session on the ticket `key` (no PR yet) in `folder` with `prompt`, or takes the one it had up again;
/// returns its id. A session of PR Watch's on the ticket, or yours, is a refusal. `repo` is the repo it works in.
pub fn open_ticket(
    state_dir: &StateDir,
    key: &str,
    repo: &str,
    folder: &Path,
    prompt: &str,
) -> Result<String, String> {
    launch_yours(state_dir, ticket_record(key, repo), key, (folder, prompt))
}

/// The record of your session on a ticket, named as every session is (`Job::name`): `API-4725-orders-mine`.
fn ticket_record(key: &str, repo: &str) -> Record {
    let job = Job {
        kind: Kind::Mine,
        repo,
        pr: "",
        ticket: key,
        folder: None,
        input: "",
        short: false,
    };
    Record {
        id: job.name(),
        key: key.into(),
        ..Record::default()
    }
}

/// Your session as `wanted` names it (its id, PR or key), started in `folder` with `prompt`; `ticket` labels the job.
fn launch_yours(
    state_dir: &StateDir,
    wanted: Record,
    ticket: &str,
    (folder, prompt): (&Path, &str),
) -> Result<String, String> {
    let mut conn = store::open(&state_dir.db())?;
    crate::end::reap(&mut conn, state_dir)?;
    let claude = env::claude()?;
    let now = clock::now();
    let pr = wanted.pr.clone();
    let wanted = Record {
        kind: Kind::Mine,
        job: Kind::Mine.word().into(),
        claude: env::new_claude_id()?,
        since: now,
        began: now,
        state: "starting".into(),
        folder: folder.display().to_string(),
        ..wanted
    };
    let (id, resume) = match record::claim(&mut conn, &wanted, true)? {
        Claim::Has(_) => return Err("your session on it runs already".into()),
        Claim::Placed(id) => (id, false),
        Claim::Resumed(id) => (id, true),
    };
    let session = record::get(&conn, &id)?.ok_or_else(|| format!("{id} is not kept"))?;
    let mut command = vec![
        claude.display().to_string(),
        if resume { "--resume" } else { "--session-id" }.into(),
        session.claude.clone(),
        "--name".into(),
        id.clone(),
    ];
    command.push(prompt.to_string());
    let setup = start::Setup {
        dir: Some(folder.to_path_buf()),
        env: Vec::new(),
        unset: env::MARKS.map(String::from).to_vec(),
    };
    let label = start::Job {
        job: Kind::Mine.word(),
        ticket,
        pr: &pr,
    };
    match Launch::new(state_dir).start(&id, &label, &setup, &command) {
        Ok(()) => record::set_state(&mut conn, &id, Session::Working)?,
        Err(why) => {
            record::set_state(&mut conn, &id, Session::Ended)?;
            return Err(why);
        }
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_session_on_a_ticket_is_named_like_every_session() {
        let record = ticket_record("API-4725", "orders");
        assert_eq!(record.id, "API-4725-orders-mine");
        assert_eq!(record.key, "API-4725");
    }
}
