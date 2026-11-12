//! Starting a session for a job: claim its place, then claude in a host, set up the same way for every kind. A kind
//! gives only its `Options`; the environment, the Docker config, the folder trust, the guard, the attribution off and
//! the id of Claude's session are the same for all.
use std::path::{Path, PathBuf};
use std::time::Duration;

use prw_core::fable::Fable;
use prw_core::git::{said, Git};
use prw_core::prkey::PrKey;
use prw_core::session::{env, start};
use prw_core::statedir::StateDir;
use prw_core::{clock, log, paths, store};
use serde_json::{json, Value};

use prw_core::session::Kind;

use crate::end;
use crate::keys::Keys;
use crate::options::{self, Job, Options};
use crate::record::{self, Claim, Record};
use crate::Session;

/// What a start did.
#[derive(Debug, PartialEq, Eq)]
pub enum Started {
    Started(String),
    /// A live session already holds the PR (or the ticket): none was started.
    Has(String),
}

/// Starts the session of `job`, or says why none started. A session of this PR (or ticket) and kind that ended is
/// taken up again with `claude --resume`, unless the kind's table says it does not (a review pass is a new session).
pub fn start(state_dir: &StateDir, job: &Job) -> Result<Started, String> {
    start_as(state_dir, job, prw_guard::spec(job.kind).resumes, None)
}

/// `start`, and the PR's ended session of the kind is taken up again whatever the kind says: the review of your own
/// PR is one conversation with its memory.
pub fn start_resuming(state_dir: &StateDir, job: &Job) -> Result<Started, String> {
    start_as(state_dir, job, true, None)
}

/// `start`, and the new session goes on in the Claude conversation `claude` (`claude --resume`): a plan's build knows
/// what the plan read.
pub fn start_from(state_dir: &StateDir, job: &Job, claude: &str) -> Result<Started, String> {
    start_as(state_dir, job, false, Some(claude))
}

fn start_as(
    state_dir: &StateDir,
    job: &Job,
    resumes: bool,
    from: Option<&str>,
) -> Result<Started, String> {
    let mut conn = store::open(&state_dir.db())?;
    end::reap(&mut conn, state_dir)?;
    // a session that goes on in a conversation is a resume, which no limit held before
    if from.is_none() {
        if let Some(why) = crate::usage::held(&mut conn, state_dir, job.kind, clock::now())? {
            return Err(why);
        }
    }
    let claude = env::claude()?;
    let wanted = Record {
        id: job.name(),
        kind: job.kind,
        key: job.ticket.into(),
        pr: job.pr_key(),
        job: job.kind.word().into(),
        claude: match from {
            Some(claude) => claude.into(),
            None => env::new_claude_id()?,
        },
        since: clock::now(),
        began: clock::now(),
        state: "starting".into(),
        folder: job
            .folder
            .as_ref()
            .map_or_else(String::new, |folder| folder.display().to_string()),
        ..Record::default()
    };
    let (id, resume) = match record::claim(&mut conn, &wanted, resumes)? {
        Claim::Has(id) => return Ok(Started::Has(id)),
        Claim::Placed(id) => (id, from.is_some()),
        Claim::Resumed(id) => (id, true),
    };
    let session = record::get(&conn, &id)?.ok_or_else(|| format!("{id} is not kept"))?;
    go(&mut conn, state_dir, job, &session, &claude, resume)?;
    Ok(Started::Started(id))
}

/// Starts the session again from its record, in a new host with `claude --resume`: a SessionEnd with no done, or the
/// page's terminal on a session whose host ended. Its folder, model and words are the kind's, as at its first start.
pub fn resume(state_dir: &StateDir, id: &str) -> Result<(), String> {
    resume_with(state_dir, id, "")
}

impl Record {
    /// This ended session goes on with `text`. Origin is fetched in its folder first, so a session taken up days
    /// later reads today's main: its own `git fetch` is refused. The session still goes on when the fetch fails.
    pub fn go_on(&self, state_dir: &StateDir, text: &str) -> Result<(), String> {
        if !self.folder.is_empty() {
            let fetched = Git::find().and_then(|git| {
                git.run(Path::new(&self.folder), &["fetch", "--quiet", "origin"])
                    .map_err(said)
            });
            if let Err(why) = fetched {
                log::action(&format!(
                    "{}: origin not fetched before it goes on: {why}",
                    self.id
                ));
            }
        }
        resume_with(state_dir, &self.id, text)
    }
}

