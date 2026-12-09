use super::Setup;
use crate::cmds::devhome::DevHome;
use crate::program::{Program, PROGRAM};
use crate::reader::procs::{ps, Proc};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const LABEL: &str = "local.pr-watch-runner";
const DEV_APP_EXE: &str = "/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev)";

pub struct LaunchAgent;

impl LaunchAgent {
    fn escaped(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    #[cfg(test)]
    pub fn plist(label: &str, tools: &str, path: &str) -> String {
        Self::plist_for(label, tools, path, false)
    }

    pub fn plist_for(label: &str, tools: &str, path: &str, dev_app_installed: bool) -> String {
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
        let (label, tools_xml, path) = (
            Self::escaped(label),
            Self::escaped(tools),
            Self::escaped(path),
        );
        let program_args = if dev_app_installed {
            let exe = Self::escaped(DEV_APP_EXE);
            format!(
                "\t\t<string>{exe}</string>\n\t\t<string>--relaunched</string>\n\t\t<string>hidden</string>"
            )
        } else {
            let prw_dev = Self::escaped(&format!("{tools}/{PROGRAM}"));
            format!("\t\t<string>{prw_dev}</string>\n\t\t<string>tray</string>")
        };
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
    <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
    <plist version=\"1.0\">\n<dict>\n\
    \t<key>EnvironmentVariables</key>\n\t<dict>\n\t\t<key>PATH</key>\n\t\t<string>{path}</string>\n\t\t<key>PRW_DEV_TOOLS</key>\n\t\t<string>{tools_xml}</string>\n{named}\t</dict>\n\
    \t<key>KeepAlive</key>\n\t<dict>\n\t\t<key>SuccessfulExit</key>\n\t\t<false/>\n\t</dict>\n\
    \t<key>Label</key>\n\t<string>{label}</string>\n\
    \t<key>ProgramArguments</key>\n\t<array>\n{program_args}\n\t</array>\n\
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
        Self::plist_for(
            LABEL,
            tools,
            &std::env::var("PATH").unwrap_or_default(),
            Path::new(DEV_APP_EXE).is_file(),
        )
    }

    pub fn rewrite(tools: &Path) {
        let file = Self::plist_file();
        let want = Self::wanted(&tools.to_string_lossy());
        if file.is_file() && !fs::read(&file).is_ok_and(|have| have == want.as_bytes()) {
            let _ = fs::write(&file, want);
        }
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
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

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn trays_for(table: &[Proc], prw_dev: &str, dev_app: &str, skip_pid: i32) -> Vec<i32> {
        let tray_start = format!("{prw_dev} tray");
        table
            .iter()
            .filter(|p| {
                (p.command.starts_with(&tray_start) || p.command.starts_with(dev_app))
                    && !p.command.contains("--again")
            })
            .filter_map(|p| p.pid.parse().ok())
            .filter(|&pid| pid != skip_pid)
            .collect()
    }

    pub fn kick(tools: &Path) {
        let _ = Command::new(Program::of(tools))
            .args(["tray", "--again"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn();
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn again(tools: &Path) {
        let prw_dev = Program::of(tools).display().to_string();
        let own = i32::try_from(std::process::id()).unwrap_or(0);
        let trays = || {
            ps().map(|table| Self::trays_for(&table, &prw_dev, DEV_APP_EXE, own))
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
        } else if !Path::new(DEV_APP_EXE).is_file() {
            let _ = Command::new(Program::of(tools))
                .args(["tray", "--no-boot"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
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
        let boot = if Path::new(DEV_APP_EXE).is_file() {
            format!("{DEV_APP_EXE} --relaunched hidden")
        } else {
            format!("{tools}/{PROGRAM} tray")
        };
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
