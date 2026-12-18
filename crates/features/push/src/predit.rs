use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_types::binary::Binary;
use std::path::Path;

use prw_action::wire::Args;
use prw_core::git::Git;
use prw_core::githost::Edit;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_pr::engine::Ctx;
use prw_pr::prchange::{PrChange, Reviewers};
use prw_sessions::{owner::Owner, record::Record};
use prw_store::caller::Caller;
use prw_store::changed::Changed;
use prw_store::keep;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use prw_types::{clock, TicketKey};

const EDITED: &str = "description_edited";

pub struct Edited<'a>(pub &'a str);

impl Edited<'_> {
    pub fn is_kept(&self, conn: &prw_store::store::Db) -> bool {
        keep::Keep::on(conn)
            .note_get(EDITED, self.0)
            .is_ok_and(|note| note.is_some())
    }

    pub fn used(&self, conn: &mut prw_store::store::Db) {
        keep::Keep::on(conn)
            .note_del(EDITED, self.0)
            .or_log("edited note");
    }
}

pub struct Ask<'a, 'c> {
    pub ctx: &'a mut Ctx<'c>,
    pub state_dir: &'a StateDir,
    pub pr: &'a PrKey,
    pub caller: &'a Caller,
    pub host: &'a dyn GitHost,
    pub git: Option<&'a dyn Git>,
    pub resolve_login: bool,
}

pub struct Done {
    pub said: Result<String, Failure>,
    pub changes: Vec<Changed>,
}

pub fn asked(args: &Args) -> Result<(Edit, Reviewers), Failure> {
    for flag in [
        "--title",
        "--body-file",
        "--base",
        "--add-reviewer",
        "--remove-reviewer",
    ] {
        if args.has(flag) && args.flag(flag).is_none() {
            return Err(usage(format!("{flag} needs a value")));
        }
    }
    let value = |flag: &str| args.flag(flag).map(String::from);
    Ok((
        Edit {
            title: value("--title"),
            body_file: value("--body-file"),
            base: value("--base"),
        },
        Reviewers::of(args),
    ))
}

enum Asker {
    Ours(Box<Record>),
    Yours(String),
    Chat(String),
}

impl Asker {
    fn name(&self) -> &str {
        match self {
            Self::Ours(session) => session.id.as_str(),
            Self::Yours(name) | Self::Chat(name) => name,
        }
    }

    fn no_base(&self) -> Option<&'static str> {
        match self {
            Self::Ours(session) if session.kind == Kind::Fix => {
                Some("a fix session never sets the base")
            }
            Self::Ours(_) | Self::Chat(_) => None,
            Self::Yours(_) => Some("only PR Watch's build session sets the base"),
        }
    }

    fn closes_findings(&self) -> bool {
        !matches!(self, Self::Ours(session) if session.kind != Kind::Fix)
    }
}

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

fn named(edit: &Edit, reviewers: &Reviewers) -> String {
    [
        ("title", edit.title.is_some()),
        ("description", edit.body_file.is_some()),
        ("base", edit.base.is_some()),
        ("reviewers", !reviewers.is_empty()),
    ]
    .iter()
    .filter(|(_, asked)| *asked)
    .map(|(what, _)| *what)
    .collect::<Vec<_>>()
    .join(", ")
}

pub struct SessionPr<'a, 'c> {
    pub ctx: &'a Ctx<'c>,
    pub state_dir: &'a StateDir,
}

impl SessionPr<'_, '_> {
    pub fn owns(&self, session: &Record, key: &str) -> Result<bool, Failure> {
        if session.pr == key {
            return Ok(true);
        }
        let picture = self.ctx.picture(key)?;
        let mut tickets = vec![session
            .key
            .ticket()
            .map_or_else(|| session.key.to_string(), ToString::to_string)];
        tickets.extend(
            std::fs::read_to_string(self.state_dir.session_keys(&session.id))
                .ok()
                .unwrap_or_default()
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(|line| {
                    TicketKey::parse_unit(line)
                        .map_or_else(|_| line.to_string(), |(ticket, _)| ticket.to_string())
                }),
        );
        let Some(ref ticket) = picture.ticket else {
            return Ok(false);
        };
        Ok(picture.mine && tickets.iter().any(|own| own == ticket.as_str()))
    }

    pub fn check(&self, caller: &Caller, key: &str) -> Result<(), Failure> {
        let Caller::Session(id) = caller else {
            return Ok(());
        };
        let session = match id.parse() {
            Ok(sid) => Record::get(self.ctx.conn, &sid).map_err(usage)?,
            Err(_) => None,
        };
        match session {
            Some(one) if self.owns(&one, key)? => Ok(()),
            _ => Err(refused(format!("{key} is not your PR"))),
        }
    }
}

impl Ask<'_, '_> {
    fn owns(&self, session: &Record, key: &str) -> Result<bool, Failure> {
        SessionPr {
            ctx: self.ctx,
            state_dir: self.state_dir,
        }
        .owns(session, key)
    }

    fn asker(&self, key: &str) -> Result<Asker, Failure> {
        let ours = match self.caller {
            Caller::Chat(_) => return Ok(Asker::Chat(self.caller.by())),
            Caller::Session(id) => match id.parse() {
                Ok(sid) => Record::get(self.ctx.conn, &sid).map_err(usage)?,
                Err(_) => None,
            },
            Caller::You => None,
        };
        if let Some(session) = ours {
            return if self.owns(&session, key)? {
                Ok(Asker::Ours(Box::new(session)))
            } else {
                Err(refused(format!("{key} is not your PR")))
            };
        }
        let picture = self.ctx.picture(key)?;
        Owner::of(key, picture.ticket.as_ref(), &picture.branch, self.git)
            .session(self.ctx.conn, self.state_dir)
            .filter(|_| picture.mine)
            .map(Asker::Yours)
            .ok_or_else(|| refused(format!("{key}: no session of yours holds it")))
    }

