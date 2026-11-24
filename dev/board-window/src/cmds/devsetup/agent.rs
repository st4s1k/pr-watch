// The part `agent`: the LaunchAgent that runs `prw-dev tray` at login, the program itself with no shell above it.
use crate::cmds::devhome::DevHome;
use super::Setup;
use crate::program::PROGRAM;
use std::fs;
use std::process::Command;

const LABEL: &str = "local.pr-watch-runner";

/// The LaunchAgent of the runner, as one type
pub struct LaunchAgent;

impl LaunchAgent {
    /// The characters a plist's text must not hold as they are
    fn escaped(text: &str) -> String {
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }

    /// The agent's plist, byte for byte the text python's plistlib wrote: tabs, keys sorted, a newline at the end
    pub fn plist(label: &str, tools: &str, path: &str) -> String {
        let home = Self::escaped(&DevHome::of(tools).to_string_lossy());
        let named = if home == Self::escaped(tools) { String::new() } else { format!("\t\t<key>PR_WATCH_DEV_HOME</key>\n\t\t<string>{home}</string>\n") };
        let (label, tools, path) = (Self::escaped(label), Self::escaped(tools), Self::escaped(path));
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
    <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
    <plist version=\"1.0\">\n<dict>\n\
    \t<key>EnvironmentVariables</key>\n\t<dict>\n\t\t<key>PATH</key>\n\t\t<string>{path}</string>\n{named}\t</dict>\n\
    \t<key>KeepAlive</key>\n\t<dict>\n\t\t<key>SuccessfulExit</key>\n\t\t<false/>\n\t</dict>\n\
    \t<key>Label</key>\n\t<string>{label}</string>\n\
    \t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>{tools}/{PROGRAM}</string>\n\t\t<string>tray</string>\n\t</array>\n\
    \t<key>RunAtLoad</key>\n\t<true/>\n\
    \t<key>StandardErrorPath</key>\n\t<string>{home}/state/boot.log</string>\n\
    \t<key>StandardOutPath</key>\n\t<string>{home}/state/boot.log</string>\n\
    </dict>\n</plist>\n"
        )
    }

    pub fn ensure(s: &mut Setup) {
        println!("LaunchAgent {LABEL}");
        let tools = s.t.to_string_lossy().into_owned();
        let want = Self::plist(LABEL, &tools, &std::env::var("PATH").unwrap_or_default());
        let file = Setup::home().join(format!("Library/LaunchAgents/{LABEL}.plist"));
        let domain = format!("gui/{}", unsafe { libc::getuid() });
        let loaded = Setup::quiet(Command::new("launchctl").args(["print", &format!("{domain}/{LABEL}")]));
        let boot = format!("{tools}/{PROGRAM} tray");
        if fs::read(&file).is_ok_and(|have| have == want.as_bytes()) && loaded {
            s.say(format!("there, runs {boot}"));
            return;
        }
        let _ = fs::create_dir_all(file.parent().unwrap_or(&file));
        let _ = fs::create_dir_all(DevHome::of(&s.t).join("state"));
        let tmp = file.with_extension("plist.tmp");
        if fs::write(&tmp, &want).and_then(|()| fs::rename(&tmp, &file)).is_err() {
            s.say(format!("not written to {}", file.display()));
            return;
        }
        if loaded {
            // only the file differs: no reload, which would run boot now, and boot starts a runner you stopped alone
            s.say(format!("written: runs {boot} at the next login"));
            return;
        }
        if Setup::quiet(Command::new("launchctl").args(["bootstrap", &domain]).arg(&file)) {
            s.say(format!("loaded: runs {boot} at login, and now"));
        } else {
            s.say(format!("written to {}, not loaded", file.display()));
            s.need(format!("launchctl bootstrap {domain} {}", file.display()));
        }
    }
}

#[cfg(test)]
#[path = "tests/agent.rs"]
mod tests;
