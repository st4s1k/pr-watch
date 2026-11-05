//! A session of yours on a PR or a ticket: your own Claude in your folder of the repo, with a first prompt PR Watch hands it. It is
//! no job of PR Watch's: no guard, no hooks, none of PR Watch's marks, and no limit of Settings › Usage holds it. It
//! has a record (kind `mine`) so the PR or ticket knows it, the Sessions sheet lists it and the page's terminal opens it.
use std::path::Path;

use prw_core::session::{env, start};
use prw_core::{clock, paths, store};

use crate::record::{self, Claim, Record};

/// The kind of the record of a session of yours.
pub const KIND: &str = "mine";

/// Opens your session on `<repo>#<number>` in `folder` with `prompt`, or takes the one it had up again; returns its id.
pub fn open(
    state_dir: &Path,
    repo: &str,
    number: &str,
    folder: &Path,
    prompt: &str,
) -> Result<String, String> {
    let wanted = Record {
        id: format!("{KIND}-{}-{number}", repo.to_lowercase()),
        pr: format!("{repo}#{number}"),
        ..Record::default()
    };
    launch_yours(state_dir, wanted, "", (folder, prompt))
}

/// Opens your session on the ticket `key` (no PR yet) in `folder` with `prompt`, or takes the one it had up again;
/// returns its id. A session of PR Watch's on the ticket, or yours, is a refusal.
pub fn open_ticket(
    state_dir: &Path,
    key: &str,
    folder: &Path,
    prompt: &str,
) -> Result<String, String> {
    let wanted = Record {
        id: format!("{KIND}-{}", key.to_lowercase()),
        key: key.into(),
        ..Record::default()
    };
    launch_yours(state_dir, wanted, key, (folder, prompt))
}

/// Your session as `wanted` names it (its id, PR or key), started in `folder` with `prompt`; `ticket` labels the job.
fn launch_yours(
    state_dir: &Path,
    wanted: Record,
    ticket: &str,
    (folder, prompt): (&Path, &str),
) -> Result<String, String> {
    let mut conn = store::open(&paths::db(state_dir))?;
    crate::end::reap(&mut conn, state_dir)?;
    let claude = env::claude()?;
    let now = clock::now();
    let pr = wanted.pr.clone();
    let wanted = Record {
        kind: KIND.into(),
        job: KIND.into(),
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
        job: KIND,
        ticket,
        pr: &pr,
    };
    match start::run(state_dir, &id, &label, &setup, &command) {
        Ok(()) => record::set_state(&mut conn, &id, "working")?,
        Err(why) => {
            record::set_state(&mut conn, &id, "ended")?;
            return Err(why);
        }
    }
    Ok(id)
}
