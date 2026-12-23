use super::agyconversations::AgyConversations;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::error::IoAt;
use crate::Error;
use jiff::civil::Date;
use jiff::{Span, Timestamp, Zoned};
use prw_types::ConversationId;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

const TRACE: &str = "trace.log";
const STATE_LOGS: [&str; 8] = [
    TRACE,
    "queue.log",
    "live.log",
    "flaky.log",
    "prw-dev.log",
    "boot.log",
    "live-after.log",
    "settle-resume.log",
];
const KEEP_DAYS: i64 = 7;
const MAX_DAYS: i64 = 365;
const SID: &str = ".txt.sid";
const SID_DAYS: i64 = 28;
const AGY_DAYS: i64 = 14;
const TMP_DAYS: i64 = 1;

#[derive(Clone, Copy)]
pub struct LogDay<'a> {
    pub tools: &'a Path,
    pub now: &'a Zoned,
    pub agy: &'a AgyConversations,
}

impl LogDay<'_> {
    fn keep_days(&self) -> i64 {
        let got = files::object(&DevHome::of(self.tools).join("state/sessions.json"))
            .get("keepLogsDays")
            .and_then(serde_json::Value::as_i64);
        got.filter(|n| (KEEP_DAYS..=MAX_DAYS).contains(n))
            .unwrap_or(KEEP_DAYS)
    }

    fn day_of(&self, at: SystemTime) -> String {
        Timestamp::try_from(at)
            .unwrap_or_default()
            .to_zoned(self.now.time_zone().clone())
            .strftime("%Y-%m-%d")
            .to_string()
    }

    fn archive_day(file: &str) -> Option<&str> {
        let stem = file
            .strip_suffix(".log.gz")
            .or_else(|| file.strip_suffix(".log"))?;
        let day = stem.get(stem.len().checked_sub(10)?..)?;
        let shape = day.chars().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == '-'
            } else {
                c.is_ascii_digit()
            }
        });
        (shape && stem[..stem.len() - 10].ends_with('-')).then_some(day)
    }

    fn too_old(day: &str, today: &str, keep: i64) -> bool {
        let (Ok(day), Ok(today)) = (day.parse::<Date>(), today.parse::<Date>()) else {
            return false;
        };
        today
            .since(day)
            .is_ok_and(|span| i64::from(span.get_days()) > keep)
    }

    fn older_than(&self, at: SystemTime, keep: i64) -> bool {
        Self::too_old(&self.day_of(at), &self.now.date().to_string(), keep)
    }

    fn is_sid(path: &Path) -> bool {
        path.to_string_lossy().ends_with(SID)
    }

    fn old_conversations(&self, sessions: &Path) -> Result<BTreeSet<ConversationId>, Error> {
        let (mut old, mut recent) = (BTreeSet::new(), BTreeSet::new());
        for (path, at) in Self::walk(sessions)? {
            if !Self::is_sid(&path) {
                continue;
            }
            let named = fs::read_to_string(&path).at(path.display().to_string())?;
            let ids = named.lines().filter_map(|l| l.trim().parse().ok());
            if self.older_than(at, AGY_DAYS) {
                old.extend(ids);
            } else {
                recent.extend(ids);
            }
        }
        Ok(&old - &recent)
    }

    fn walk(dir: &Path) -> Result<Vec<(PathBuf, SystemTime)>, Error> {
        let at = |path: &Path| path.display().to_string();
        let mut files = Vec::new();
        for entry in fs::read_dir(dir).if_there(at(dir))?.into_iter().flatten() {
            let path = entry.at(at(dir))?.path();
            let Some(data) = path.symlink_metadata().if_there(at(&path))? else {
                continue;
            };
            if data.is_dir() {
                files.extend(Self::walk(&path)?);
            } else {
                let written = data.modified().at(at(&path))?;
                files.push((path, written));
            }
        }
        Ok(files)
    }

    fn tidy(dir: &Path) {
        let Ok(read) = fs::read_dir(dir) else { return };
        for e in read.flatten() {
            if e.path().symlink_metadata().is_ok_and(|m| m.is_dir()) {
                Self::tidy(&e.path());
                let _ = fs::remove_dir(e.path());
            }
        }
    }

    fn compress(archive: &Path, file: &str) -> Result<(), Error> {
        let out = Command::new("/usr/bin/gzip")
            .arg("-c")
            .arg(archive.join(file))
            .output()
            .at("gzip")?;
        if !out.status.success() {
            return Err(Error::Failed(format!(
                "gzip {file}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        let zipped = archive.join(format!("{file}.gz"));
        let mut to = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&zipped)
            .at(zipped.display().to_string())?;
        to.write_all(&out.stdout).at(zipped.display().to_string())?;
        fs::remove_file(archive.join(file)).at(file)
    }

    fn move_log(state: &Path, archive: &Path, name: &str, to: &str) -> Result<(), Error> {
        let (from, to) = (state.join(name), archive.join(to));
        fs::create_dir_all(archive)?;
        fs::rename(&from, &to).at(name)?;
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&from)
            .map(|_| ())
            .at(name)
    }

    fn delete_archives(&self, archive: &Path, keep: i64) -> Result<usize, Error> {
        let today = self.now.date().to_string();
        let old: Vec<String> = files::names(archive)
            .into_iter()
            .filter(|f| Self::archive_day(f).is_some_and(|d| Self::too_old(d, &today, keep)))
            .collect();
        old.iter()
            .try_for_each(|f| fs::remove_file(archive.join(f)).at(f))?;
        Ok(old.len())
    }

    fn delete_conversations(&self, sessions: &Path) -> Result<usize, Error> {
        self.agy.delete(&self.old_conversations(sessions)?, &|at| {
            self.older_than(at, AGY_DAYS)
        })
    }

    fn delete_session_files(&self, sessions: &Path, keep: i64) -> Result<usize, Error> {
        let old: Vec<PathBuf> = Self::walk(sessions)?
            .into_iter()
            .filter(|(path, at)| {
                let limit = if Self::is_sid(path) { SID_DAYS } else { keep };
                self.older_than(*at, limit)
            })
            .map(|(path, _)| path)
            .collect();
        old.iter()
            .try_for_each(|p| fs::remove_file(p).at(p.display().to_string()))?;
        Self::tidy(sessions);
        Ok(old.len())
    }

    fn delete_temp_files(&self, dirs: &[&Path]) -> Result<usize, Error> {
        let at = |path: &Path| path.display().to_string();
        let mut removed = 0;
        for dir in dirs {
            for entry in fs::read_dir(dir).if_there(at(dir))?.into_iter().flatten() {
                let path = entry.at(at(dir))?.path();
                if path.extension().is_none_or(|e| e != "tmp") {
                    continue;
                }
                let Some(data) = path.symlink_metadata().if_there(at(&path))? else {
                    continue;
                };
                if !data.is_file() {
                    continue;
                }
                let written = data.modified().at(at(&path))?;
                if self.older_than(written, TMP_DAYS)
                    && fs::remove_file(&path).if_there(at(&path))?.is_some()
                {
                    removed += 1;
                }
            }
        }
        Ok(removed)
    }

    pub fn rotate(&self) -> Result<Option<String>, Error> {
        let LogDay { tools, now, .. } = *self;
        let (state, archive) = (
            DevHome::of(tools).join("state"),
            DevHome::of(tools).join("state/archive"),
        );
        let sessions = DevHome::of(tools).join("sessions");
        let usage = DevHome::of(tools).join("usage");
        let (marker, today) = (
            state.join(".logs-day"),
            now.strftime("%Y-%m-%d").to_string(),
        );
        let marked = || fs::read_to_string(&marker).unwrap_or_default().trim() == today;
        if marked() {
            return Ok(None);
        }
        files::with_lock(&state.join(".logs.lock.d"), || {
            if marked() {
                return Ok(None);
            }
            let yesterday = now.date().saturating_sub(Span::new().days(1)).to_string();
            for file in files::names(&archive)
                .iter()
                .filter(|f| Path::new(f).extension().is_some_and(|e| e == "log"))
            {
                Self::compress(&archive, file)?;
            }
            let mut moved = 0;
            let mut traced = None;
            for name in STATE_LOGS {
                let Ok(m) = fs::metadata(state.join(name)) else {
                    continue;
                };
                if !m.is_file() || m.len() == 0 {
                    continue;
                }
                let last = self.day_of(m.modified().unwrap_or(SystemTime::UNIX_EPOCH));
                let day = if last < yesterday {
                    last
                } else {
                    yesterday.clone()
                };
                if name == TRACE {
                    traced = Some(day.clone());
                }
                Self::move_log(
                    &state,
                    &archive,
                    name,
                    &format!("{}-{day}.log", name.trim_end_matches(".log")),
                )?;
                moved += 1;
            }
            fs::write(&marker, format!("{today}\n"))?;
            let keep = self.keep_days();
            let clean = |what: &dyn Fn() -> Result<usize, Error>| {
                what().unwrap_or_else(|why| {
                    files::say(tools, &format!("logs: a clean-up failed: {why}"));
                    0
                })
            };
            let archives = clean(&|| self.delete_archives(&archive, keep));
            let conversations = clean(&|| self.delete_conversations(&sessions));
            let session_files = clean(&|| self.delete_session_files(&sessions, keep));
            let temp_files = clean(&|| self.delete_temp_files(&[&state, &usage]));
            let mut line = format!(
                "logs: moved {moved} to archive, removed {} old files",
                archives + session_files + temp_files
            );
            if conversations > 0 {
                let _ = write!(line, ", {conversations} agy conversations");
            }
            files::say(tools, &line);
            Ok(traced)
        })?
    }
}
