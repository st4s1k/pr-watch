// The dev logs' daily step (the maintainer, 2026-10-29: "yes, same rule for dev logs", the archive "configurable in settings, default
// 1 week"), the logrotate way with delaycompress: each log of the table below moves into state/archive/<name>-<day>.log, and the day
// after it is compressed (a writer that still had the file open adds its line first); archives past the keep days go, as do
// sessions' files the keep days after their last write and the mockups' Chrome profiles. Once a day, under one lock. The health loop
// (healthloop.rs) calls it each pass.
use crate::cmds::files;
use jiff::civil::Date;
use jiff::{Span, Timestamp, Zoned};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

/// The logs in state/ that move each day: the `where: 'state'` names of devboard/hooks/reader/logtable.ts (change both or neither)
const STATE_LOGS: [&str; 7] = ["queue.log", "live.log", "flaky.log", "prw-dev.log", "boot.log", "live-after.log", "settle-resume.log"];
const KEEP_DAYS: i64 = 7; // the least, and the default (logtable.ts has the same: change both or neither)
const MAX_DAYS: i64 = 365;
const SID_DAYS: i64 = 28; // the sessions' .txt.sid files: the work day reads back this far

/// The days the archive keeps: state/sessions.json's keepLogsDays when it is a whole number from 7 to 365, else 7
fn keep_days(state: &Path) -> i64 {
    let got = files::object(&state.join("sessions.json")).get("keepLogsDays").and_then(|v| v.as_i64());
    got.filter(|n| (KEEP_DAYS..=MAX_DAYS).contains(n)).unwrap_or(KEEP_DAYS)
}

/// The day a file was last written, as "2026-10-28" (this Mac's time, as `now`'s)
fn day_of(at: SystemTime, now: &Zoned) -> String {
    Timestamp::try_from(at).unwrap_or_default().to_zoned(now.time_zone().clone()).strftime("%Y-%m-%d").to_string()
}

/// The day an archive file (.log or .log.gz) holds, "2026-10-28"; none for any other name
fn archive_day(file: &str) -> Option<&str> {
    let stem = file.strip_suffix(".log.gz").or_else(|| file.strip_suffix(".log"))?;
    let day = stem.get(stem.len().checked_sub(10)?..)?;
    let shape = day.chars().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() });
    (shape && stem[..stem.len() - 10].ends_with('-')).then_some(day)
}

/// Whether `day` is more than `keep` days before `today` (calendar days, so a clock change moves nothing)
fn too_old(day: &str, today: &str, keep: i64) -> bool {
    let (Ok(day), Ok(today)) = (day.parse::<Date>(), today.parse::<Date>()) else { return false };
    today.since(day).is_ok_and(|span| i64::from(span.get_days()) > keep)
}

/// Every file under `dir` with the time it was last written (a link is a file, not followed)
fn walk(dir: &Path) -> Vec<(PathBuf, SystemTime)> {
    let Ok(read) = fs::read_dir(dir) else { return vec![] };
    read.flatten().flat_map(|e| match e.path().symlink_metadata() {
        Ok(m) if m.is_dir() => walk(&e.path()),
        Ok(m) => vec![(e.path(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH))],
        Err(_) => vec![],
    }).collect()
}

/// `dir`'s folders with nothing in them removed, the deepest first
fn tidy(dir: &Path) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for e in read.flatten() {
        if e.path().symlink_metadata().is_ok_and(|m| m.is_dir()) {
            tidy(&e.path());
            let _ = fs::remove_dir(e.path()); // refuses a folder with files in it
        }
    }
}

