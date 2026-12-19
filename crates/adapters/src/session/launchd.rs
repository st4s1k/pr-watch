use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use prw_core::process;
use prw_core::session::env;
use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;

pub const ENV_FILE: &str = "PRW_HOST_ENV_FILE";
pub const LABEL: &str = "PRW_LAUNCHD_LABEL";

const LIMIT: Duration = Duration::from_secs(10);

static ALLOWED: AtomicBool = AtomicBool::new(false);

pub fn allow() {
    ALLOWED.store(true, Ordering::Relaxed);
}

pub fn allowed() -> bool {
    cfg!(target_os = "macos") && ALLOWED.load(Ordering::Relaxed)
}

#[derive(Debug, PartialEq, Eq)]
pub enum JobState {
    Gone,
    Running,
    Ended(Option<i32>),
}

#[derive(Debug, thiserror::Error)]
pub enum LaunchdError {
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub trait Launchctl: Send + Sync {
    fn bootstrap(&self, plist: &Path) -> Result<(), LaunchdError>;
    fn bootout(&self, label: &str);
    fn state(&self, label: &str) -> JobState;
}

pub struct RealLaunchctl;

impl RealLaunchctl {
    fn domain() -> String {
        #[cfg(unix)]
        let uid = unsafe { libc::getuid() };
        #[cfg(not(unix))]
        let uid = 0;
        format!("gui/{uid}")
    }

    pub fn read(printed: &str) -> JobState {
        let value = |name: &str| {
            printed
                .lines()
                .map(str::trim)
                .find_map(|line| line.strip_prefix(name)?.strip_prefix(" = "))
        };
        if value("pid").is_some_and(|pid| pid.parse::<u32>().is_ok_and(|pid| pid > 0)) {
            return JobState::Running;
        }
        let code = value("last exit code").or_else(|| value("last exit status"));
        JobState::Ended(code.and_then(|code| code.parse().ok()))
    }
}

impl Launchctl for RealLaunchctl {
    fn bootstrap(&self, plist: &Path) -> Result<(), LaunchdError> {
        let mut command = Command::new("/bin/launchctl");
        command.args(["bootstrap", &Self::domain()]).arg(plist);
        let output = process::run_raw(command, "launchctl bootstrap", LIMIT)
            .map_err(|why| LaunchdError::Refused(why.to_string()))?;
        if output.code == 0 {
            return Ok(());
        }
        Err(LaunchdError::Refused(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ))
    }

    fn bootout(&self, label: &str) {
        let target = format!("{}/{label}", Self::domain());
        let mut command = Command::new("/bin/launchctl");
        command.args(["bootout", &target]);
        let _ = process::run_quiet(command, "launchctl bootout", LIMIT);
    }

    fn state(&self, label: &str) -> JobState {
        let target = format!("{}/{label}", Self::domain());
        let mut command = Command::new("/bin/launchctl");
        command.args(["print", &target]);
        match process::run_raw(command, "launchctl print", LIMIT) {
            Ok(output) if output.code == 0 => Self::read(&String::from_utf8_lossy(&output.stdout)),
            _ => JobState::Gone,
        }
    }
}

pub struct Label;

impl Label {
    pub fn of(state: &StateDir, id: &SessionId) -> String {
        let mut hash: u32 = 0x811c_9dc5;
        for byte in state.display().to_string().bytes() {
            hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
        format!("local.pr-watch-host.{hash:08x}.{id}")
    }
}

pub struct Spec<'a> {
    pub label: &'a str,
    pub program: &'a Path,
    pub args: &'a [String],
    pub dir: &'a Path,
    pub env: &'a [(String, String)],
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Started,
    Refused(String),
    Ended(Option<i32>),
    Silent,
}

pub struct Launchd<'a> {
    ctl: &'a dyn Launchctl,
    folder: PathBuf,
}

impl<'a> Launchd<'a> {
    const PLAIN: [&'static str; 3] = ["PATH", "HOME", "USER"];
    const POLL: u32 = 4;

    pub fn new(ctl: &'a dyn Launchctl, folder: PathBuf) -> Self {
        Self { ctl, folder }
    }

    pub fn forget(&self, label: &str) {
        self.ctl.bootout(label);
    }

    pub fn sweep(&self, older_than: Duration) -> usize {
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            return 0;
        };
        let now = std::time::SystemTime::now();
        entries
            .flatten()
            .filter(|entry| {
                let path = entry.path();
                let ours = matches!(
                    path.extension().and_then(|ext| ext.to_str()),
                    Some("env" | "plist")
                );
                ours && entry
                    .metadata()
                    .and_then(|meta| meta.modified())
                    .is_ok_and(|at| now.duration_since(at).unwrap_or_default() >= older_than)
            })
            .filter(|entry| std::fs::remove_file(entry.path()).is_ok())
            .count()
    }

