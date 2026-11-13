//! The old LaunchAgent: `local.pr-watch` ran the old watcher every check interval. prw serve checks by itself, so the
//! job is booted out and its plist removed from `~/Library/LaunchAgents`. The one step that cannot be taken back (the
//! old release writes both again when you go back to it).
use prw_core::config::Settings;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use prw_core::process::{self, Failed};
use prw_core::statedir::StateDir;
use prw_core::{home, machine, programs};

const LABEL: &str = "local.pr-watch";
const LIMIT: Duration = Duration::from_secs(90);
/// What launchd says of a job that is not loaded: as good as booted out.
const NOT_LOADED: &str = "No such process";

fn label(state_dir: &StateDir) -> String {
    Settings::of(state_dir)
        .setting("label")
        .as_str()
        .filter(|label| !label.is_empty())
        .unwrap_or(LABEL)
        .to_string()
}

/// The plist of the old LaunchAgent, when this system has a place for it.
pub fn plist(state_dir: &StateDir) -> Option<PathBuf> {
    home::user_dir().map(|dir| {
        dir.join("Library")
            .join("LaunchAgents")
            .join(format!("{}.plist", label(state_dir)))
    })
}

/// Boot the job out and remove its plist; one line says what happened. A job that is not loaded does not stop the
/// plist from going; a boot-out launchd refuses leaves the plist where it is, and says why.
#[allow(clippy::disallowed_methods)] // stray: no owner item yet
pub fn retire(state_dir: &StateDir, dry: bool) -> String {
    let Some(plist) = plist(state_dir).filter(|plist| plist.is_file()) else {
        return "LaunchAgent: absent".into();
    };
    if dry {
        return format!(
            "LaunchAgent: would be booted out, and {} removed",
            plist.display()
        );
    }
    if let Some(launchctl) = programs::find("launchctl") {
        let mut command = Command::new(launchctl);
        command.args([
            "bootout",
            &format!("gui/{}/{}", machine::user_id(), label(state_dir)),
        ]);
        match process::run(command, "launchctl", LIMIT) {
            Err(Failed::Said(said)) if !said.contains(NOT_LOADED) => {
                return format!("LaunchAgent: not booted out ({said}); its plist stays");
            }
            Err(Failed::TimedOut) => {
                return "LaunchAgent: not booted out (launchctl did not answer); its plist stays"
                    .into();
            }
            _ => {}
        }
    }
    match fs::remove_file(&plist) {
        Ok(()) => "LaunchAgent: booted out, its plist removed".into(),
        Err(why) => format!(
            "LaunchAgent: booted out, but {} stays: {why}",
            plist.display()
        ),
    }
}
