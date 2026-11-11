//! `prw pr-edit`: a session asks PR Watch to change its PR's title, description or base. No session writes on GitHub:
//! PR Watch makes the edit through `Github`, says in the Activity which session asked, and keeps a note that the
//! description was edited, which `prw reply <id> <text> --description` finds.
use std::path::Path;

use prw_core::github::{Edit, Github};
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{clock, keep, log, paths, settings};
use prw_pr::engine::Ctx;
use prw_sessions::record;

/// The note kept for a PR whose title or description a session had edited, until a reply uses it up.
const EDITED: &str = "description_edited";

/// The note of one PR's edited title or description.
pub struct Edited<'a>(pub &'a str);

impl Edited<'_> {
    /// Whether a session had the PR's title or description edited since the last `used`.
    pub fn is_kept(&self, conn: &prw_core::store::Connection) -> bool {
        keep::note_get(conn, EDITED, self.0).is_ok_and(|note| note.is_some())
    }

    /// The edit is used up: the findings it closed are closed.
    pub fn used(&self, conn: &mut prw_core::store::Connection) {
        let _ = keep::note_del(conn, EDITED, self.0);
    }
}

/// One session's ask to edit one PR.
pub struct Ask<'a, 'c> {
    pub ctx: &'a mut Ctx<'c>,
    pub state_dir: &'a Path,
    pub pr: &'a PrKey,
    pub session: &'a str,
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
    fn owns(&self, session: &record::Record, key: &str) -> Result<bool, Failure> {
        if session.pr == key {
            return Ok(true);
        }
        let picture = self.ctx.picture(key)?;
        let mut tickets = vec![paths::ticket_of(&session.key).to_string()];
        tickets.extend(
            std::fs::read_to_string(paths::session_keys(self.state_dir, &session.id))
                .unwrap_or_default()
                .lines()
                .map(|line| paths::ticket_of(line.trim()).to_string()),
        );
        let ticket = paths::ticket_of(&picture.ticket);
        Ok(picture.mine && !ticket.is_empty() && tickets.iter().any(|own| own == ticket))
    }

    /// The edit of `pr` that `session` asked for. Each refusal is one line.
    pub fn run(self, edit: &Edit) -> Result<String, Failure> {
        let (pr, state_dir) = (self.pr, self.state_dir);
        if edit.title.is_none() && edit.body_file.is_none() && edit.base.is_none() {
            return Err(usage(
            "usage: prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>]",
        ));
        }
        let key = pr.to_string();
        let session = record::get(self.ctx.conn, self.session)
            .map_err(usage)?
            .ok_or_else(|| refused("prw pr-edit is for a session PR Watch started"))?;
        if !self.owns(&session, &key)? {
            return Err(refused(format!("{key} is not your PR")));
        }
        let repo = settings::repo(state_dir, pr.repo())
            .ok_or_else(|| refused(format!("{key} is not a watched repo")))?;
        if let Some(base) = edit.base {
            if session.kind == Kind::Fix {
                return Err(refused("a fix session never sets the base"));
            }
            let github = Github::find().map_err(usage)?;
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
        Github::find()
            .map_err(usage)?
            .pr(&repo, pr.number())
            .edit(edit)
            .landed()
            .map_err(refused)?;
        // only a fix session closes a finding by the edit
        if session.kind == Kind::Fix && (edit.title.is_some() || edit.body_file.is_some()) {
            keep::note_put(self.ctx.conn, EDITED, &key, &clock::stamp(self.ctx.now))?;
        }
        log::action(&format!(
            "{key}: {} edited, asked by {}",
            named(edit),
            session.id
        ));
        Ok(format!("{key} edited\n"))
    }
}
