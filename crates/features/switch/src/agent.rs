use prw_core::config::Settings;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use prw_core::computer::Computer;
use prw_core::process::{self, Failed};
use prw_core::programs;
use prw_core::statedir::StateDir;

const LABEL: &str = "local.pr-watch";
const LIMIT: Duration = Duration::from_secs(90);
const NOT_LOADED: &str = "No such process";

pub(crate) struct Agent<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Agent<'a> {
    pub(crate) fn new(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn label(&self) -> String {
        Settings::of(self.state_dir)
            .setting("label")
            .as_str()
            .filter(|label| !label.is_empty())
            .unwrap_or(LABEL)
            .to_string()
    }

    pub(crate) fn plist(&self) -> Option<PathBuf> {
        Computer::user_dir().map(|dir| {
            dir.join("Library")
                .join("LaunchAgents")
                .join(format!("{}.plist", self.label()))
        })
    }

    #[allow(clippy::disallowed_methods)]
    pub(crate) fn retire(&self, dry: bool) -> String {
        let Some(plist) = self.plist().filter(|plist| plist.is_file()) else {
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
                &format!("gui/{}/{}", Computer::user_id(), self.label()),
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
}
