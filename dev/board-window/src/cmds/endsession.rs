// `endsession <pid> <session id|runner> [...]`: the devboard's End and Clean up on its Sessions card. Each pid is ended
// only while it is still that session (the agreed live rule): a claude (or agy) process runs by that pid, its record
// (<CLAUDE_CONFIG_DIR or ~/.claude>/sessions/<pid>.json) still names that session id, and the process started no later
// than the record says (a crashed session leaves its record, and its pid may go to another program). "runner" in place
// of the id is a runner's session, which keeps no record: ended while a claude runs by that pid. Twin of
// runner/ts/tools/endsession.mjs and endsession.ts. One line each: ended N, gone N or failed N: <why>.
use crate::error::Error;
use crate::reader::procs::run_of;
use serde_json::Value;

const SLACK: f64 = 60.0; // seconds: the process starts a little before it writes its record
const RUNNER: &str = "runner"; // in place of a session id: the devboard's End on a runner's session
pub const USAGE: &str =
    "usage: endsession <pid> <session id|runner> [<pid> <session id|runner> ...]";

/// The end of a session, as one type
pub struct EndSession;

impl EndSession {
    /// A command of a session of Claude's or Antigravity's, at its start (as the reader's process table reads it)
    fn is_claude(command: &str) -> bool {
        let command = command.trim();
        let command = command.strip_prefix('/').unwrap_or(command);
        ["claude", "agy"].iter().any(|name| {
            command
                .strip_prefix(name)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        })
    }

    /// For how many seconds the claude process `pid` has run; none when no claude runs by that pid
    fn claude_for(pid: &str) -> Option<u64> {
        let (ran, command) = run_of(pid)?;
        Self::is_claude(&command).then_some(ran)
    }

    /// The session record of `pid`; an empty one when none or half written
    fn record(pid: &str) -> Value {
        std::fs::read_to_string(
            super::files::claude_dir()
                .join("sessions")
                .join(format!("{pid}.json")),
        )
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
    }

    /// The rule: the `record` names `sid`, a claude runs by the pid (`ran`: for how many seconds; none when none), and it
    /// started no later than the record says (`now` in seconds)
    pub fn rule(record: &Value, sid: &str, ran: Option<u64>, now: f64) -> bool {
        let (Some(ran), Some(started)) = (ran, record.get("startedAt").and_then(Value::as_f64))
        else {
            return false;
        };
        !sid.is_empty()
            && record.get("sessionId").and_then(Value::as_str) == Some(sid)
            && now - ran as f64 <= started / 1000.0 + SLACK
    }

    /// Whether `pid` is still the session `sid`
    fn still(pid: &str, sid: &str) -> bool {
        let ran = Self::claude_for(pid);
        if sid == RUNNER {
            return ran.is_some();
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64();
        Self::rule(&Self::record(pid), sid, ran, now)
    }

    /// One line for `pid`: ended, gone or failed
    fn end(pid: &str, sid: &str) -> String {
        if !Self::still(pid, sid) {
            return format!("gone {pid}");
        }
        let Ok(number) = pid.trim().parse::<i32>() else {
            return format!("failed {pid}: invalid pid");
        };
        // SAFETY: a plain SIGTERM to a pid that was just checked to be a session
        if unsafe { libc::kill(number, libc::SIGTERM) } != 0 {
            return format!("failed {pid}: {}", std::io::Error::last_os_error());
        }
        format!("ended {pid}")
    }

    pub fn run(args: &[String]) -> Result<String, Error> {
        if args.is_empty() || args.len() % 2 == 1 {
            return Err(Error::Usage(USAGE.into()));
        }
        let lines: Vec<String> = args
            .chunks(2)
            .map(|pair| Self::end(&pair[0], &pair[1]))
            .collect();
        let said = lines.join("\n");
        if lines.iter().any(|l| l.starts_with("failed ")) {
            Err(Error::Failed(said))
        } else {
            Ok(said)
        }
    }
}
