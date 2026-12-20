use prw_answers::logs::LogName;
use prw_answers::refusal::Refusal;
use prw_core::open::Target;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::error::Read;
use crate::runtime::AppRuntime;

pub struct LogActs;

impl LogActs {
    fn shown(result: Result<(), prw_core::OpenError>, ok: String) -> Result<String, Refusal> {
        match result {
            Ok(()) => Ok(ok),
            Err(why) => Err(Refusal::conflict(why.to_string())),
        }
    }

    pub fn reveal_log_typed(state_dir: &StateDir, log: LogName) -> Result<String, Refusal> {
        let Some(file) = prw_activity::lines::LogFile {
            state_dir,
            name: log.key(),
        }
        .path() else {
            return Err(Refusal::conflict("which log? events or errors"));
        };
        Self::shown(
            Target(&file).reveal(),
            format!("Showing {}", file.display()),
        )
    }

    pub fn reveal_logs_typed(state_dir: &StateDir) -> Result<String, Refusal> {
        let folder = state_dir.logs();
        Self::shown(
            Target(&folder).open(),
            format!("Logs folder open: {}", folder.display()),
        )
    }

    pub fn support_bundle_typed(runtime: &AppRuntime) -> Result<String, Refusal> {
        let made = runtime.reader().and_then(|conn| {
            prw_activity::bundle::Bundle {
                state_dir: &runtime.state_dir,
                conn: &conn,
            }
            .make(clock::now())
            .map_err(Read::from)
        });
        match made {
            Err(why) => Err(Refusal::conflict(why.to_string())),
            Ok(file) => {
                let name = file
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let shown = Target(&file).reveal().is_ok();
                Ok(prw_core::support::SupportBundle::saved_line(&name, shown))
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/logacts.rs"]
mod tests;
