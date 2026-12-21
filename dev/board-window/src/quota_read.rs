use crate::error::{Error, IoAt};
use crate::reader::quota::{self, Quota, QuotaReading};
use crate::ship::process::Process;
use crate::stalewait::StaleWait;
use jiff::Timestamp;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::Duration;

pub const BEAT: i64 = 180;
pub const FRESH: i64 = BEAT + 120;
const TIMEOUT: Duration = Duration::from_secs(20);

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct QuotaRead;

impl QuotaRead {
    pub fn refresh(state: &Path, force: bool, now: Timestamp) -> Quota {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        Self::refresh_in(state, &home, force, now)
    }

    pub fn refresh_in(state: &Path, home: &Path, force: bool, now: Timestamp) -> Quota {
        let bin = crate::reader::agy::agy_program_in(home);
        Self::refresh_bin(state, &bin, force, now)
    }

    pub fn refresh_bin(state: &Path, bin: &str, force: bool, now: Timestamp) -> Quota {
        let _only = one_at_a_time();
        Self::refresh_with(state, force, now, || Self::run_agy(bin))
    }

    pub fn beat_due(prev: Option<&Quota>, now: Timestamp) -> bool {
        prev.is_none_or(|q| q.error.is_some() || now.as_second() - q.at >= BEAT)
    }

    pub fn beat(state: &Path, bin: &str, now: Timestamp) {
        Self::beat_with(state, now, || Self::run_agy(bin));
    }

    pub fn beat_with(
        state: &Path,
        now: Timestamp,
        ask: impl FnOnce() -> Result<String, Error>,
    ) -> bool {
        if !Self::beat_due(quota::read_file(state).as_ref(), now) {
            return false;
        }
        let _only = match ONE_AT_A_TIME.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => return false,
        };
        let Ok(out) = ask() else {
            return true;
        };
        if quota::parse(&out).is_empty() {
            return true;
        }
        Self::refresh_with(state, true, now, || Ok(out));
        true
    }

    fn refill_passed(quota: &Quota, now: Timestamp) -> bool {
        let now_sec = now.as_second();
        quota.limits.iter().any(|l| {
            l.is_exhausted()
                && l.refill
                    .trim()
                    .parse::<Timestamp>()
                    .is_ok_and(|r| r.as_second() <= now_sec)
        })
    }

    pub fn refresh_with(
        state: &Path,
        force: bool,
        now: Timestamp,
        ask: impl FnOnce() -> Result<String, Error>,
    ) -> Quota {
        let now_sec = now.as_second();
        if !force {
            if let Some(prev) = quota::read_file(state) {
                if prev.error.is_none()
                    && !prev.limits.is_empty()
                    && now_sec >= prev.at
                    && now_sec - prev.at < FRESH
                    && !Self::refill_passed(&prev, now)
                {
                    return prev;
                }
            }
        }
        let got = match ask() {
            Ok(out) => {
                let limits = quota::parse(&out);
                if limits.is_empty() {
                    Quota {
                        at: now_sec,
                        limits: vec![],
                        error: Some("agy /usage returned no quota rows".to_string()),
                    }
                } else {
                    Quota {
                        at: now_sec,
                        limits,
                        error: None,
                    }
                }
            }
            Err(why) => Quota {
                at: now_sec,
                limits: vec![],
                error: Some(why.to_string()),
            },
        };
        quota::write_file(state, &got);
        if got.error.is_none() && !got.limits.is_empty() {
            quota::append_history(
                state,
                QuotaReading {
                    at: got.at,
                    limits: got.limits.clone(),
                },
            );
            StaleWait::clear(state, &got);
        }
        got
    }

    pub fn run_agy(bin: &str) -> Result<String, Error> {
        let mut cmd = Command::new(bin);
        cmd.args(["-p", "/usage"])
            .env_remove("GEMINI_API_KEY")
            .stdin(Stdio::null());
        let ran = Process::output_within(&mut cmd, TIMEOUT).at("agy /usage could not start")?;
        let Some(out) = ran else {
            return Err(Error::Failed("agy /usage timed out after 20 s".to_string()));
        };
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let detail = if err.is_empty() { stdout } else { err };
            return Err(Error::Failed(if detail.is_empty() {
                format!("agy /usage exited {}", out.status)
            } else {
                detail
            }));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}