/// archive/<file> added as a gzip member to <file>.gz (gunzip reads both); the plain file goes. A gzip that fails keeps it
fn compress(archive: &Path, file: &str) -> Result<(), String> {
    let out = Command::new("/usr/bin/gzip").arg("-c").arg(archive.join(file)).output().map_err(|e| format!("gzip: {e}"))?;
    if !out.status.success() {
        return Err(format!("gzip {file}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let zipped = archive.join(format!("{file}.gz"));
    let mut to = fs::OpenOptions::new().create(true).append(true).open(&zipped).map_err(|e| format!("{}: {e}", zipped.display()))?;
    to.write_all(&out.stdout).map_err(|e| format!("{}: {e}", zipped.display()))?;
    fs::remove_file(archive.join(file)).map_err(|e| format!("{file}: {e}"))
}

/// state/<name> moved to archive/<to>; its text added when <to> exists. The log is made again at once, empty, for a reader that opens it
fn move_log(state: &Path, archive: &Path, name: &str, to: &str) -> Result<(), String> {
    let (from, to) = (state.join(name), archive.join(to));
    fs::create_dir_all(archive).map_err(|e| e.to_string())?;
    if to.exists() {
        let text = fs::read(&from).map_err(|e| format!("{name}: {e}"))?;
        fs::OpenOptions::new().append(true).open(&to).and_then(|mut f| f.write_all(&text)).map_err(|e| format!("{}: {e}", to.display()))?;
        fs::remove_file(&from).map_err(|e| format!("{name}: {e}"))?;
    } else {
        fs::rename(&from, &to).map_err(|e| format!("{name}: {e}"))?;
    }
    fs::OpenOptions::new().create(true).append(true).open(&from).map(|_| ()).map_err(|e| format!("{name}: {e}"))
}

/// The files of the archive
fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
    all.sort();
    all
}

/// The step, once a day: yesterday's moves and zips, then the clean-ups (each on its own: one that fails does not stop the others)
pub fn rotate(tools: &Path, now: &Zoned) -> Result<(), String> {
    let (state, archive) = (tools.join("state"), tools.join("state/archive"));
    let (marker, today) = (state.join(".logs-day"), now.strftime("%Y-%m-%d").to_string());
    let marked = || fs::read_to_string(&marker).unwrap_or_default().trim() == today;
    if marked() {
        return Ok(());
    }
    files::with_lock(&state.join(".logs.lock.d"), || {
        if marked() {
            return Ok(()); // another pass did it while this one waited
        }
        let yesterday = now.date().saturating_sub(Span::new().days(1)).to_string();
        for file in names(&archive).iter().filter(|f| f.ends_with(".log")) {
            compress(&archive, file)?; // yesterday's move
        }
        let mut moved = 0;
        for name in STATE_LOGS {
            let Ok(m) = fs::metadata(state.join(name)) else { continue };
            if !m.is_file() || m.len() == 0 {
                continue;
            }
            // a log last written today (the first pass of the day) is still yesterday's
            let last = day_of(m.modified().unwrap_or(SystemTime::UNIX_EPOCH), now);
            let day = if last < yesterday { last } else { yesterday.clone() };
            move_log(&state, &archive, name, &format!("{}-{day}.log", name.trim_end_matches(".log")))?;
            moved += 1;
        }
        fs::write(&marker, format!("{today}\n")).map_err(|e| e.to_string())?; // the logs are moved: a failure below must not move them again in 30 s
        let keep = keep_days(&state);
        let mut removed = 0;
        let mut clean = |what: &dyn Fn() -> Result<usize, String>| match what() {
            Ok(n) => removed += n,
            Err(why) => files::say(tools, &format!("logs: a clean-up failed: {why}")),
        };
        clean(&|| {
            let old: Vec<String> = names(&archive).into_iter().filter(|f| archive_day(f).is_some_and(|d| too_old(d, &today, keep))).collect();
            old.iter().try_for_each(|f| fs::remove_file(archive.join(f)).map_err(|e| format!("{f}: {e}")))?;
            Ok(old.len())
        });
        clean(&|| {
            let sessions = tools.join("sessions");
            let old: Vec<PathBuf> = walk(&sessions).into_iter().filter(|(path, at)| {
                let limit = if path.to_string_lossy().ends_with(".txt.sid") { SID_DAYS } else { keep };
                too_old(&day_of(*at, now), &today, limit)
            }).map(|(path, _)| path).collect();
            old.iter().try_for_each(|p| fs::remove_file(p).map_err(|e| format!("{}: {e}", p.display())))?;
            tidy(&sessions);
            Ok(old.len())
        });
        clean(&|| {
            let mocks = fs::read_dir(tools.join("mockups")).map(|d| d.flatten().map(|e| e.path().join(".chrome")).collect::<Vec<_>>()).unwrap_or_default();
            let there: Vec<PathBuf> = mocks.into_iter().filter(|p| p.exists()).collect();
            there.iter().try_for_each(|p| (if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }).map_err(|e| format!("{}: {e}", p.display())))?;
            Ok(there.len())
        });
        files::say(tools, &format!("logs: moved {moved} to archive, removed {removed} old files"));
        Ok(())
    })?
}
