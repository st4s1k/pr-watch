use std::collections::HashSet;

use portable_pty::CommandBuilder;
use prw_core::session::env;

use super::launchd;

pub(crate) struct PtyCommand;

impl PtyCommand {
    pub(crate) fn build(
        program: &str,
        args: &[String],
        carried: &[(String, String)],
        strip_marks: bool,
    ) -> CommandBuilder {
        let mut command = CommandBuilder::new(program);
        command.args(args);
        command.env_clear();
        let mut overrides: HashSet<String> =
            carried.iter().map(|(name, _)| Self::key(name)).collect();
        overrides.insert(Self::key("TERM"));
        if strip_marks {
            for key in env::MARKS {
                overrides.insert(Self::key(key));
            }
            overrides.insert(Self::key(launchd::ENV_FILE));
            overrides.insert(Self::key(launchd::LABEL));
        }
        for (name, value) in std::env::vars_os() {
            let name_str = name.to_string_lossy();
            if !overrides.contains(&Self::key(&name_str)) {
                command.env(name, value);
            }
        }
        for (name, value) in carried {
            command.env(name, value);
        }
        if let Ok(folder) = std::env::current_dir() {
            command.cwd(folder);
        }
        command.env("TERM", "xterm-256color");
        command
    }

    fn key(name: &str) -> String {
        if cfg!(windows) {
            name.to_ascii_lowercase()
        } else {
            name.to_string()
        }
    }
}