    pub fn start(
        &self,
        spec: &Spec<'_>,
        limit: Duration,
        mut ready: impl FnMut() -> bool,
    ) -> Outcome {
        let plist = self.folder.join(format!("{}.plist", spec.label));
        let handoff = self.folder.join(format!("{}.env", spec.label));
        if let Err(why) = self.write(spec, &plist, &handoff) {
            let _ = std::fs::remove_file(&handoff);
            let _ = std::fs::remove_file(&plist);
            return Outcome::Refused(why.to_string());
        }
        self.ctl.bootout(spec.label);
        let loaded = self.ctl.bootstrap(&plist);
        let _ = std::fs::remove_file(&plist);
        if let Err(why) = loaded {
            let _ = std::fs::remove_file(&handoff);
            return Outcome::Refused(why.to_string());
        }
        let outcome = self.wait(spec.label, limit, &mut ready);
        let _ = std::fs::remove_file(&handoff);
        outcome
    }

    fn wait(&self, label: &str, limit: Duration, ready: &mut impl FnMut() -> bool) -> Outcome {
        let deadline = Instant::now() + limit;
        let mut round: u32 = 0;
        while Instant::now() < deadline {
            if ready() {
                return Outcome::Started;
            }
            if round.is_multiple_of(Self::POLL) {
                match self.ctl.state(label) {
                    JobState::Running => {}
                    JobState::Gone => {
                        return if ready() {
                            Outcome::Started
                        } else {
                            Outcome::Ended(None)
                        };
                    }
                    JobState::Ended(code) => {
                        self.ctl.bootout(label);
                        return Outcome::Ended(code);
                    }
                }
            }
            round += 1;
            std::thread::sleep(Duration::from_millis(25));
        }
        self.ctl.bootout(label);
        Outcome::Silent
    }

    fn write(&self, spec: &Spec<'_>, plist: &Path, handoff: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        let carried: Vec<[&str; 2]> = spec
            .env
            .iter()
            .map(|(name, value)| [name.as_str(), value.as_str()])
            .collect();
        Self::private(handoff, &serde_json::to_string(&carried)?)?;
        Self::private(plist, &Self::plist(spec, handoff))
    }

    #[cfg(unix)]
    fn private(path: &Path, body: &str) -> std::io::Result<()> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let _ = std::fs::remove_file(path);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(body.as_bytes())
    }

    #[cfg(not(unix))]
    fn private(path: &Path, body: &str) -> std::io::Result<()> {
        prw_core::safefile::SafeFile::write(path, body.as_bytes())
    }

    pub fn plist(spec: &Spec<'_>, handoff: &Path) -> String {
        let mut plain: Vec<(String, String)> = env::QUIET
            .iter()
            .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
            .collect();
        plain.extend(
            spec.env
                .iter()
                .filter(|(name, _)| Self::PLAIN.iter().any(|plain| plain == name))
                .cloned(),
        );
        plain.push((ENV_FILE.to_string(), handoff.display().to_string()));
        plain.push((LABEL.to_string(), spec.label.to_string()));
        let strings = |items: Vec<String>| {
            items.iter().fold(String::new(), |mut xml, item| {
                let _ = writeln!(xml, "    <string>{}</string>", Self::escape(item));
                xml
            })
        };
        let program = std::iter::once(spec.program.display().to_string())
            .chain(spec.args.iter().cloned())
            .collect();
        let env_xml = plain.iter().fold(String::new(), |mut xml, (name, value)| {
            let _ = writeln!(
                xml,
                "    <key>{}</key>\n    <string>{}</string>",
                Self::escape(name),
                Self::escape(value)
            );
            xml
        });
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>Label</key>\n\
  <string>{}</string>\n\
  <key>ProgramArguments</key>\n\
  <array>\n\
{}\
  </array>\n\
  <key>WorkingDirectory</key>\n\
  <string>{}</string>\n\
  <key>EnvironmentVariables</key>\n\
  <dict>\n\
{env_xml}\
  </dict>\n\
  <key>ProcessType</key>\n\
  <string>Interactive</string>\n\
  <key>RunAtLoad</key>\n\
  <true/>\n\
</dict>\n\
</plist>\n",
            Self::escape(spec.label),
            strings(program),
            Self::escape(&spec.dir.display().to_string()),
        )
    }

    fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
}

#[derive(Debug, Default)]
pub struct Handoff {
    pub carried: Vec<(String, String)>,
    label: Option<String>,
}

impl Handoff {
    pub fn take(path: Option<std::ffi::OsString>, label: Option<std::ffi::OsString>) -> Self {
        let Some(path) = path.map(PathBuf::from) else {
            return Self::default();
        };
        let text = std::fs::read_to_string(&path);
        let _ = std::fs::remove_file(&path);
        let Ok(text) = text else {
            return Self::default();
        };
        Self {
            carried: serde_json::from_str(&text).unwrap_or_default(),
            label: label.and_then(|label| label.into_string().ok()),
        }
    }

    pub fn leave(&self, ctl: &dyn Launchctl) {
        if let Some(label) = &self.label {
            ctl.bootout(label);
        }
    }
}

#[cfg(all(test, unix))]
#[path = "tests/launchd.rs"]
pub(crate) mod tests;
