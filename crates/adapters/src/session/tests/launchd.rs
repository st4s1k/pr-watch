use super::*;
use std::collections::VecDeque;
use std::sync::Mutex;

pub(crate) struct Fake {
    pub folder: PathBuf,
    pub states: Mutex<VecDeque<JobState>>,
    pub refuse: Option<String>,
    pub events: Mutex<Vec<String>>,
    pub plist: Mutex<String>,
    pub plist_mode: Mutex<u32>,
    pub handoff: Mutex<String>,
    pub handoff_mode: Mutex<u32>,
}

impl Fake {
    pub fn new(folder: &Path, states: Vec<JobState>) -> Self {
        Self {
            folder: folder.to_path_buf(),
            states: Mutex::new(states.into()),
            refuse: None,
            events: Mutex::new(Vec::new()),
            plist: Mutex::new(String::new()),
            plist_mode: Mutex::new(0),
            handoff: Mutex::new(String::new()),
            handoff_mode: Mutex::new(0),
        }
    }

    pub fn refusing(mut self, why: &str) -> Self {
        self.refuse = Some(why.to_string());
        self
    }

    pub fn seen(&self) -> Vec<String> {
        self.events.lock().unwrap().clone()
    }

    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).map_or(0, |meta| meta.permissions().mode() & 0o777)
    }
}

impl Launchctl for Fake {
    fn bootstrap(&self, plist: &Path) -> Result<(), LaunchdError> {
        self.events.lock().unwrap().push("bootstrap".into());
        *self.plist.lock().unwrap() = std::fs::read_to_string(plist).unwrap_or_default();
        *self.plist_mode.lock().unwrap() = Self::mode(plist);
        let handoff = plist.with_extension("env");
        *self.handoff.lock().unwrap() = std::fs::read_to_string(&handoff).unwrap_or_default();
        *self.handoff_mode.lock().unwrap() = Self::mode(&handoff);
        self.refuse
            .clone()
            .map_or(Ok(()), |why| Err(LaunchdError::Refused(why)))
    }

    fn bootout(&self, label: &str) {
        self.events.lock().unwrap().push(format!("bootout {label}"));
    }

    fn state(&self, _label: &str) -> JobState {
        self.states
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(JobState::Running)
    }
}

