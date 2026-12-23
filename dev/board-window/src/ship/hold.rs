use super::lane::Lane;
use crate::control::stop::StopAll;
use crate::progress::lines::Lines;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const LOOK: u64 = 5;
pub const TURN: &str = "waited its turn and now ";

pub struct Step<'a> {
    pub who: &'a str,
    pub what: &'a str,
    pub next: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OnStop {
    EndWait,
    KeepWaiting,
}

pub fn line_of(first: &Path) -> PathBuf {
    PathBuf::from(format!("{}.line", first.display()))
}

pub fn ticket(rank: u8, nanos: u128, pid: &str) -> String {
    format!("{rank}-{nanos:020}-{pid}")
}

struct Line {
    dir: PathBuf,
    mine: PathBuf,
}

impl Line {
    fn join(first: &Path, pid: &str, ahead: bool) -> Line {
        let dir = line_of(first);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let mine = dir.join(ticket(u8::from(!ahead), nanos, pid));
        let line = Line { dir, mine };
        line.write();
        line
    }

    fn write(&self) {
        let _ = fs::create_dir_all(&self.dir);
        let _ = fs::write(&self.mine, "");
    }

    fn my_turn(&self, alive: &dyn Fn(&str) -> bool) -> bool {
        if !self.mine.exists() {
            self.write();
        }
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return true;
        };
        let mut places: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        places.sort();
        for place in places {
            let name = place.to_string_lossy();
            let gone = name.rsplit_once('-').is_some_and(|(_, pid)| !alive(pid));
            if place == self.mine || !gone {
                return place == self.mine;
            }
            let _ = fs::remove_file(&place);
        }
        true
    }

    fn leave(&self) {
        let _ = fs::remove_file(&self.mine);
    }
}

pub struct LockWorld<'a> {
    pub stopped: &'a dyn Fn() -> String,
    pub alive: &'a dyn Fn(&str) -> bool,
    pub sleep: &'a dyn Fn(u64),
    pub say: &'a dyn Fn(&str),
    pub ahead: bool,
}

impl LockWorld<'_> {
    pub fn note_of(who: &str, what: &str) -> String {
        format!("{who}: {what}")
    }

    fn theirs(note: &str, pid: &str) -> String {
        match note.split_once(": ") {
            Some((who, what)) if !who.is_empty() => format!("{who}'s {what}"),
            _ => format!("the lock's holder (pid {pid})"),
        }
    }

    fn waiter(who: &str) -> String {
        if Lane::is_runner(who) {
            String::new()
        } else {
            format!("{who} ")
        }
    }

    fn put(lock: &Path, name: &str, text: &str) {
        let _ = fs::write(lock.join(name), format!("{text}\n"));
    }

    fn read(lock: &Path, name: &str) -> String {
        fs::read_to_string(lock.join(name))
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn since(lock: &Path) -> String {
        let at = fs::metadata(lock)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| jiff::Timestamp::try_from(t).ok());
        at.map(Lines::hm).unwrap_or_default()
    }

    fn reclaim_dead(&self, locks: &[PathBuf]) -> bool {
        let gone: Vec<&PathBuf> = locks
            .iter()
            .filter(|lock| {
                let holder = Self::read(lock, "pid");
                !holder.is_empty() && !(self.alive)(&holder)
            })
            .collect();
        for lock in &gone {
            let _ = fs::remove_dir_all(lock);
        }
        !gone.is_empty()
    }

    fn has_live_waiter(&self, first: &Path) -> bool {
        let Ok(entries) = fs::read_dir(line_of(first)) else {
            return false;
        };
        for place in entries.flatten().map(|entry| entry.path()) {
            let name = place.to_string_lossy();
            let gone = name
                .rsplit_once('-')
                .is_some_and(|(_, pid)| !(self.alive)(pid));
            if gone {
                let _ = fs::remove_file(&place);
            } else {
                return true;
            }
        }
        false
    }

    pub fn try_hold_any(&self, locks: &[PathBuf], pid: &str, step: &Step) -> Option<PathBuf> {
        let first = locks.first()?;
        if StopAll::stops_now(&(self.stopped)()) {
            return None;
        }
        self.reclaim_dead(locks);
        if self.has_live_waiter(first) || locks.iter().any(|lock| lock.exists()) {
            return None;
        }
        if fs::create_dir(first).is_err() {
            return None;
        }
        Self::put(first, "for", &Self::note_of(step.who, step.what));
        Self::put(first, "pid", pid);
        if StopAll::stops_now(&(self.stopped)())
            || locks[1..].iter().any(|lock| lock.exists())
            || self.has_live_waiter(first)
        {
            let _ = fs::remove_dir_all(first);
            return None;
        }
        Some(first.clone())
    }

    pub fn hold(&self, lock: &Path, pid: &str, step: &Step) {
        self.hold_any(&[lock.to_path_buf()], pid, step);
    }

    pub fn hold_any(&self, locks: &[PathBuf], pid: &str, step: &Step) -> PathBuf {
        let mut told = String::new();
        let line = Line::join(&locks[0], pid, self.ahead);
        loop {
            if StopAll::stops_now(&(self.stopped)()) {
                line.leave();
            } else if line.my_turn(self.alive) {
                for lock in locks {
                    if fs::create_dir(lock).is_ok() {
                        Self::put(lock, "for", &Self::note_of(step.who, step.what));
                        Self::put(lock, "pid", pid);
                        if !StopAll::stops_now(&(self.stopped)()) {
                            if !told.is_empty() {
                                crate::standing::update_current(
                                    crate::standing::Standing::clear_wait,
                                );
                                (self.say)(&format!(
                                    "  {}{TURN}{}",
                                    Self::waiter(step.who),
                                    step.next
                                ));
                            }
                            line.leave();
                            return lock.clone();
                        }
                        let _ = fs::remove_dir_all(lock);
                    }
                }
            }
            if self.reclaim_dead(locks) {
                continue;
            }
            let holder = Self::read(&locks[0], "pid");
            if !holder.is_empty() && holder != told {
                let at = Self::since(&locks[0]);
                let at = if at.is_empty() {
                    String::new()
                } else {
                    format!(" (since {at})")
                };
                (self.say)(&format!(
                    "  {}waits for {}{at}, then {}",
                    Self::waiter(step.who),
                    Self::theirs(&Self::read(&locks[0], "for"), &holder),
                    step.next
                ));
                let why = if locks[0].to_string_lossy().contains("prw-test") {
                    crate::standing::WaitWhy::CargoSlot
                } else {
                    crate::standing::WaitWhy::Lock
                };
                crate::standing::update_current(|s, now| s.set_wait(why, None, now));
                told = holder;
            }
            (self.sleep)(LOOK);
        }
    }
}

pub struct Slot(pub(crate) PathBuf);

impl Slot {
    pub fn here(first: &Path, step: &Step) -> Slot {
        let _ = first.parent().map(fs::create_dir_all);
        let w = LockWorld {
            stopped: &String::new,
            alive: &|pid| {
                pid.parse::<i32>()
                    .is_ok_and(|p| p > 0 && crate::cmds::files::alive(p))
            },
            sleep: &|seconds| std::thread::sleep(std::time::Duration::from_secs(seconds)),
            say: &|line| println!("{line}"),
            ahead: true,
        };
        Slot(w.hold_any(
            &crate::ship::cargo::Cargo::slots_beside(first),
            &std::process::id().to_string(),
            step,
        ))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