/// `resume`, and the session hears `input` first (a resumed conversation has its first prompt already).
pub fn resume_with(state_dir: &StateDir, id: &str, input: &str) -> Result<(), String> {
    let mut conn = store::open(&state_dir.db())?;
    let session = record::get(&conn, id)?.ok_or_else(|| format!("no session {id} is kept"))?;
    let kind = session.kind;
    if kind == Kind::Mine {
        return Err("mine is no kind of session".into());
    }
    let pr = session
        .pr
        .parse::<PrKey>()
        .map_or(String::new(), |pr| pr.number().to_string());
    let repo = session.repo();
    let job = Job {
        kind,
        repo,
        pr: &pr,
        ticket: &session.key,
        folder: Some(session.folder.clone())
            .filter(|folder| !folder.is_empty())
            .map(PathBuf::from),
        input,
        short: false,
    };
    let claude = env::claude()?;
    record::restart(&mut conn, id, clock::now())?;
    go(&mut conn, state_dir, &job, &session, &claude, true)
}

/// Runs the claimed session's program in its host; the record is Working once the host answers, ended if it cannot.
fn go(
    conn: &mut store::Connection,
    state_dir: &StateDir,
    job: &Job,
    session: &Record,
    claude: &Path,
    resume: bool,
) -> Result<(), String> {
    let mut options = options::of(job, state_dir, &session.id);
    if let Some(effort) = Fable::fall_back(
        conn,
        clock::now(),
        &options.model.name,
        &options.model.effort,
    ) {
        log::action(&format!("{}: Fable limit, on Opus", session.id));
        options.model.name = "opus".to_string();
        options.model.effort = effort;
    }
    options.end_standing(job);
    if resume {
        // the host it replaces may still be going down
        end::wait_gone(state_dir, &session.host, Duration::from_secs(5));
        if state_dir.session_info(&session.host).is_ok() {
            record::set_state(conn, &session.id, Session::Ended)?;
            return Err(format!("session {} is still running", session.id));
        }
    }
    // before its program runs: its guard reads the file at its first call
    Keys { state_dir, conn }.at_launch(session);
    match run(state_dir, job, session, &options, claude, resume) {
        Ok(()) => record::set_state(conn, &session.id, Session::Working),
        Err(why) => {
            record::set_state(conn, &session.id, Session::Ended)?;
            Err(why)
        }
    }
}