pub(crate) fn folder(name: &str) -> PathBuf {
    #[cfg(unix)]
    let base = PathBuf::from("/tmp");
    #[cfg(not(unix))]
    let base = std::env::temp_dir();
    let dir = base.join(format!("prw-launchd-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn secret_env() -> Vec<(String, String)> {
    vec![
        ("PATH".into(), "/usr/bin".into()),
        ("GH_TOKEN".into(), "made-up-secret-value".into()),
        ("SSH_AUTH_SOCK".into(), "/tmp/made-up-agent.sock".into()),
    ]
}

fn start(fake: &Fake, label: &str, limit: Duration, ready: impl FnMut() -> bool) -> Outcome {
    let args = vec![
        "chat-1".to_string(),
        "--".to_string(),
        "/bin/echo".to_string(),
    ];
    let env = secret_env();
    let spec = Spec {
        label,
        program: Path::new("/made-up/pr-watch-session"),
        args: &args,
        dir: Path::new("/made-up/work"),
        env: &env,
    };
    Launchd::new(fake, fake.folder.clone()).start(&spec, limit, ready)
}

#[test]
fn the_label_differs_per_state_folder_for_the_same_session_id() {
    let id: SessionId = "chat-1".parse().unwrap();
    let app = Label::of(&StateDir::new("/made-up/app"), &id);
    let dev = Label::of(&StateDir::new("/made-up/dev"), &id);

    assert_ne!(app, dev);
    assert_eq!(app, Label::of(&StateDir::new("/made-up/app"), &id));
    assert!(app.starts_with("local.pr-watch-host.") && app.ends_with(".chat-1"));
}

#[test]
fn the_port_gets_the_program_arguments_folder_and_label_and_the_files_are_private() {
    let dir = folder("private");
    let fake = Fake::new(&dir, vec![JobState::Running]);

    let outcome = start(&fake, "local.test.one", Duration::from_secs(5), || {
        !fake.seen().is_empty() && fake.seen().contains(&"bootstrap".to_string())
    });

    assert_eq!(outcome, Outcome::Started);
    let plist = fake.plist.lock().unwrap().clone();
    assert!(plist.contains("<string>local.test.one</string>"), "{plist}");
    assert!(plist.contains("<string>/made-up/pr-watch-session</string>"));
    assert!(plist.contains("<string>chat-1</string>"));
    let flat: String = plist.split_whitespace().collect();
    assert!(
        flat.contains("<key>WorkingDirectory</key><string>/made-up/work</string>"),
        "{plist}"
    );
    assert_eq!(*fake.plist_mode.lock().unwrap(), 0o600);
    assert_eq!(*fake.handoff_mode.lock().unwrap(), 0o600);
    assert!(
        !dir.join("local.test.one.plist").exists(),
        "plist stays after the load"
    );
    assert!(
        !dir.join("local.test.one.env").exists(),
        "env file stays after the start"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn no_secret_of_the_environment_is_in_the_plist_and_the_whole_environment_is_in_the_private_file() {
    let dir = folder("secret");
    let fake = Fake::new(&dir, vec![]);

    start(&fake, "local.test.two", Duration::from_secs(5), || true);

    let plist = fake.plist.lock().unwrap().clone();
    assert!(!plist.contains("made-up-secret-value"), "{plist}");
    assert!(!plist.contains("made-up-agent.sock"), "{plist}");
    assert!(plist.contains("<key>PATH</key>"));
    assert!(plist.contains("<key>PRW_HOST_ENV_FILE</key>"));
    let handoff = fake.handoff.lock().unwrap().clone();
    assert!(handoff.contains("made-up-secret-value"), "{handoff}");
    assert!(handoff.contains("SSH_AUTH_SOCK"), "{handoff}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_job_that_ends_at_once_reports_its_exit_code_well_before_the_limit_and_leaves_launchd() {
    let dir = folder("ends");
    let fake = Fake::new(&dir, vec![JobState::Ended(Some(35))]);
    let began = Instant::now();

    let outcome = start(&fake, "local.test.three", Duration::from_secs(60), || false);

    assert_eq!(outcome, Outcome::Ended(Some(35)));
    assert!(began.elapsed() < Duration::from_secs(5));
    assert_eq!(
        fake.seen().last().unwrap(),
        "bootout local.test.three",
        "{:?}",
        fake.seen()
    );
    assert!(!dir.join("local.test.three.env").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_job_already_gone_is_ended_unless_its_host_answered() {
    let dir = folder("gone");
    let fake = Fake::new(&dir, vec![JobState::Gone]);
    let mut asked = 0;
    let started = start(&fake, "local.test.four", Duration::from_secs(5), || {
        asked += 1;
        asked > 1
    });
    assert_eq!(started, Outcome::Started);

    let fake = Fake::new(&dir, vec![JobState::Gone]);
    let ended = start(&fake, "local.test.four", Duration::from_secs(5), || false);
    assert_eq!(ended, Outcome::Ended(None));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_refusal_leaves_no_file_and_asks_for_the_direct_start() {
    let dir = folder("refused");
    let fake = Fake::new(&dir, vec![]).refusing("Bootstrap failed: 5");

    let outcome = start(&fake, "local.test.five", Duration::from_secs(5), || false);

    assert_eq!(outcome, Outcome::Refused("Bootstrap failed: 5".into()));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_silent_job_is_booted_out_after_the_limit_so_no_second_host_runs_beside_it() {
    let dir = folder("silent");
    let fake = Fake::new(&dir, vec![]);

    let outcome = start(&fake, "local.test.six", Duration::from_millis(150), || {
        false
    });

    assert_eq!(outcome, Outcome::Silent);
    assert_eq!(fake.seen().last().unwrap(), "bootout local.test.six");
    assert!(!dir.join("local.test.six.env").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn launchctl_print_is_read_as_running_ended_with_a_code_or_ended_without_one() {
    let running = "gui/123/local.x = {\n\tstate = running\n\tpid = 4242\n\tlast exit code = (never exited)\n}";
    let ended = "gui/123/local.x = {\n\tstate = not running\n\tlast exit code = 35\n}";
    let fresh = "gui/123/local.x = {\n\tstate = not running\n\tlast exit code = (never exited)\n}";

    assert_eq!(RealLaunchctl::read(running), JobState::Running);
    assert_eq!(RealLaunchctl::read(ended), JobState::Ended(Some(35)));
    assert_eq!(RealLaunchctl::read(fresh), JobState::Ended(None));
}

#[test]
fn the_host_reads_its_environment_file_once_and_leaves_launchd_by_its_label() {
    let dir = folder("handoff");
    let file = dir.join("job.env");
    std::fs::write(&file, r#"[["A","1"],["GH_TOKEN","made-up"]]"#).unwrap();

    let label = Some("local.test.seven".into());

    let handoff = Handoff::take(Some(file.clone().into_os_string()), label.clone());

    assert_eq!(
        handoff.carried,
        [
            ("A".to_string(), "1".to_string()),
            ("GH_TOKEN".to_string(), "made-up".to_string())
        ]
    );
    assert!(!file.exists());
    let fake = Fake::new(&dir, vec![]);
    handoff.leave(&fake);
    assert_eq!(fake.seen(), ["bootout local.test.seven"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_label_with_no_environment_file_behind_it_is_not_the_hosts_own_and_is_never_booted_out() {
    let dir = folder("inherited");
    let missing = dir.join("gone.env").into_os_string();
    let label = Some("local.pr-watch-host.live.pr-watch-bugs".into());
    let fake = Fake::new(&dir, vec![]);

    Handoff::take(Some(missing), label.clone()).leave(&fake);
    Handoff::take(None, label).leave(&fake);
    Handoff::take(None, None).leave(&fake);

    assert_eq!(fake.seen(), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_plist_keeps_telemetry_off_escapes_xml_and_runs_interactive() {
    let env = secret_env();
    let args = vec!["a&b<c>".to_string()];
    let spec = Spec {
        label: "local.test.eight",
        program: Path::new("/made-up/pr-watch-session"),
        args: &args,
        dir: Path::new("/made-up/work"),
        env: &env,
    };

    let xml = Launchd::plist(&spec, Path::new("/made-up/job.env"));

    assert!(xml.contains("<string>a&amp;b&lt;c&gt;</string>"), "{xml}");
    assert!(xml.contains("<key>DISABLE_TELEMETRY</key>"), "{xml}");
    assert!(xml.contains("<key>DO_NOT_TRACK</key>"), "{xml}");
    let flat: String = xml.split_whitespace().collect();
    assert!(
        flat.contains("<key>ProcessType</key><string>Interactive</string>"),
        "{xml}"
    );
    assert!(!xml.contains("Background"), "{xml}");
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "starts a real launchd job of its own, by hand: cargo nextest run -p prw-adapters --run-ignored only -E 'test(a_real_job)'"]
fn a_real_job_carries_its_environment_and_leaves_launchd_when_its_host_ends() {
    use crate::session::client::Client;
    let host = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/pr-watch-session");
    assert!(host.is_file(), "build prw-host first");
    let dir = folder("real");
    let state = StateDir::new(dir.join("state"));
    std::fs::create_dir_all(state.join("sessions")).unwrap();
    let out = dir.join("seen.txt");
    let label = format!("local.pr-watch-test.e2e{}", std::process::id());
    let id: SessionId = "e2e-1".parse().unwrap();
    let command = format!("echo \"$MADE_UP_SECRET $PWD\" > {}; sleep 2", out.display());
    let args = vec![
        "e2e-1".to_string(),
        "--state-dir".to_string(),
        state.display().to_string(),
        "--job".to_string(),
        "t".to_string(),
        "--ticket".to_string(),
        String::new(),
        "--pr".to_string(),
        String::new(),
        "--".to_string(),
        "/bin/sh".to_string(),
        "-c".to_string(),
        command,
    ];
    let env = vec![
        ("PATH".to_string(), "/usr/bin:/bin".to_string()),
        ("MADE_UP_SECRET".to_string(), "made-up-value".to_string()),
    ];
    let spec = Spec {
        label: &label,
        program: &host,
        args: &args,
        dir: &dir,
        env: &env,
    };

    let outcome = Launchd::new(&RealLaunchctl, dir.join("launchd")).start(
        &spec,
        Duration::from_secs(20),
        || Client::new(&state).info(&id).is_ok(),
    );

    assert_eq!(outcome, Outcome::Started);
    assert!(!dir.join("launchd").join(format!("{label}.plist")).exists());
    assert!(!dir.join("launchd").join(format!("{label}.env")).exists());
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(20) && RealLaunchctl.state(&label) != JobState::Gone
    {
        std::thread::sleep(Duration::from_millis(200));
    }
    let gone = RealLaunchctl.state(&label);
    RealLaunchctl.bootout(&label);
    let seen = std::fs::read_to_string(&out).unwrap_or_default();
    assert_eq!(gone, JobState::Gone, "the job stays in launchd");
    assert!(seen.contains("made-up-value"), "{seen:?}");
    assert!(
        seen.contains(&dir.file_name().unwrap().to_string_lossy().to_string()),
        "{seen:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_write_that_fails_halfway_leaves_no_environment_file() {
    let dir = folder("halfway");
    std::fs::create_dir_all(dir.join("local.test.nine.plist")).unwrap();
    let fake = Fake::new(&dir, vec![]);

    let outcome = start(&fake, "local.test.nine", Duration::from_secs(5), || false);

    assert!(matches!(outcome, Outcome::Refused(_)), "{outcome:?}");
    assert!(!dir.join("local.test.nine.env").exists());
    assert!(fake.seen().is_empty(), "nothing was handed to launchd");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn files_an_app_that_ended_midway_left_are_removed_at_the_next_start_and_a_fresh_one_stays() {
    let dir = folder("sweep");
    let old = std::time::SystemTime::now() - Duration::from_secs(600);
    for name in ["a.env", "a.plist", "b.env"] {
        let file = std::fs::File::create(dir.join(name)).unwrap();
        file.set_modified(old).unwrap();
    }
    std::fs::write(dir.join("fresh.env"), "[]").unwrap();
    std::fs::write(dir.join("notes.txt"), "keep").unwrap();
    let fake = Fake::new(&dir, vec![]);

    let removed = Launchd::new(&fake, dir.clone()).sweep(Duration::from_secs(120));

    assert_eq!(removed, 3);
    let mut left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    left.sort();
    assert_eq!(left, ["fresh.env", "notes.txt"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn domain_formats_gui_target_with_current_user_id() {
    use std::os::unix::fs::MetadataExt;

    let dir = folder("domain");
    let uid = std::fs::metadata(&dir).unwrap().uid();
    assert_eq!(RealLaunchctl::domain(), format!("gui/{uid}"));
    let _ = std::fs::remove_dir_all(dir);
}

fn has_unsafe_token(line: &str) -> bool {
    let mut rest = line;
    while let Some(pos) = rest.find("unsafe") {
        let before_ok = pos == 0
            || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && rest.as_bytes()[pos - 1] != b'_';
        let after = &rest[pos + "unsafe".len()..];
        let after_ok = after
            .as_bytes()
            .first()
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        if before_ok && after_ok {
            let trimmed_after = after.trim_start();
            if trimmed_after.starts_with('{')
                || trimmed_after.starts_with("fn ")
                || trimmed_after.starts_with("impl ")
                || trimmed_after.starts_with("trait ")
            {
                return true;
            }
        }
        rest = after;
    }
    false
}

#[test]
fn launchd_has_no_unsafe_code_and_forbids_unsafe_code() {
    let source = include_str!("../launchd.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "launchd.rs must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "launchd.rs must forbid unsafe_code"
    );
}
