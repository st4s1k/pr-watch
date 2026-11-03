//! A session of yours on a PR: your own Claude in your folder of the repo, with a first prompt PR Watch hands it. It is
//! no job of PR Watch's: no guard, no hooks, none of PR Watch's marks, and no limit of Settings › Usage holds it. It
//! has a record (kind `mine`) so the PR knows it, the Sessions sheet lists it and the page's terminal opens it.
use std::path::Path;

use prw_core::session::{env, start};
use prw_core::{clock, paths, settings, store};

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
    let mut conn = store::open(&paths::db(state_dir))?;
    crate::end::reap(&mut conn, state_dir)?;
    let claude = env::claude()?;
    let pr = format!("{repo}#{number}");
    let now = clock::now();
    let wanted = Record {
        id: format!("{KIND}-{}-{number}", repo.to_lowercase()),
        kind: KIND.into(),
        pr: pr.clone(),
        job: KIND.into(),
        claude: env::new_claude_id()?,
        since: now,
        began: now,
        state: "starting".into(),
        folder: folder.display().to_string(),
        ..Record::default()
    };
    let (id, resume) =
        match record::claim(&mut conn, &wanted, settings::session_cap(state_dir), true)? {
            Claim::Has(_) => return Err("your session on it runs already".into()),
            Claim::Waits { live, cap } => {
                return Err(format!("{live} sessions run, the cap is {cap}"));
            }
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
        ticket: "",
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
