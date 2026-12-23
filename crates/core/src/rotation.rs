use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use prw_types::clock;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;

use crate::archivedday::ArchivedDay;
use crate::filelock::FileLock;
use crate::filelockerror::FileLockError;
use crate::log::{self, SPANS};
use crate::spanday::SpanDay;

#[derive(Debug)]
pub struct NotRotated {
    pub path: PathBuf,
    pub why: io::Error,
}

impl fmt::Display for NotRotated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.why)
    }
}

#[derive(Debug, Default)]
pub struct Rotated {
    pub archived: usize,
    pub deleted: usize,
    pub spans: Option<SpanDay>,
    pub failed: Vec<NotRotated>,
}

impl Rotated {
    pub fn reply(&self, done: &str) -> Reply {
        if self.failed.is_empty() {
            log::action(done);
            return Ok(format!("{done}\n"));
        }
        let failed: Vec<String> = self.failed.iter().map(ToString::to_string).collect();
        Err(usage(format!("{done}; failed: {}", failed.join("; "))))
    }
}

pub struct Rotation<'a> {
    state: &'a StateDir,
    keep_days: u32,
    now: i64,
    done: Rotated,
}

impl<'a> Rotation<'a> {
    pub fn new(state: &'a StateDir, keep_days: u32, now: i64) -> Self {
        Self {
            state,
            keep_days,
            now,
            done: Rotated::default(),
        }
    }

    pub fn run(mut self) -> Rotated {
        let lock = self.state.rotate_lock();
        match FileLock::wait(&lock) {
            Ok(_one_at_a_time) => self.rotate(),
            Err(FileLockError::NotOpened(why)) if why.kind() == io::ErrorKind::NotFound => {}
            Err(FileLockError::NotOpened(why) | FileLockError::NotLocked(why)) => {
                self.failed(&lock, why);
            }
        }
        self.done
    }

    fn rotate(&mut self) {
        let (logs, archive) = (self.state.logs(), self.state.archive());
        for path in self.files(&archive) {
            if let Some(day) = ArchivedDay::waiting(&path) {
                let packed = self.pack(&day);
                self.note(&path, packed);
            }
        }
        for path in self.files(&logs) {
            let put_away = self.put_away(&path, &archive);
            self.note(&path, put_away);
        }
        for path in self.files(&archive) {
            let old =
                ArchivedDay::packed(&path).is_some_and(|day| day.expired(self.now, self.keep_days));
            if old {
                let deleted = fs::remove_file(&path).map(|()| self.done.deleted += 1);
                self.note(&path, deleted);
            }
        }
    }

    fn put_away(&mut self, path: &Path, archive: &Path) -> io::Result<()> {
        let file_name = path.file_name().and_then(|name| name.to_str());
        let Some(name) = file_name.and_then(|name| name.strip_suffix(".log")) else {
            return Ok(());
        };
        let today = clock::day(self.now);
        let Some(day) = first_day(path)?.filter(|day| *day < today) else {
            return Ok(());
        };
        let day = ArchivedDay::new(archive, name, &day);
        if day.part().try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "waits for the older lines of its day",
            ));
        }
        fs::create_dir_all(archive)?;
        fs::rename(path, day.part())?;
        self.pack(&day)
    }

    fn pack(&mut self, day: &ArchivedDay) -> io::Result<()> {
        if day.name == SPANS {
            let bytes = fs::read(day.part())?;
            self.keep_newest(SpanDay::read(&day.day, &String::from_utf8_lossy(&bytes)));
        }
        day.pack()?;
        self.done.archived += 1;
        Ok(())
    }

    fn keep_newest(&mut self, spans: SpanDay) {
        if self
            .done
            .spans
            .as_ref()
            .is_none_or(|kept| kept.day <= spans.day)
        {
            self.done.spans = Some(spans);
        }
    }

    fn files(&mut self, folder: &Path) -> Vec<PathBuf> {
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(why) => {
                if why.kind() != io::ErrorKind::NotFound {
                    self.failed(folder, why);
                }
                return Vec::new();
            }
        };
        let mut files = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => files.push(entry.path()),
                Err(why) => self.failed(folder, why),
            }
        }
        files
    }

    fn note(&mut self, path: &Path, step: io::Result<()>) {
        if let Err(why) = step {
            self.failed(path, why);
        }
    }

    fn failed(&mut self, path: &Path, why: io::Error) {
        self.done.failed.push(NotRotated {
            path: path.to_path_buf(),
            why,
        });
    }
}

fn first_day(path: &Path) -> io::Result<Option<String>> {
    let file = match File::open(path) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(None),
        opened => opened?,
    };
    let meta = file.metadata()?;
    if meta.len() == 0 {
        return Ok(None);
    }
    let mut lines = BufReader::new(file);
    let mut line = Vec::new();
    while lines.read_until(b'\n', &mut line)? > 0 {
        if let Some(day) = day_at_start(&line) {
            return Ok(Some(day));
        }
        line.clear();
    }
    Ok(Some(clock::day(clock::secs(meta.modified()?))))
}

fn day_at_start(line: &[u8]) -> Option<String> {
    let start = std::str::from_utf8(line.get(..10)?).ok()?;
    clock::parse(start).map(clock::day)
}

#[cfg(test)]
#[path = "tests/rotation.rs"]
mod tests;
