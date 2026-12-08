use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::error::IoAt;
use crate::Error;
use jiff::civil::Date;
use jiff::{Span, Timestamp, Zoned};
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
const SID_DAYS: i64 = 28;

#[derive(Debug, PartialEq, Eq)]
pub struct DaySpans {
    pub day: String,
    pub text: String,
}

#[derive(Clone, Copy)]
pub struct LogDay<'a> {
    pub tools: &'a Path,
    pub now: &'a Zoned,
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

    fn walk(dir: &Path) -> Vec<(PathBuf, SystemTime)> {
        let Ok(read) = fs::read_dir(dir) else {
            return vec![];
        };
        read.flatten()
            .flat_map(|e| match e.path().symlink_metadata() {
                Ok(m) if m.is_dir() => Self::walk(&e.path()),
                Ok(m) => vec![(e.path(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH))],
                Err(_) => vec![],
            })
            .collect()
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
        if to.exists() {
            let text = fs::read(&from).at(name)?;
            fs::OpenOptions::new()
                .append(true)
                .open(&to)
                .and_then(|mut f| f.write_all(&text))
                .at(to.display().to_string())?;
            fs::remove_file(&from).at(name)?;
        } else {
            fs::rename(&from, &to).at(name)?;
        }
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&from)
            .map(|_| ())
            .at(name)
    }

    pub fn rotate(&self) -> Result<Option<DaySpans>, Error> {
        let LogDay { tools, now } = *self;
        let (state, archive) = (
            DevHome::of(tools).join("state"),
            DevHome::of(tools).join("state/archive"),
        );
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
            let mut spans = None;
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
                    spans = Some(DaySpans {
                        text: String::from_utf8_lossy(&fs::read(state.join(name)).at(name)?)
                            .into_owned(),
                        day: day.clone(),
                    });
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
            let mut removed = 0;
            let mut clean = |what: &dyn Fn() -> Result<usize, Error>| match what() {
                Ok(n) => removed += n,
                Err(why) => files::say(tools, &format!("logs: a clean-up failed: {why}")),
            };
            clean(&|| {
                let old: Vec<String> = files::names(&archive)
                    .into_iter()
                    .filter(|f| {
                        Self::archive_day(f).is_some_and(|d| Self::too_old(d, &today, keep))
                    })
                    .collect();
                old.iter()
                    .try_for_each(|f| fs::remove_file(archive.join(f)).at(f))?;
                Ok(old.len())
            });
            clean(&|| {
                let sessions = DevHome::of(tools).join("sessions");
                let old: Vec<PathBuf> = Self::walk(&sessions)
                    .into_iter()
                    .filter(|(path, at)| {
                        let limit = if path.to_string_lossy().ends_with(".txt.sid") {
                            SID_DAYS
                        } else {
                            keep
                        };
                        Self::too_old(&self.day_of(*at), &today, limit)
                    })
                    .map(|(path, _)| path)
                    .collect();
                old.iter()
                    .try_for_each(|p| fs::remove_file(p).at(p.display().to_string()))?;
                Self::tidy(&sessions);
                Ok(old.len())
            });
            files::say(
                tools,
                &format!("logs: moved {moved} to archive, removed {removed} old files"),
            );
            Ok(spans)
        })?
    }
}