    fn account(&self) -> Option<&dyn GitHost> {
        self.resolve_login.then_some(self.host)
    }

    fn refuse_merged_under(&self, repo: &Repo, base: &str) -> Result<(), Failure> {
        let key = self.pr.to_string();
        let picture = self.ctx.picture(&key)?;
        let found = self
            .host
            .merged_under(repo, &picture.base, &picture.main)
            .map_err(|why| refused(format!("no answer about {}: {why}", picture.base)))?;
        match found {
            Some((number, _)) => Err(refused(format!(
                "#{number} merged: Auto-rebase sets the base of {key}, you do not ({base} was asked)"
            ))),
            None => Ok(()),
        }
    }

    pub fn run(mut self, edit: &Edit, reviewers: &Reviewers) -> Result<Done, Failure> {
        let nothing = edit.title.is_none() && edit.body_file.is_none() && edit.base.is_none();
        if nothing && reviewers.is_empty() {
            return Err(usage(Binary::said(
                "usage: {bin} pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>] \
                 [--add-reviewer <login>] [--remove-reviewer <login>]",
            )));
        }
        let key = self.pr.to_string();
        let asker = self.asker(&key)?;
        if matches!(asker, Asker::Ours(_)) && !reviewers.is_empty() {
            return Err(refused("a work session never changes reviewers"));
        }
        let repo = self
            .pr
            .repo_name()
            .and_then(|name| Settings::of(self.state_dir).repo_with_login(&name, self.account()))
            .ok_or_else(|| refused(format!("{key} is not a watched repo")))?;
        if let Some(base) = edit.base.as_deref() {
            if let Some(why) = asker.no_base() {
                return Err(refused(why));
            }
            if matches!(asker, Asker::Ours(_)) {
                self.refuse_merged_under(&repo, base)?;
            }
        }
        if edit
            .body_file
            .as_deref()
            .is_some_and(|file| !Path::new(file).is_file())
        {
            return Err(refused("--body-file is no file"));
        }
        let chat = matches!(asker, Asker::Chat(_));
        let words = Edit {
            base: edit.base.clone().filter(|_| !chat),
            ..edit.clone()
        };
        let mut changes = Vec::new();
        let said = self
            .write(&repo, &asker, &words, &mut changes)
            .and_then(|written| {
                let base = edit.base.as_deref().filter(|_| chat);
                self.change(&repo, &asker, base, reviewers, &mut changes)?;
                Ok(match written {
                    Some(said) => said,
                    None if changes.is_empty() => format!("{key}: nothing to change\n"),
                    None => format!("{key} edited\n"),
                })
            });
        Ok(Done { said, changes })
    }

    fn logged(&self, asker: &Asker, edit: &Edit, reviewers: &Reviewers) {
        if matches!(self.caller, Caller::Session(_)) {
            log::action(&format!(
                "{}: {} edited, asked by {}",
                self.pr,
                named(edit, reviewers),
                asker.name()
            ));
        }
    }

    fn write(
        &mut self,
        repo: &Repo,
        asker: &Asker,
        edit: &Edit,
        changes: &mut Vec<Changed>,
    ) -> Result<Option<String>, Failure> {
        if edit.title.is_none() && edit.body_file.is_none() && edit.base.is_none() {
            return Ok(None);
        }
        let key = self.pr.to_string();
        self.host
            .edit(repo, self.pr.number(), edit)
            .landed()
            .map_err(|e| refused(e.to_string()))?;
        for (what, asked) in [
            ("Title", edit.title.is_some()),
            ("Description", edit.body_file.is_some()),
        ] {
            if asked {
                changes.push(Changed {
                    text: format!("{what} of {key} edited"),
                    undo: None,
                });
            }
        }
        if asker.closes_findings() && (edit.title.is_some() || edit.body_file.is_some()) {
            keep::Keep::on(self.ctx.conn).note_put(EDITED, &key, &clock::stamp(self.ctx.now))?;
        }
        self.logged(asker, edit, &Reviewers::default());
        let differs = edit
            .body_file
            .as_deref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .zip(self.host.summary(repo, self.pr.number()).ok())
            .and_then(|(file, shown)| first_difference(&file, &shown.body));
        Ok(Some(match differs {
            Some(line) => format!(
                "{key} edited, the description on GitHub differs from your file at line {line}\n"
            ),
            None => format!("{key} edited\n"),
        }))
    }

    fn change(
        &self,
        repo: &Repo,
        asker: &Asker,
        base: Option<&str>,
        reviewers: &Reviewers,
        changes: &mut Vec<Changed>,
    ) -> Result<(), Failure> {
        let (made, outcome) = PrChange {
            repo,
            pr: self.pr,
            reads: self.host,
            writes: self.host,
        }
        .apply(base, reviewers);
        if !made.is_empty() {
            let asked = Edit {
                base: base.map(String::from),
                ..Edit::default()
            };
            self.logged(asker, &asked, reviewers);
        }
        changes.extend(made);
        outcome
    }
}

#[cfg(test)]
#[path = "tests/predit.rs"]
mod tests;
