//! `prw pr-edit`: a session asks PR Watch to change its PR's title, description or base: a session PR Watch started, or
//! a session of yours that holds the PR (title and description only). No session writes on GitHub:
//! PR Watch makes the edit through `Github`, says in the Activity which session asked, and keeps a note that the
//! description was edited, which `prw settled <id> no-code` finds.
use prw_core::config::Settings;
use std::path::Path;

use prw_core::github::{Edit, Github};
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{clock, keep, log, paths};
use prw_pr::engine::Ctx;
use prw_sessions::{owner::Owner, record::Record};

/// The note kept for a PR whose title or description a session had edited, until a reply uses it up.
const EDITED: &str = "description_edited";

/// The note of one PR's edited title or description.
pub struct Edited<'a>(pub &'a str);

impl Edited<'_> {
    /// Whether a session had the PR's title or description edited since the last `used`.
    pub fn is_kept(&self, conn: &prw_core::store::Connection) -> bool {
        keep::Keep::on(conn)
            .note_get(EDITED, self.0)
            .is_ok_and(|note| note.is_some())
    }

    /// The edit is used up: the findings it closed are closed.
    pub fn used(&self, conn: &mut prw_core::store::Connection) {
        let _ = keep::Keep::on(conn).note_del(EDITED, self.0);
    }
}

/// One session's ask to edit one PR.
pub struct Ask<'a, 'c> {
    pub ctx: &'a mut Ctx<'c>,
    pub state_dir: &'a StateDir,
    pub pr: &'a PrKey,
    /// The session PR Watch started (its `PR_WATCH_BACKGROUND`); none in a shell of yours.
    pub session: Option<&'a str>,
}

/// Who asks for the edit.
enum Asker {
    /// A session PR Watch started.
    Ours(Box<Record>),
    /// The session of yours that holds the PR, by the name the card gives it.
    Yours(String),
}

impl Asker {
    fn name(&self) -> &str {
        match self {
            Self::Ours(session) => &session.id,
            Self::Yours(name) => name,
        }
    }

    /// Why this asker may not set the base; none for a build session.
    fn no_base(&self) -> Option<&'static str> {
        match self {
            Self::Ours(session) if session.kind == Kind::Fix => {
                Some("a fix session never sets the base")
            }
            Self::Ours(_) => None,
            Self::Yours(_) => Some("only PR Watch's build session sets the base"),
        }
    }

    /// Whether the edit closes a finding about the description: a build session's never does.
    fn closes_findings(&self) -> bool {
        !matches!(self, Self::Ours(session) if session.kind != Kind::Fix)
    }
}

/// The first line (from 1) where the description on GitHub differs from the file's text; none when they are the same.
/// Line ends and the blank lines at the end do not count: GitHub may keep `\r\n` and a last newline.
fn first_difference(file: &str, shown: &str) -> Option<usize> {
    let lines = |text: &str| -> Vec<String> {
        text.trim_end()
            .lines()
            .map(|line| line.trim_end_matches('\r').to_string())
            .collect()
    };
    let (want, got) = (lines(file), lines(shown));
    (0..want.len().max(got.len()))
        .find(|at| want.get(*at) != got.get(*at))
        .map(|at| at + 1)
}

/// What the session asked for, as the Activity line says it.
fn named(edit: &Edit) -> String {
    [
        ("title", edit.title.is_some()),
        ("description", edit.body_file.is_some()),
        ("base", edit.base.is_some()),
    ]
    .iter()
    .filter(|(_, asked)| *asked)
    .map(|(what, _)| *what)
    .collect::<Vec<_>>()
    .join(", ")
}

impl Ask<'_, '_> {
    /// Whether the PR belongs to the session: its own, or a PR of yours that names the session's ticket.
    fn owns(&self, session: &Record, key: &str) -> Result<bool, Failure> {
        if session.pr == key {
            return Ok(true);
        }
        let picture = self.ctx.picture(key)?;
        let mut tickets = vec![paths::ticket_of(&session.key).to_string()];
        tickets.extend(
            std::fs::read_to_string(self.state_dir.session_keys(&session.id))
                .unwrap_or_default()
                .lines()
                .map(|line| paths::ticket_of(line.trim()).to_string()),
        );
        let ticket = paths::ticket_of(&picture.ticket);
        Ok(picture.mine && !ticket.is_empty() && tickets.iter().any(|own| own == ticket))
    }

    /// Who asks: the session PR Watch started when it owns the PR, else the session of yours that holds the PR.
    fn asker(&self, key: &str) -> Result<Asker, Failure> {
        let ours = match self.session {
            Some(id) => Record::get(self.ctx.conn, id).map_err(usage)?,
            None => None,
        };
        if let Some(session) = ours {
            return if self.owns(&session, key)? {
                Ok(Asker::Ours(Box::new(session)))
            } else {
                Err(refused(format!("{key} is not your PR")))
            };
        }
        let picture = self.ctx.picture(key)?;
        Owner::of(key, &picture.ticket, &picture.branch)
            .session(self.ctx.conn, self.state_dir)
            .filter(|_| picture.mine)
            .map(Asker::Yours)
            .ok_or_else(|| refused(format!("{key}: no session of yours holds it")))
    }

    /// The edit of `pr` that the session asked for. Each refusal is one line.
    pub fn run(self, edit: &Edit) -> Result<String, Failure> {
        let (pr, state_dir) = (self.pr, self.state_dir);
        if edit.title.is_none() && edit.body_file.is_none() && edit.base.is_none() {
            return Err(usage(
            "usage: prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>]",
        ));
        }
        let key = pr.to_string();
        let asker = self.asker(&key)?;
        let repo = Settings::of(state_dir)
            .repo(pr.repo())
            .ok_or_else(|| refused(format!("{key} is not a watched repo")))?;
        if let Some(base) = edit.base {
            if let Some(why) = asker.no_base() {
                return Err(refused(why));
            }
            let github = Github::find().map_err(|e| usage(e.to_string()))?;
            let picture = self.ctx.picture(&key)?;
            let found = github
                .merged_under(&repo, &picture.base, &picture.main)
                .map_err(|why| refused(format!("no answer about {}: {why}", picture.base)))?;
            if let Some((number, _)) = found {
                return Err(refused(format!(
                "#{number} merged: Auto-rebase sets the base of {key}, you do not ({base} was asked)"
            )));
            }
        }
        if edit
            .body_file
            .is_some_and(|file| !Path::new(file).is_file())
        {
            return Err(refused("--body-file is no file"));
        }
        let github = Github::find().map_err(|e| usage(e.to_string()))?;
        let github_pr = github.pr(&repo, pr.number());
        github_pr
            .edit(edit)
            .landed()
            .map_err(|e| refused(e.to_string()))?;
        if asker.closes_findings() && (edit.title.is_some() || edit.body_file.is_some()) {
            keep::Keep::on(self.ctx.conn).note_put(EDITED, &key, &clock::stamp(self.ctx.now))?;
        }
        log::action(&format!(
            "{key}: {} edited, asked by {}",
            named(edit),
            asker.name()
        ));
        let differs = edit
            .body_file
            .and_then(|file| std::fs::read_to_string(file).ok())
            .zip(github_pr.view("body").ok())
            .and_then(|(file, shown)| first_difference(&file, shown["body"].as_str()?));
        Ok(match differs {
            Some(line) => format!(
                "{key} edited, the description on GitHub differs from your file at line {line}\n"
            ),
            None => format!("{key} edited\n"),
        })
    }
}
