use std::collections::HashMap;
use std::path::Path;

use prw_core::config::Settings;
use prw_core::git::{not_removed, Failed, Git, OnlyHere, OwnWork};
use prw_core::githost::GitHost;
use prw_core::log::{self, OrLog};
use prw_core::{GitError, HostError};
use prw_pr::pictureshelf::PictureShelf;
use prw_sessions::record::Record;
use prw_store::checkouts::{Checkouts, TicketCheckout};
use prw_store::door::Kept;
use prw_store::repoturn::CleanDrop;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::settings::Repo;
use prw_types::statedir::{StateDir, TicketWorktree};

use crate::flow::TABLE;
use crate::leftcheckout::{LeftCheckout, Stage};
use crate::prs::{Pr, TicketPrs};
use crate::rules::checkout::{CheckoutFacts, Goes, KeptPrs, KeptWork};
use crate::staystold::StaysTold;
use crate::unread::Unread;
use crate::work::Work;
use crate::WorkError;

const REMOVED_IN_ONE_CHECK: usize = 5;

struct Known<'a> {
    live: &'a [Record],
    steps: HashMap<String, Kept>,
    prs: TicketPrs,
}

impl<'a> Known<'a> {
    fn read(conn: &Db, shelf: &PictureShelf, live: &'a [Record]) -> Result<Self, Unread> {
        Ok(Known {
            live,
            steps: Kept::table(conn, TABLE)
                .map_err(Unread::Steps)?
                .into_iter()
                .collect(),
            prs: TicketPrs::read_checked_on(conn, shelf).map_err(Unread::PullRequests)?,
        })
    }

    fn goes(&self, place: &TicketWorktree, age: i64, keep_days: u32) -> Option<Goes> {
        if self.prs.unread_by_repo().contains_key(place.repo.as_str()) {
            return None;
        }
        CheckoutFacts {
            in_use: self.live.iter().any(|one| one.works_in(&place.folder)),
            work: KeptWork::of_steps(
                units(place)
                    .iter()
                    .filter_map(|unit| self.steps.get(unit))
                    .map(|kept| kept.state.as_str()),
            ),
            prs: KeptPrs::of_open(
                self.prs
                    .of(place.key.as_str())
                    .iter()
                    .filter(|pr| pr.repo == place.repo.as_str())
                    .map(Pr::open),
            ),
            age,
            keep_days,
        }
        .goes_when_clean()
    }
}

fn units(place: &TicketWorktree) -> [String; 2] {
    [
        place.key.to_string(),
        format!("{}@{}", place.key, place.repo),
    ]
}

enum LeftFate {
    InUse,
    NoneToRemove,
    Removed,
    Stays(String),
    StaysHalf(OwnWork),
}

pub struct Cleanup<'a> {
    pub state_dir: &'a StateDir,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
    pub now: i64,
}