fn run(
    state_dir: &StateDir,
    job: &Job,
    session: &Record,
    options: &Options,
    claude: &Path,
    resume: bool,
) -> Result<(), String> {
    let (id, prw) = (
        &session.id,
        std::env::current_exe().map_err(|why| why.to_string())?,
    );
    std::fs::create_dir_all(&options.folder)
        .map_err(|why| format!("{} cannot be made: {why}", options.folder.display()))?;
    env::trust(&options.folder)?;
    let mut command = vec![
        claude.display().to_string(),
        if resume { "--resume" } else { "--session-id" }.into(),
        session.claude.clone(),
        "--name".into(),
        id.clone(),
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
    if let Some(file) = &options.system {
        command.extend([
            "--append-system-prompt-file".into(),
            file.display().to_string(),
        ]);
    }
    let tickets = state_dir.settings().setting("tickets_dir");
    if let Some(dir) = tickets_folder(tickets.as_str().unwrap_or(""), options.words) {
        command.extend(["--add-dir".into(), dir.display().to_string()]);
    }
    if let Some(plugin) = session_skills(state_dir, options.words) {
        command.extend(["--plugin-dir".into(), plugin.display().to_string()]);
    }
    // the ticket's `$WORK`: the guard names it (`settings_json`), and Claude Code must too, or its first `ls` is refused
    if let Some(work) = ticket_work(state_dir, options.words, job.ticket) {
        std::fs::create_dir_all(&work)
            .map_err(|why| format!("{} cannot be made: {why}", work.display()))?;
        command.extend(["--add-dir".into(), work.display().to_string()]);
    }
    command.extend([
        "--settings".into(),
        settings_json(&prw, state_dir, options, job, id).to_string(),
    ]);
    let prompt = first_words(resume, job, options);
    if !prompt.is_empty() {
        command.push(prompt.to_string());
    }
    let setup = start::Setup {
        dir: Some(options.folder.clone()),
        env: environment(state_dir, &prw, job, id),
        unset: env::MARKS.map(String::from).to_vec(),
    };
    let label = start::Job {
        job: job.kind.word(),
        ticket: job.ticket,
        pr: &session.pr,
    };
    state_dir.start_session(id, &label, &setup, &command)
}

/// The conversation of a resumed session already has its first prompt: it hears only what the job brings.
fn first_words<'a>(resume: bool, job: &'a Job, options: &'a Options) -> &'a str {
    if resume {
        job.input
    } else {
        &options.prompt
    }
}

/// The plugin folder of the session-only skills, for a kind whose skills include one of them; none while the folder
/// is not there (Claude Code refuses a plugin folder it cannot find).
fn session_skills(state_dir: &StateDir, kind: Kind) -> Option<PathBuf> {
    let folder = state_dir.session_skills();
    let wanted = prw_guard::spec(kind)
        .skills
        .iter()
        .any(|skill| paths::SESSION_ONLY.contains(skill));
    (wanted && folder.is_dir()).then_some(folder)
}

/// The `tickets_dir` a review may search (the guard's limits name it for a review only): Claude Code refuses a read
/// outside the session's folders in don't-ask mode, so it goes with `--add-dir`. `~` is the home folder; none when
/// the setting is empty or the folder is missing.
fn tickets_folder(setting: &str, kind: Kind) -> Option<PathBuf> {
    if setting.is_empty() || !matches!(kind, Kind::Review) {
        return None;
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let dir = match (setting.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(setting),
    };
    dir.is_dir().then_some(dir)
}

/// A plan or build session's ticket folder (`$WORK`), the one place the guard and `--add-dir` both take it from.
fn ticket_work(state_dir: &StateDir, kind: Kind, ticket: &str) -> Option<PathBuf> {
    (kind.on_ticket() && !ticket.is_empty()).then(|| state_dir.ticket_work(ticket))
}

/// The same for every kind: whose session it is, where `prw` and the state folder are, the Docker config, and gh
/// opening no page.
fn environment(state_dir: &StateDir, prw: &Path, job: &Job, id: &str) -> Vec<(String, String)> {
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
    let host = state_dir
        .settings()
        .watched()
        .into_iter()
        .find(|repo| repo.name == job.repo)
        .map(|repo| repo.host)
        .filter(|host| !host.is_empty() && host != "github.com");
    env.extend(host.map(|host| ("GH_HOST".to_string(), host)));
    env.extend(state_dir.docker_env());
    env
}

/// The folders a session may only read: a plan or build session, the skills (`~/.claude/skills`, and the copies the
/// session-only ones are links to); any other session, the folder of each skill its kind lists (the link and the
/// copy), so a skill's step files in `references/` open with it; a fix session besides, the rules file of
/// prw-pr-implement that its own skill sends it to and the team's `verify-changes` skill.
fn read_folders(state_dir: &StateDir, kind: Kind, on_ticket: bool) -> Vec<String> {
    let copies = state_dir.join("skills");
    if on_ticket {
        return vec!["~/.claude/skills".into(), copies.display().to_string()];
    }
    let mut folders: Vec<String> = prw_guard::spec(kind)
        .skills
        .iter()
        .flat_map(|skill| {
            [
                format!("~/.claude/skills/{skill}"),
                copies.join(skill).display().to_string(),
            ]
        })
        .collect();
    if matches!(kind, Kind::Fix) {
        folders.push(
            copies
                .join("prw-pr-implement/references")
                .display()
                .to_string(),
        );
        folders.push("~/.claude/skills/verify-changes".into());
    }
    folders
}

/// The `--settings` of a launch: the guard before every tool call, the hooks that tell prw what the session does
/// (`prw event`), what the kind's table allows, the attribution off
/// (no "Co-Authored-By" in a commit, no "Generated with" line in a PR) and no suggested prompt.
fn settings_json(
    prw: &Path,
    state_dir: &StateDir,
    options: &Options,
    job: &Job,
    id: &str,
) -> Value {
    // a plan or build session also writes its ticket's folder and reads the skills (never writes them)
    let on_ticket = options.words.on_ticket() && !job.ticket.is_empty();
    let mut folders = vec![options.folder.clone()];
    folders.extend(ticket_work(state_dir, options.words, job.ticket));
    let limits = json!({
        "kind": options.words.word(),
        "folders": folders,
        "read": read_folders(state_dir, options.words, on_ticket),
        "jira_keys": [job.ticket],
        "keys_file": if on_ticket { state_dir.session_keys(id) } else { PathBuf::new() },
        "tickets_dir": state_dir.settings().setting("tickets_dir").as_str().unwrap_or(""),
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
    if prw_guard::spec(options.words).builds {
        allow.push("Bash".into());
    }
    let event = |word: &str| json!([{"type": "command", "command": format!("\"{}\" event {id} {word}", prw.display())}]);
    // a ticket's own session shows its PRs' state at the bottom of its window and under each prompt typed there
    let story = |word: &str| format!("\"{}\" event {id} {word}", prw.display());
    let mut settings = json!({
        "hooks": {
            "PreToolUse": [{"matcher": "*", "hooks": [{"type": "command", "command": guard}]}],
            "UserPromptSubmit": [{"hooks": [{"type": "command", "command": story("prompt")}]}],
            "Stop": [{"hooks": event("stop")}],
            "Notification": [
                {"matcher": "permission_prompt", "hooks": event("approval")},
                {"matcher": "idle_prompt", "hooks": event("idle")},
            ],
            "SessionEnd": [{"hooks": event("end")}],
            "PostToolUse": [{"matcher": "*", "hooks": event("tool")}],
        },
        "permissions": {"allow": allow},
        "attribution": {"commit": "", "pr": "", "sessionUrl": false},
        "promptSuggestionEnabled": false,
    });
    if !job.ticket.is_empty() {
        settings["statusLine"] = json!({"type": "command", "command": story("status")});
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_review_adds_the_tickets_folder_when_it_exists() {
        let dir = std::env::temp_dir();
        let set = dir.to_string_lossy().into_owned();
        assert_eq!(tickets_folder(&set, Kind::Review), Some(dir));
        assert_eq!(tickets_folder(&set, Kind::Build), None);
        assert_eq!(tickets_folder("", Kind::Review), None);
        assert_eq!(tickets_folder("/no/such/folder-prw", Kind::Review), None);
    }

    #[test]
    fn every_kind_reads_the_folder_of_each_skill_it_lists_and_a_fix_session_a_few_more() {
        let state = StateDir::new("/s");
        for kind in Kind::ALL {
            let folders = read_folders(&state, kind, false);
            for skill in prw_guard::spec(kind).skills {
                assert!(
                    folders.contains(&format!("~/.claude/skills/{skill}")),
                    "{kind:?} cannot read the link of {skill}"
                );
                assert!(
                    folders.contains(&format!("/s/skills/{skill}")),
                    "{kind:?} cannot read the copy of {skill}"
                );
            }
        }
        let fix = read_folders(&state, Kind::Fix, false);
        for extra in [
            "/s/skills/prw-pr-implement/references",
            "~/.claude/skills/code-style-rules",
            "~/.claude/skills/verify-changes",
        ] {
            assert!(fix.contains(&extra.to_string()), "{extra}");
        }
        assert_eq!(
            read_folders(&state, Kind::Build, true),
            ["~/.claude/skills", "/s/skills"]
        );
        assert!(!read_folders(&state, Kind::Review, false)
            .iter()
            .any(|folder| folder == "~/.claude" || folder.ends_with("skills")));
    }

    #[test]
    fn a_resumed_window_hears_only_the_job_s_words() {
        let job = Job {
            kind: Kind::Review,
            repo: "orders",
            pr: "201",
            ticket: "",
            folder: None,
            input: "the news",
            short: false,
        };
        let mut options = options::of(&job, &StateDir::new("/no/such/state"), "orders-201-review");
        options.prompt = "first prompt".into();
        assert_eq!(first_words(true, &job, &options), "the news");
        assert_eq!(first_words(false, &job, &options), "first prompt");
    }
}
