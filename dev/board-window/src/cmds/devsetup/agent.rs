// The part `agent`: the LaunchAgent that runs `prw-dev tray` at login, the program itself with no shell above it.
use super::Setup;
use crate::cmds::devhome::DevHome;
use crate::program::{Program, PROGRAM};
use crate::reader::procs::{ps, Proc};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const LABEL: &str = "local.pr-watch-runner";

/// The LaunchAgent of the runner, as one type
pub struct LaunchAgent;

impl LaunchAgent {
    /// The characters a plist's text must not hold as they are
    fn escaped(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    /// The agent's plist, byte for byte the text python's plistlib wrote: tabs, keys sorted, a newline at the end
    pub fn plist(label: &str, tools: &str, path: &str) -> String {
        let home = Self::escaped(&DevHome::of(tools).to_string_lossy());
        let named = std::env::var_os("PR_WATCH_DEV_HOME")
            .filter(|v| !v.is_empty())
            .map(|v| {
                format!(
                    "\t\t<key>PR_WATCH_DEV_HOME</key>\n\t\t<string>{}</string>\n",
                    Self::escaped(&v.to_string_lossy())
                )
            })
            .unwrap_or_default();
        let (label, tools, path) = (
            Self::escaped(label),
            Self::escaped(tools),
            Self::escaped(path),
        );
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

    fn plist_file() -> PathBuf {
        Setup::home().join(format!("Library/LaunchAgents/{LABEL}.plist"))
    }

    fn wanted(tools: &str) -> String {
        Self::plist(LABEL, tools, &std::env::var("PATH").unwrap_or_default())
    }

    pub fn rewrite(tools: &Path) {
        let file = Self::plist_file();
        let want = Self::wanted(&tools.to_string_lossy());
        if file.is_file() && !fs::read(&file).is_ok_and(|have| have == want.as_bytes()) {
            let _ = fs::write(&file, want);
        }
    }

    pub fn reload_with(file: &Path, domain: &str, mut run: impl FnMut(&[&str]) -> bool) {
        let target = format!("{domain}/{LABEL}");
        if !file.is_file() || !run(&["print", &target]) {
            return;
        }
        run(&["bootout", &target]);
        let path = file.to_string_lossy();
        for _ in 0..20 {
            if run(&["bootstrap", domain, &path]) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    /// The pids of the trays of `program` ("<program> tray ..."); the helper that starts them again (`--again`) is not one
    pub fn trays(table: &[Proc], program: &str) -> Vec<i32> {
        let start = format!("{program} tray");
        table
            .iter()
            .filter(|p| p.command.starts_with(&start) && !p.command.contains("--again"))
            .filter_map(|p| p.pid.parse().ok())
            .collect()
    }

    /// Starts the tray again, from a helper process of its own: Start may run in the tray itself, which the helper ends
    pub fn kick(tools: &Path) {
        use std::process::Stdio;
        let _ = Command::new(Program::of(tools))
            .args(["tray", "--again"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn();
    }

    /// The helper's work: every tray ends (one the window started holds the lock too), then the new one starts: by launchd, from the
    /// new plist, when the agent is loaded, else a plain one
    pub fn again(tools: &Path) {
        let program = Program::of(tools).display().to_string();
        let trays = || {
            ps().map(|table| Self::trays(&table, &program))
                .unwrap_or_default()
        };
        for pid in trays() {
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        for _ in 0..50 {
            if trays().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let domain = format!("gui/{}", unsafe { libc::getuid() });
        if Setup::quiet(Command::new("launchctl").args(["print", &format!("{domain}/{LABEL}")])) {
            Self::reload_with(&Self::plist_file(), &domain, |args| {
                Setup::quiet(Command::new("launchctl").args(args))
            });
        } else {
            let _ = Command::new(Program::of(tools))
                .args(["tray", "--no-boot"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .process_group(0)
                .spawn();
        }
    }

    pub fn ensure(s: &mut Setup) {
        println!("LaunchAgent {LABEL}");
        let tools = s.t.to_string_lossy().into_owned();
        let want = Self::wanted(&tools);
        let file = Self::plist_file();
        let domain = format!("gui/{}", unsafe { libc::getuid() });
        let loaded =
            Setup::quiet(Command::new("launchctl").args(["print", &format!("{domain}/{LABEL}")]));
        let boot = format!("{tools}/{PROGRAM} tray");
        if fs::read(&file).is_ok_and(|have| have == want.as_bytes()) && loaded {
            s.say(format!("there, runs {boot}"));
            return;
        }
        let _ = fs::create_dir_all(file.parent().unwrap_or(&file));
        let _ = fs::create_dir_all(DevHome::of(&s.t).join("state"));
        let tmp = file.with_extension("plist.tmp");
        if fs::write(&tmp, &want)
            .and_then(|()| fs::rename(&tmp, &file))
            .is_err()
        {
            s.say(format!("not written to {}", file.display()));
            return;
        }
        if loaded {
            // only the file differs: no reload, which would run boot now, and boot starts a runner you stopped alone
            s.say(format!("written: runs {boot} at the next login"));
            return;
        }
        if Setup::quiet(
            Command::new("launchctl")
                .args(["bootstrap", &domain])
                .arg(&file),
        ) {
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
