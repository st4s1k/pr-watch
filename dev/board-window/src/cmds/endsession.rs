use crate::error::Error;
use crate::reader::procs::run_of;
use num_traits::ToPrimitive;
use serde_json::Value;

const SLACK: f64 = 60.0;
const RUNNER: &str = "runner";
pub const USAGE: &str =
    "usage: endsession <pid> <session id|runner> [<pid> <session id|runner> ...]";

pub struct EndSession;

impl EndSession {
    fn is_claude(command: &str) -> bool {
        let command = command.trim();
        let command = command.strip_prefix('/').unwrap_or(command);
        prw_core::cli::Cli::ALL.iter().any(|cli| {
            command
                .strip_prefix(cli.word())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        })
    }

    fn claude_for(pid: &str) -> Option<u64> {
        let (ran, command) = run_of(pid)?;
        Self::is_claude(&command).then_some(ran)
    }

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

    pub fn rule(record: &Value, sid: &str, ran: Option<u64>, now: f64) -> bool {
        let (Some(ran), Some(started)) = (ran, record.get("startedAt").and_then(Value::as_f64))
        else {
            return false;
        };
        !sid.is_empty()
            && record.get("sessionId").and_then(Value::as_str) == Some(sid)
            && now - ran.to_f64().unwrap_or_default() <= started / 1000.0 + SLACK
    }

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

    fn end(pid: &str, sid: &str) -> String {
        if !Self::still(pid, sid) {
            return format!("gone {pid}");
        }
        let Ok(number) = pid.trim().parse::<i32>() else {
            return format!("failed {pid}: invalid pid");
        };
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