impl Cleanup<'_> {
    #[cfg(test)]
    pub fn run(&self, conn: &mut Db) -> Vec<String> {
        self.run_on(conn, &PictureShelf::new())
    }

    pub fn run_on(&self, conn: &mut Db, shelf: &PictureShelf) -> Vec<String> {
        let live = match Record::live(conn) {
            Ok(live) => live,
            Err(why) => return Self::all_stay(&Unread::Sessions(why)),
        };
        let mut lines = self
            .swept(conn, shelf, &live)
            .unwrap_or_else(|unread| Self::all_stay(&unread));
        lines.extend(self.remove_left(conn));
        lines
    }

    fn all_stay(unread: &Unread) -> Vec<String> {
        let line = format!("checkouts stay: {}", unread.why());
        log::action(&line);
        vec![line]
    }

    fn swept(
        &self,
        conn: &mut Db,
        shelf: &PictureShelf,
        live: &[Record],
    ) -> Result<Vec<String>, Unread> {
        let places = self
            .state_dir
            .ticket_worktrees()
            .map_err(Unread::Checkouts)?;
        StaysTold::forget_gone(conn, &places);
        if places.is_empty() {
            return Ok(Vec::new());
        }
        let known = Known::read(conn, shelf, live)?;
        let mut lines: Vec<String> = known
            .prs
            .unread_by_repo()
            .iter()
            .filter(|(repo, _)| places.iter().any(|place| place.repo.as_str() == *repo))
            .map(|(repo, why)| format!("{repo}: its ticket checkouts stay: {}", why.line))
            .collect();
        let settings = Settings::of(self.state_dir);
        let keep_days = settings.keep_logs_days();
        let mut removed = 0;
        for place in &places {
            if removed == REMOVED_IN_ONE_CHECK {
                break;
            }
            let Some(repo) = settings.repo(&place.repo) else {
                continue;
            };
            let goes = self
                .age(&place.folder)
                .map(|age| known.goes(place, age, keep_days));
            let ended = match goes {
                Ok(None) => continue,
                Ok(Some(why)) => self
                    .remove(conn, shelf, &repo, place, keep_days)
                    .map(|ended| (ended, why)),
                Err(why) => Err(why),
            };
            let why = match ended {
                Ok((TicketCheckout::Removed, why)) => {
                    removed += 1;
                    let line = removed_line(place.key.as_str(), place.repo.as_str());
                    lines.push(format!("{line}, {why}"));
                    continue;
                }
                Ok((TicketCheckout::InUse | TicketCheckout::Holds(OnlyHere::Change), _)) => {
                    continue
                }
                Ok((TicketCheckout::Holds(own), _)) => own.to_string(),
                Err(why) => why.to_string(),
            };
            let line = format!(
                "{}: its checkout in {} stays, {why}: {}",
                place.key,
                place.repo,
                place.folder.display()
            );
            lines.extend(StaysTold::first(conn, place, line));
        }
        for line in &lines {
            log::action(line);
        }
        Ok(lines)
    }

    fn age(&self, folder: &Path) -> Result<i64, WorkError> {
        let changed = std::fs::metadata(folder)
            .and_then(|folder| folder.modified())
            .map_err(WorkError::NotDated)?;
        Ok(self.now - clock::secs(changed))
    }

    fn remove(
        &self,
        conn: &mut Db,
        shelf: &PictureShelf,
        repo: &Repo,
        place: &TicketWorktree,
        keep_days: u32,
    ) -> Result<TicketCheckout, WorkError> {
        let git = self.git.ok_or(GitError::NoGit)?;
        let branches = self.branches.ok_or(HostError::NoProgram)?;
        let _alone = Checkouts::alone(self.state_dir, &repo.name)?;
        let ended = Checkouts::new(self.state_dir, git, branches).remove_ticket(
            repo,
            &place.key,
            || self.goes_now(conn, shelf, place, keep_days),
        )?;
        if ended == TicketCheckout::Removed {
            Self::clear_notes(conn, place);
        }
        Ok(ended)
    }

    fn goes_now(
        &self,
        conn: &Db,
        shelf: &PictureShelf,
        place: &TicketWorktree,
        keep_days: u32,
    ) -> Result<bool, WorkError> {
        let unread = |unread: Unread| WorkError::Stored(unread.why());
        let live = Self::live_now(conn).map_err(|why| unread(Unread::Sessions(why)))?;
        let known = Known::read(conn, shelf, &live).map_err(unread)?;
        Ok(known
            .goes(place, self.age(&place.folder)?, keep_days)
            .is_some())
    }

    fn live_now(conn: &Db) -> Result<Vec<Record>, prw_sessions::Error> {
        conn.end_read();
        Record::live(conn)
    }

    fn clear_notes(conn: &mut Db, place: &TicketWorktree) {
        for unit in units(place) {
            let Some(work) =
                Work::of(conn, &unit).filter(|work| Path::new(&work.folder) == place.folder)
            else {
                continue;
            };
            Work {
                folder: String::new(),
                ..work
            }
            .keep(conn, &unit)
            .or_log("clear work folder");
        }
    }

    fn remove_left(&self, conn: &Db) -> Vec<String> {
        let all = LeftCheckout::all(conn).unwrap_or_else(|why| {
            log::action(&format!(
                "checkouts left by a move stay: they could not be read: {why}"
            ));
            Vec::new()
        });
        all.iter()
            .filter_map(|left| self.end_left(conn, left))
            .collect()
    }

    fn end_left(&self, conn: &Db, left: &LeftCheckout) -> Option<String> {
        let key = left.key();
        let repo = left.repo().map(|repo| repo.to_string()).unwrap_or_default();
        let line = match self.fate(conn, left) {
            Ok(LeftFate::InUse) => return None,
            Ok(LeftFate::NoneToRemove) => None,
            Ok(LeftFate::Removed) => Some(removed_line(key, &repo)),
            Ok(LeftFate::Stays(why)) => Some(format!(
                "{key}: its old checkout in {repo} stays, {why}: {}",
                left.folder.display()
            )),
            Ok(LeftFate::StaysHalf(own)) => {
                return Some(format!(
                    "{key}: its old checkout in {repo} is half removed and stays, {own}: {}",
                    left.folder.display()
                ))
            }
            Err(why) => {
                return Some(format!(
                    "{key}: its old checkout in {repo} is asked again: {why}"
                ))
            }
        };
        left.forget(conn).or_log("forget a checkout left by a move");
        line.inspect(|line| log::action(line))
    }

    fn fate(&self, conn: &Db, left: &LeftCheckout) -> Result<LeftFate, WorkError> {
        let folder = left.folder.as_path();
        let watched = left
            .repo()
            .and_then(|name| Settings::of(self.state_dir).repo(&name));
        let Some(repo) = watched.filter(|_| folder.exists()) else {
            return Ok(LeftFate::NoneToRemove);
        };
        if left.in_use(conn)? {
            return Ok(LeftFate::InUse);
        }
        let git = self.git.ok_or(GitError::NoGit)?;
        let branches = self.branches.ok_or(HostError::NoProgram)?;
        let turn = Checkouts::new(self.state_dir, git, branches).turn(&repo)?;
        conn.end_read();
        let Some(free) = left.still_free(conn)? else {
            return Ok(LeftFate::InUse);
        };
        if free.stage == Stage::Removing {
            let own = turn.finish_drop(folder)?;
            return Ok(own.map_or(LeftFate::Removed, LeftFate::StaysHalf));
        }
        if let Some(own) = OwnWork::of(git, folder)? {
            return Ok(LeftFate::Stays(own.to_string()));
        }
        conn.end_read();
        let Some(free) = left.still_free(conn)? else {
            return Ok(LeftFate::InUse);
        };
        free.in_stage(Stage::Removing).note(conn)?;
        Ok(match turn.drop_clean(folder)? {
            CleanDrop::Removed => LeftFate::Removed,
            CleanDrop::Refused(why) => LeftFate::Stays(not_removed(Failed::Said(why))),
        })
    }
}

fn removed_line(key: &str, repo: &str) -> String {
    format!("{key}: its checkout in {repo} is removed")
}

#[cfg(test)]
#[path = "tests/cleanup.rs"]
mod tests;
