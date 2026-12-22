use std::fs;
use std::io;
use std::path::Path;

use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;

use crate::defaultfolder::DefaultFolder;
use crate::owned::Owned;
use crate::Error;

const CLUTTER: [&str; 2] = [".DS_Store", "Thumbs.db"];
const MOST_NAMED: usize = 5;

#[derive(Default)]
struct Entries {
    ours: Vec<String>,
    clutter: Vec<String>,
    yours: Vec<String>,
}

impl Entries {
    fn read(folder: &Path) -> io::Result<Option<Entries>> {
        let found = match fs::read_dir(folder) {
            Ok(found) => found,
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(why) => return Err(why),
        };
        let mut entries = Entries::default();
        for entry in found {
            match entry?.file_name().into_string() {
                Ok(name) if Owned::has(&name) => entries.ours.push(name),
                Ok(name) if CLUTTER.iter().any(|clutter| *clutter == name) => {
                    entries.clutter.push(name);
                }
                Ok(name) => entries.yours.push(name),
                Err(name) => entries.yours.push(name.to_string_lossy().into_owned()),
            }
        }
        entries.ours.sort();
        entries.yours.sort();
        Ok(Some(entries))
    }

    fn ours_with_the_marks_last(&self) -> Vec<String> {
        let mut names = self.ours.clone();
        names.sort_by_key(|name| StateDir::is_mark(name));
        names
    }

    fn some_of_yours(&self) -> String {
        let named = &self.yours[..self.yours.len().min(MOST_NAMED)];
        let more = self.yours.len() - named.len();
        if more == 0 {
            named.join(", ")
        } else {
            format!("{} and {more} more", named.join(", "))
        }
    }
}

pub(crate) struct Purge<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Purge<'a> {
    pub(crate) fn new(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub(crate) fn refuse(&self) -> Result<(), Error> {
        if HostPath::holds_home(self.state_dir) {
            return Err(Error::NotPurging(self.state_dir.to_path_buf()));
        }
        let Some(entries) = self.entries()? else {
            return Ok(());
        };
        if !entries.yours.is_empty() && !DefaultFolder::is_without_a_link(self.state_dir) {
            return Err(Error::NotOnlyOurs {
                folder: self.state_dir.to_path_buf(),
                yours: entries.some_of_yours(),
            });
        }
        if !entries.ours.is_empty() && !DefaultFolder::is(self.state_dir) && !self.is_in_use()? {
            return Err(Error::NotAStateFolder(self.state_dir.to_path_buf()));
        }
        Ok(())
    }

    pub(crate) fn would(&self) -> Result<Vec<String>, Error> {
        let folder = self.state_dir.display();
        Ok(match self.entries()? {
            None => vec![self.nothing_there()],
            Some(entries) if entries.ours.is_empty() => self.nothing_there_but(&entries),
            Some(entries) if entries.yours.is_empty() => {
                vec![format!("would remove {folder} and everything in it")]
            }
            Some(entries) => vec![
                format!("would remove from {folder}: {}", entries.ours.join(", ")),
                format!("would be {}", self.left(&entries)),
            ],
        })
    }

    pub(crate) fn run(&self) -> Result<Vec<String>, Error> {
        let folder = self.state_dir.display();
        let Some(entries) = self.entries()? else {
            return Ok(vec![self.nothing_there()]);
        };
        if entries.ours.is_empty() {
            return Ok(self.nothing_there_but(&entries));
        }
        self.remove(&entries.ours_with_the_marks_last())?;
        if entries.yours.is_empty() {
            self.remove(&entries.clutter)?;
            self.remove_folder()
                .map_err(Error::not_removed(self.state_dir))?;
            return Ok(vec![format!(
                "removed {folder}: your settings, the state and the logs"
            )]);
        }
        Ok(vec![
            format!(
                "removed PR Watch's files from {folder}: your settings, the state and the logs"
            ),
            self.left(&entries),
        ])
    }

    fn entries(&self) -> Result<Option<Entries>, Error> {
        Entries::read(self.state_dir).map_err(Error::not_removed(self.state_dir))
    }

    fn is_in_use(&self) -> Result<bool, Error> {
        self.state_dir
            .is_in_use()
            .map_err(Error::not_removed(self.state_dir))
    }

    fn remove(&self, names: &[String]) -> Result<(), Error> {
        for name in names {
            let path = self.state_dir.join(name);
            Self::remove_entry(&path).map_err(Error::not_removed(&path))?;
        }
        Ok(())
    }

    fn remove_entry(path: &Path) -> io::Result<()> {
        let kind = match fs::symlink_metadata(path) {
            Ok(meta) => meta.file_type(),
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(why) => return Err(why),
        };
        if kind.is_dir() {
            fs::remove_dir_all(path)
        } else if kind.is_symlink() {
            fs::remove_file(path).or_else(|why| fs::remove_dir(path).map_err(|_| why))
        } else {
            fs::remove_file(path)
        }
    }

    fn remove_folder(&self) -> io::Result<()> {
        fs::remove_dir(HostPath::canonical(self.state_dir)?)?;
        Self::remove_entry(self.state_dir)
    }

    fn left(&self, entries: &Entries) -> String {
        format!(
            "left in {}: {}: not written by PR Watch",
            self.state_dir.display(),
            entries.yours.join(", ")
        )
    }

    fn nothing_there_but(&self, entries: &Entries) -> Vec<String> {
        let mut lines = vec![self.nothing_there()];
        if !entries.yours.is_empty() {
            lines.push(self.left(entries));
        }
        lines
    }

    fn nothing_there(&self) -> String {
        format!("nothing of PR Watch is in {}", self.state_dir.display())
    }
}

#[cfg(test)]
#[path = "tests/purge.rs"]
mod tests;
