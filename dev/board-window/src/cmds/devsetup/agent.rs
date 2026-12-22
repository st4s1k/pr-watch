use super::Setup;
use crate::cmds::devhome::DevHome;
use crate::cmds::files::put_unique;
use crate::error::Error;
use crate::program::{Program, PROGRAM};
use crate::reader::procs::{ps, Proc};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const LABEL: &str = "local.pr-watch-runner";
const DEV_APP_EXE: &str = "/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev)";

pub struct EnsureSpec<'a> {
    pub file: &'a Path,
    pub want: &'a str,
    pub want_program: &'a str,
    pub boot: &'a str,
    pub domain: &'a str,
    pub print_out: Option<&'a str>,
    pub already_running: bool,
}

pub struct EnsureOutcome {
    pub said: String,
    pub need: Option<String>,
}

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

    pub fn rewrite(tools: &Path) -> Result<(), Error> {
        Self::rewrite_at(&Self::plist_file(), &Self::wanted(&tools.to_string_lossy()))
    }

    fn rewrite_at(file: &Path, want: &str) -> Result<(), Error> {
        if file.is_file() && !fs::read(file).is_ok_and(|have| have == want.as_bytes()) {
            put_unique(file, want)?;
        }
        Ok(())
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

    pub fn loaded_program(print_out: &str) -> Option<&str> {
        print_out
            .lines()
            .find_map(|line| line.trim().strip_prefix("program = "))
            .map(str::trim)
            .filter(|program| !program.is_empty())
    }

    pub fn program_running(
        table: &[Proc],
        prw_dev: &str,
        dev_app: &str,
        dev_app_installed: bool,
    ) -> bool {
        let wanted = if dev_app_installed {
            dev_app.to_string()
        } else {
            format!("{prw_dev} tray")
        };
        table
            .iter()
            .any(|p| p.command.starts_with(&wanted) && !p.command.contains("--again"))
    }

    fn bootstrap_after_bootout(
        domain: &str,
        path: &str,
        run: &mut impl FnMut(&[&str]) -> bool,
    ) -> bool {
        for _ in 0..20 {
            if run(&["bootstrap", domain, path]) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        false
    }

    pub fn ensure_with(
        spec: &EnsureSpec<'_>,
        mut run: impl FnMut(&[&str]) -> bool,
    ) -> EnsureOutcome {
        let loaded = spec.print_out.is_some();
        let loaded_prog = spec.print_out.and_then(Self::loaded_program);
        let program_changed = loaded && loaded_prog != Some(spec.want_program);
        let plist_matches = fs::read(spec.file).is_ok_and(|have| have == spec.want.as_bytes());
        if loaded && !program_changed && plist_matches {
            return EnsureOutcome {
                said: format!("there, runs {}", spec.boot),
                need: None,
            };
        }
        if !plist_matches {
            let _ = fs::create_dir_all(spec.file.parent().unwrap_or(spec.file));
            if let Err(why) = put_unique(spec.file, spec.want) {
                let line = format!("not written to {}: {why}", spec.file.display());
                return EnsureOutcome {
                    said: line.clone(),
                    need: Some(line),
                };
            }
        }
        if loaded && !program_changed {
            return EnsureOutcome {
                said: format!("written: runs {} at the next login", spec.boot),
                need: None,
            };
        }
        let path = spec.file.to_string_lossy().into_owned();
        if loaded && program_changed {
            let target = format!("{}/{LABEL}", spec.domain);
            run(&["bootout", &target]);
            if spec.already_running {
                return EnsureOutcome {
                    said: format!(
                        "switched: stopped old job; runs {} at the next login (already runs)",
                        spec.boot
                    ),
                    need: None,
                };
            }
            if Self::bootstrap_after_bootout(spec.domain, &path, &mut run) {
                return EnsureOutcome {
                    said: format!("switched: runs {} at login, and now", spec.boot),
                    need: None,
                };
            }
            return EnsureOutcome {
                said: format!("written to {}, not loaded", spec.file.display()),
                need: Some(format!(
                    "launchctl bootstrap {} {}",
                    spec.domain,
                    spec.file.display()
                )),
            };
        }
        if spec.already_running {
            return EnsureOutcome {
                said: format!(
                    "written: runs {} at the next login (already runs)",
                    spec.boot
                ),
                need: None,
            };
        }
        if run(&["bootstrap", spec.domain, &path]) {
            EnsureOutcome {
                said: format!("loaded: runs {} at login, and now", spec.boot),
                need: None,
            }
        } else {
            EnsureOutcome {
                said: format!("written to {}, not loaded", spec.file.display()),
                need: Some(format!(
                    "launchctl bootstrap {} {}",
                    spec.domain,
                    spec.file.display()
                )),
            }
        }
    }

    pub fn ensure(s: &mut Setup) {
        println!("LaunchAgent {LABEL}");
        let tools = s.t.to_string_lossy().into_owned();
        let dev_app_installed = Path::new(DEV_APP_EXE).is_file();
        let want = Self::plist_for(
            LABEL,
            &tools,
            &std::env::var("PATH").unwrap_or_default(),
            dev_app_installed,
        );
        let file = Self::plist_file();
        let domain = format!("gui/{}", unsafe { libc::getuid() });
        let target = format!("{domain}/{LABEL}");
        let print_out = Setup::output(Command::new("launchctl").args(["print", &target]));
        let prw_dev = format!("{tools}/{PROGRAM}");
        let (want_program, boot) = if dev_app_installed {
            (DEV_APP_EXE, format!("{DEV_APP_EXE} --relaunched hidden"))
        } else {
            (prw_dev.as_str(), format!("{prw_dev} tray"))
        };
        let already_running = ps().is_ok_and(|table| {
            Self::program_running(&table, &prw_dev, DEV_APP_EXE, dev_app_installed)
        });
        let _ = fs::create_dir_all(DevHome::of(&s.t).join("state"));
        let outcome = Self::ensure_with(
            &EnsureSpec {
                file: &file,
                want: &want,
                want_program,
                boot: &boot,
                domain: &domain,
                print_out: print_out.as_deref(),
                already_running,
            },
            |args| Setup::quiet(Command::new("launchctl").args(args)),
        );
        s.say(outcome.said);
        if let Some(command) = outcome.need {
            s.need(command);
        }
    }
}

#[cfg(test)]
#[path = "tests/agent.rs"]
mod tests;
