use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug)]
struct FakeKiller {
    kills: Arc<AtomicUsize>,
}

impl ChildKiller for FakeKiller {
    fn kill(&mut self) -> std::io::Result<()> {
        self.kills.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn clone_killer(&self) -> Box<dyn ChildKiller + Send + Sync> {
        Box::new(self.clone())
    }
}

#[test]
fn stop_process_skips_killing_after_child_already_exited() {
    let signal = Arc::new((Mutex::new(true), Condvar::new()));
    let kills = Arc::new(AtomicUsize::new(0));
    let mut killer = FakeKiller {
        kills: Arc::clone(&kills),
    };
    let killed = LiveTab::stop_process(&signal, Some(999_999_999), None, &mut killer);
    assert!(!killed);
    assert_eq!(kills.load(Ordering::SeqCst), 0);
}

#[test]
fn stop_process_kills_running_child() {
    let signal = Arc::new((Mutex::new(false), Condvar::new()));
    let kills = Arc::new(AtomicUsize::new(0));
    let mut killer = FakeKiller {
        kills: Arc::clone(&kills),
    };
    let killed = LiveTab::stop_process(&signal, None, None, &mut killer);
    assert!(killed);
    assert_eq!(kills.load(Ordering::SeqCst), 1);
}

#[cfg(windows)]
#[test]
fn close_stops_a_program_and_its_child_process() {
    let root = prw_types::fresh_dir("prw-localpty-tree");
    let pid_file = root.join("grandchild.pid");
    let exe = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let args = [
        "--exact",
        "session::host::tests::host_spawns_sleeping_child",
        "--ignored",
        "--nocapture",
    ]
    .map(String::from);
    let carried = [(
        "PRW_TEST_GRANDCHILD_PID".to_string(),
        pid_file.to_string_lossy().into_owned(),
    )];
    let cmd = crate::session::ptycommand::PtyCommand::build(&exe, &args, &carried, true);
    let pty = LocalPty::new();
    let id = pty
        .spawn_command(cmd, LocalSize::new(80, 24), Arc::new(|| {}))
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(20);
    while std::fs::read_to_string(&pid_file).map_or(true, |s| s.trim().is_empty())
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(25));
    }
    let screen = || {
        pty.snapshot(id)
            .map(|shot| (shot.exited, shot.screen.plain_lines()))
    };
    let grandchild_pid: u32 = std::fs::read_to_string(&pid_file)
        .unwrap_or_else(|why| panic!("grandchild pid should be written: {why}; {:?}", screen()))
        .trim()
        .parse()
        .unwrap();
    assert!(
        prw_types::computer::Computer::alive(grandchild_pid),
        "grandchild must be alive before close"
    );

    pty.close(id);
    let dead_by = Instant::now() + Duration::from_secs(5);
    while prw_types::computer::Computer::alive(grandchild_pid) && Instant::now() < dead_by {
        std::thread::sleep(Duration::from_millis(25));
    }
    let still_alive = prw_types::computer::Computer::alive(grandchild_pid);
    if still_alive {
        let mut kill = std::process::Command::new("taskkill");
        kill.args(["/F", "/PID", &grandchild_pid.to_string()]);
        let _ = prw_core::process::run_raw(kill, "kill", Duration::from_secs(10));
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        !still_alive,
        "grandchild process should be stopped on close"
    );
}

#[cfg(unix)]
#[test]
fn the_shell_reaches_the_copy_it_belongs_to_and_names_its_folder_only_when_it_must() {
    std::env::set_var("HOME", "/home/me");
    std::env::remove_var("PR_WATCH_CONFIG");
    let named = |app: Option<&str>, folder: &str| {
        match app {
            Some(app) => std::env::set_var(StateDir::VARIABLE, app),
            None => std::env::remove_var(StateDir::VARIABLE),
        }
        shell_command(Path::new("/"), &StateDir::new(folder))
            .get_env(StateDir::VARIABLE)
            .map(std::ffi::OsStr::to_os_string)
    };

    assert_eq!(named(None, "/work/flag"), Some("/work/flag".into()));
    assert_eq!(
        named(Some("/work/named"), "/work/named"),
        Some("/work/named".into())
    );
    assert_eq!(named(None, "/home/me/.pr-watch"), None);
    assert_eq!(
        named(Some("/home/me/.pr-watch"), "/home/me/.pr-watch"),
        None
    );

    std::env::set_var("PR_WATCH_CONFIG", "/work/second/config.json");
    assert_eq!(named(None, "/work/second"), None);
}
