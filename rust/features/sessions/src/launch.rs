//! Starting a session for a job: claim its place, then claude in a host, set up the same way for every kind. A kind
//! gives only its `Options`; the environment, the Docker config, the folder trust, the guard, the attribution off and
//! the id of Claude's session are the same for all.
use std::path::{Path, PathBuf};

use prw_core::session::{env, start};
use prw_core::{clock, paths, settings, store};
use serde_json::{json, Value};

use crate::options::{self, Job, Options};
use crate::record::{self, Claim, Record};

/// What a start did.
#[derive(Debug, PartialEq, Eq)]
pub enum Started {
    Started(String),
    /// A live session already holds the PR (or the ticket): none was started.
    Has(String),
    /// The cap is full: the job waits its turn.
    Waits {
        live: usize,
        cap: usize,
    },
}

/// Starts the session of `job`, or says why none started.
pub fn start(state_dir: &Path, job: &Job) -> Result<Started, String> {
    let mut conn = store::open(&paths::db(state_dir))?;
    record::reap(&mut conn, state_dir)?;
    let claude = env::claude()?;
    let wanted = Record {
        id: job.name(),
        kind: job.kind.spec().name.into(),
        key: job.ticket.into(),
        pr: job.pr_key(),
        job: job.kind.spec().name.into(),
        host: String::new(),
        claude: env::new_claude_id()?,
        since: clock::now(),
        state: "starting".into(),
    };
    let id = match record::claim(&mut conn, &wanted, settings::session_cap(state_dir))? {
        Claim::Has(id) => return Ok(Started::Has(id)),
        Claim::Waits { live, cap } => return Ok(Started::Waits { live, cap }),
        Claim::Placed(id) => id,
    };
    let options = options::of(job, state_dir, &id);
    match run(state_dir, job, &wanted, &id, &options, &claude) {
        Ok(()) => record::set_state(&mut conn, &id, "working")?,
        Err(why) => {
            record::set_state(&mut conn, &id, "ended")?;
            return Err(why);
        }
    }
    Ok(Started::Started(id))
}

fn run(
    state_dir: &Path,
    job: &Job,
    wanted: &Record,
    id: &str,
    options: &Options,
    claude: &Path,
) -> Result<(), String> {
    let prw = std::env::current_exe().map_err(|why| why.to_string())?;
    std::fs::create_dir_all(&options.folder)
        .map_err(|why| format!("{} cannot be made: {why}", options.folder.display()))?;
    env::trust(&options.folder)?;
    let mut command = vec![
        claude.display().to_string(),
        "--session-id".into(),
        wanted.claude.clone(),
        "--name".into(),
        id.into(),
        "--permission-mode".into(),
        "dontAsk".into(),
    ];
    for (flag, value) in [
        ("--model", &options.model.name),
        ("--effort", &options.model.effort),
    ] {
        if !value.is_empty() {
            command.extend([flag.to_string(), value.clone()]);
        }
    }
    command.extend([
        "--settings".into(),
        settings_json(&prw, options, job).to_string(),
        options.prompt.clone(),
    ]);
    let setup = start::Setup {
        dir: Some(options.folder.clone()),
        env: environment(state_dir, &prw, job, id),
        unset: env::MARKS.map(String::from).to_vec(),
    };
    let label = start::Job {
        job: job.kind.spec().name,
        ticket: job.ticket,
        pr: &wanted.pr,
    };
    start::run(state_dir, id, &label, &setup, &command)
}

/// The same for every kind: whose session it is, where `prw` and the state folder are, the Docker config, and gh
/// opening no page.
fn environment(state_dir: &Path, prw: &Path, job: &Job, id: &str) -> Vec<(String, String)> {
    let mut path: Vec<PathBuf> = prw.parent().map(Path::to_path_buf).into_iter().collect();
    path.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let mut env = vec![
        ("PR_WATCH_BACKGROUND".to_string(), id.to_string()),
        ("PRW_STATE_DIR".into(), state_dir.display().to_string()),
        ("GH_BROWSER".into(), "true".into()),
        (
            "PATH".into(),
            std::env::join_paths(path)
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        ),
    ];
    let host = settings::watched(state_dir)
        .into_iter()
        .find(|repo| repo.name == job.repo)
        .map(|repo| repo.host)
        .filter(|host| !host.is_empty() && host != "github.com");
    env.extend(host.map(|host| ("GH_HOST".to_string(), host)));
    env.extend(env::docker(state_dir));
    env
}

/// The `--settings` of a launch: the guard before every tool call, what the kind's table allows, the attribution off
/// (no "Co-Authored-By" in a commit, no "Generated with" line in a PR) and no suggested prompt.
fn settings_json(prw: &Path, options: &Options, job: &Job) -> Value {
    let limits = json!({
        "kind": options.words.spec().name,
        "folders": [options.folder],
        "jira_keys": [job.ticket],
        "prw": prw,
    });
    let guard = format!(
        "\"{}\" guard '{}'",
        prw.display(),
        limits.to_string().replace('\'', "'\\''")
    );
    let mut allow = prw_guard::permissions(options.words);
    allow.extend(["Read", "Write", "Edit", "Glob", "Grep"].map(String::from));
    // The repo's own build and test commands are many; the guard (above) checks every one of them, so the kinds that
    // build may run any Bash call that passes it.
    if options.words.spec().builds {
        allow.push("Bash".into());
    }
    json!({
        "hooks": {"PreToolUse": [{"matcher": "*", "hooks": [{"type": "command", "command": guard}]}]},
        "permissions": {"allow": allow},
        "attribution": {"commit": "", "pr": "", "sessionUrl": false},
        "promptSuggestionEnabled": false,
    })
}
