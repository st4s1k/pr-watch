// Antigravity's quota, read on need (DECISIONS "Antigravity's quota shows behind a Quota link by its switch", Then 2026-11-12):
// when the Quota popup opens, before a session picks Antigravity, and after a refusal. Never on a timer. One read function
// for the three: a read under a minute old is used again. It runs `agy -p "/usage"`, keeps the answer whole in
// state/.progress-quota.json as {at, ok, out, err}, and ends the refusal wait of a pool the answer shows free (stalewait.rs).
use crate::cmds::devhome::DevHome;
use crate::reader::{
    agy,
    quota::{self, Quota},
};
use crate::session::masters::Masters;
use crate::stalewait::StaleWait;
use crate::Error;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A read this young is used again, not made twice
pub const FRESH: i64 = 60;
/// The quota call is stopped after this
const LIMIT: Duration = Duration::from_secs(30);

/// The quota read, as one type
pub struct QuotaRead;

impl QuotaRead {
    /// Whether the kept read (the text of state/.progress-quota.json) is under a minute old at `now` (seconds since 1970)
    pub fn fresh(kept: &str, now: i64) -> bool {
        let at = serde_json::from_str::<serde_json::Value>(kept)
            .ok()
            .and_then(|v| v["at"].as_f64());
        at.is_some_and(|at| (0.0..FRESH as f64).contains(&(now as f64 - at)))
    }

    /// What the call gave, as the file keeps it: when, whether it worked, its output, why it failed
    fn kept_json(answer: &Result<String, Error>, now: i64) -> String {
        let (ok, out, err) = match answer {
            Ok(text) => (true, text.clone(), String::new()),
            Err(why) => (false, String::new(), why.to_string()),
        };
        serde_json::json!({"at": now, "ok": ok, "out": out, "err": err}).to_string()
    }

    /// Reads the quota with `call` (run in `dir`) unless the kept read is fresh at `now`; true when it ran
    pub fn read(tools: &Path, call: &[String], dir: &Path, now: i64) -> bool {
        Self::read_keyed(tools, call, dir, now, "")
    }

    fn read_keyed(tools: &Path, call: &[String], dir: &Path, now: i64, key: &str) -> bool {
        let state = DevHome::of(tools).join("state");
        if Self::fresh(
            &std::fs::read_to_string(state.join(".progress-quota.json")).unwrap_or_default(),
            now,
        ) {
            return false;
        }
        let answer = crate::slow::ran_keyed(call, dir, LIMIT, key);
        crate::slow::keep(
            tools,
            ".progress-quota.json",
            &Self::kept_json(&answer, now),
        );
        if let Ok(out) = &answer {
            StaleWait::clear(
                &state,
                &Quota {
                    at: now,
                    limits: quota::parse(out),
                },
            );
        }
        true
    }

    /// The real call: agy's /usage, run in the home folder (a folder of no repo), only while the Antigravity switch is on
    pub fn read_live(tools: &Path, key: &str) -> bool {
        if key.is_empty() || !Masters::of(&DevHome::of(tools).join("state")).agy {
            return false;
        }
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        Self::read_keyed(
            tools,
            &[
                agy::agy_program(),
                "-p".into(),
                "/usage".into(),
                "--settings".into(),
                crate::session::agy::SETTINGS.into(),
            ],
            &home,
            jiff::Timestamp::now().as_second(),
            key,
        )
    }
}
