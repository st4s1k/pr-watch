mod app_root {
    use crate::common;

    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    #[test]
    fn a_check_on_an_empty_state_folder_does_nothing() {
        let s = Sandbox::new(PRW);
        std::fs::remove_file(s.state().join("config.json")).unwrap();

        let run = s.prw_at("2026-05-04 10:00", &["check", "--once", "--json"]);

        assert_eq!(run.code, 0, "{}", run.err);
        let report = run.json();
        assert_eq!(report["repos"], 0);
        assert_eq!(report["calls"], 0);
        assert_eq!(report["prs"], json!([]));
        assert_eq!(report["failed"], json!([]));
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let moves: i64 = db
            .rx()
            .query_row("SELECT count(*) FROM moves", [], |row| row.get(0))
            .unwrap();
        assert_eq!(moves, 0, "a check with no repo moves nothing");
    }
}

#[cfg(unix)]
mod fakes_build {
    use std::env;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use testkit::build_fakes;
    use testkit::Sandbox;

    use crate::common::PRW;

    #[test]
    fn nextest_has_built_the_fakes_already_so_no_test_runs_cargo() {
        let folder = env::temp_dir().join(format!("prw-fakes-build-{}", std::process::id()));
        let target = folder.join("debug");
        fs::create_dir_all(&target).expect("a folder");
        let mark = folder.join("ran");
        let cargo: PathBuf = folder.join("cargo");
        fs::write(&cargo, format!("#!/bin/sh\ntouch '{}'\n", mark.display())).expect("a cargo");
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).expect("executable");
        let manifest = PathBuf::from("Cargo.toml");
        assert!(!build_fakes(&cargo, &manifest, &target, true));
        assert!(!mark.exists(), "cargo ran under nextest");
        assert!(build_fakes(&cargo, &manifest, &target, false));
        assert!(mark.exists(), "cargo did not run for a plain cargo test");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_sandboxs_fake_is_a_symlink_to_the_built_program() {
        let s = Sandbox::new(PRW);
        #[cfg(unix)]
        {
            let claude = s.bin().join("claude");
            let kind = fs::symlink_metadata(&claude)
                .expect("a fake claude")
                .file_type();
            assert!(kind.is_symlink(), "the fake claude is not a symlink");
            assert_eq!(fs::read_link(&claude).expect("a link"), s.fake("fake-tty"));
        }
        #[cfg(not(unix))]
        {
            let claude = s
                .bin()
                .join(format!("claude{}", std::env::consts::EXE_SUFFIX));
            assert!(claude.is_file(), "the fake claude is missing");
        }
    }
}

mod nothing_real {
    use crate::common::server::Server;
    use crate::common::PRW;

    #[cfg(unix)]
    use std::process::{Command, Stdio};
    #[cfg(unix)]
    use std::time::{Duration, Instant};

    use testkit::Sandbox;

    #[test]
    fn an_open_goes_to_the_sandboxs_open_log_not_to_finder() {
        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        let said = server.press_reveal(prw_answers::errors::Reveal::Logs);
        assert_eq!(said.code, 200, "{}", said.body);
        let calls = s.open_calls();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0]["what"], "open");
    }

    #[test]
    fn the_only_claude_a_sandbox_finds_is_the_fake_one() {
        let s = Sandbox::new(PRW);
        assert!(s
            .bin()
            .join(format!("claude{}", std::env::consts::EXE_SUFFIX))
            .is_file());
        let command = s.command(std::path::Path::new(PRW));
        let places = command
            .get_envs()
            .find(|(name, _)| *name == "PRW_PLACES")
            .and_then(|(_, value)| value)
            .expect("PRW_PLACES is set");
        assert!(
            std::path::Path::new(places).starts_with(s.root()),
            "{places:?}"
        );
    }

    #[test]
    fn the_only_agy_a_sandbox_finds_is_the_fake_one() {
        let s = Sandbox::new(PRW);
        assert!(s
            .bin()
            .join(format!("agy{}", std::env::consts::EXE_SUFFIX))
            .is_file());
        let command = s.command(std::path::Path::new(PRW));
        let places = command
            .get_envs()
            .find(|(name, _)| *name == "PRW_PLACES")
            .and_then(|(_, value)| value)
            .expect("PRW_PLACES is set");
        assert!(
            std::path::Path::new(places).starts_with(s.root()),
            "{places:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_session_host_a_test_left_ends_with_its_sandbox() {
        let pid = {
            let s = Sandbox::new(PRW);
            let tty = s.fake("fake-tty");
            let started = s.prw(&["host", "t1", "--", tty.to_str().unwrap()]);
            assert_eq!(started.code, 0, "{}", started.err);
            let listed = s.prw(&["sessions", "--json"]).json();
            listed["sessions"][0]["pid"].as_u64().expect("a pid")
        };
        let ends = Instant::now() + Duration::from_secs(10);
        while alive(pid) && Instant::now() < ends {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!alive(pid), "pr-watch-session {pid} outlived its test");
    }

    #[cfg(unix)]
    #[test]
    fn a_session_host_runs_in_its_sandboxs_folder() {
        let s = Sandbox::new(PRW);
        let tty = s.fake("fake-tty");
        let started = s.prw(&["host", "t1", "--", tty.to_str().unwrap()]);
        assert_eq!(started.code, 0, "{}", started.err);
        let listed = s.prw(&["sessions", "--json"]).json();
        let pid = listed["sessions"][0]["pid"].as_u64().expect("a pid");
        let cwd = Command::new("lsof")
            .args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
            .output()
            .expect("lsof runs");
        let text = String::from_utf8_lossy(&cwd.stdout);
        let folder = text.lines().find_map(|line| line.strip_prefix('n'));
        let root =
            prw_types::hostpath::HostPath::canonical(s.root()).expect("the sandbox's folder");
        assert_eq!(folder, Some(root.to_str().unwrap()), "{text}");
    }

    #[cfg(unix)]
    struct Starts {
        program: std::path::PathBuf,
        log: std::path::PathBuf,
    }

    #[cfg(unix)]
    impl Starts {
        fn new(name: &str) -> Starts {
            use std::os::unix::fs::PermissionsExt;
            let id = format!("{name}-{}", std::process::id());
            let folder = std::path::Path::new(PRW)
                .parent()
                .expect("the built folder");
            let program = folder.join(format!("drop-probe-{id}"));
            let log = std::env::temp_dir().join(format!("drop-probe-{id}.log"));
            let _ = std::fs::remove_file(&log);
            let script = format!(
                "#!/bin/sh\necho \"$*\" >> '{}'\necho '{{\"sessions\": []}}'\n",
                log.display()
            );
            std::fs::write(&program, script).expect("the probe program");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
                .expect("the probe runs");
            Starts { program, log }
        }

        fn sandbox(&self) -> Sandbox {
            Sandbox::new(self.program.to_str().expect("a plain path"))
        }

        fn seen(&self) -> Vec<String> {
            std::fs::read_to_string(&self.log)
                .unwrap_or_default()
                .lines()
                .map(String::from)
                .collect()
        }
    }

    #[cfg(unix)]
    impl Drop for Starts {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.program);
            let _ = std::fs::remove_file(&self.log);
        }
    }

    #[cfg(unix)]
    fn plant_host_file(s: &Sandbox) {
        let folder = s.state().join("sessions");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("t1.sock"), "").unwrap();
    }

    #[cfg(unix)]
    fn world(s: Sandbox) -> crate::common::World {
        crate::common::World {
            s,
            now: std::cell::RefCell::new(String::new()),
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_sandbox_without_a_session_starts_no_program_at_its_end() {
        let starts = Starts::new("sandbox-none");
        drop(starts.sandbox());
        assert_eq!(starts.seen(), Vec::<String>::new());
    }

    #[cfg(unix)]
    #[test]
    fn a_world_without_a_session_starts_no_program_at_its_end() {
        let starts = Starts::new("world-none");
        drop(world(starts.sandbox()));
        assert_eq!(starts.seen(), Vec::<String>::new());
    }

    #[cfg(unix)]
    #[test]
    fn a_sandbox_with_a_session_host_file_lists_its_sessions_at_its_end() {
        let starts = Starts::new("sandbox-host");
        let s = starts.sandbox();
        plant_host_file(&s);
        drop(s);
        assert_eq!(starts.seen(), ["sessions --json"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_world_with_a_session_host_file_lists_its_sessions_at_its_end() {
        let starts = Starts::new("world-host");
        let s = starts.sandbox();
        plant_host_file(&s);
        drop(world(s));
        assert_eq!(starts.seen(), ["sessions --json", "sessions --json"]);
    }

    #[cfg(unix)]
    fn alive(pid: u64) -> bool {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

mod run_leftovers {
    use crate::common::session_id;
    use crate::common::{wait, World, CONFIG, PRW};
    use prw_core::session::Kind;
    use prw_processes::Process;
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::Duration;
    use testkit::{sweep, Running, Sandbox};

    const FILE: &str = "PRW_LEFTOVERS_FILE";

    fn dead_pid() -> u32 {
        let mut child = Command::new(PRW).arg("version").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        pid
    }

    fn temp_with(s: &Sandbox, name: impl Fn(u32) -> String) -> (PathBuf, PathBuf, PathBuf) {
        let temp = s.root().join("temp");
        let (dead, live) = (
            temp.join(name(dead_pid())),
            temp.join(name(std::process::id())),
        );
        for folder in [&dead, &live] {
            fs::create_dir_all(folder.join("state")).unwrap();
        }
        (temp, dead, live)
    }

    fn listed(pid: u32) -> bool {
        Running::read().is_some_and(|all| all.has(pid))
    }

    fn children(of: u32) -> Vec<Process> {
        let all = Running::read().expect("the process list");
        all.0.into_iter().filter(|one| one.ppid == of).collect()
    }

    #[test]
    fn an_alone_prw_folder_goes_with_its_sandbox() {
        let s = Sandbox::alone(PRW);
        let root = s.root().to_path_buf();
        assert!(root
            .join("alone")
            .join(format!("ticket-workflow{}", env::consts::EXE_SUFFIX))
            .is_file());
        assert_eq!(s.prw(&["version"]).code, 0);
        drop(s);
        assert!(!root.exists(), "the sandbox and its alone folder are gone");
        let old = env::temp_dir().join(format!("prw-alone-{}", std::process::id()));
        assert!(!old.exists(), "no folder of its own in the temp folder");
    }

    #[test]
    fn an_alone_folder_of_a_dead_process_is_swept_and_a_live_one_stays() {
        let s = Sandbox::new(PRW);
        let (temp, dead, live) = temp_with(&s, |pid| format!("prw-alone-{pid}"));
        let swept = sweep(&temp, Running::read);
        assert_eq!(swept, vec![dead.clone()], "only the dead owner's folder");
        assert!(!dead.exists(), "the dead owner's folder is gone");
        assert!(live.exists(), "the live owner's folder stays");
    }

    #[test]
    fn a_sandbox_folder_of_a_dead_process_is_swept_and_a_live_one_stays() {
        let s = Sandbox::new(PRW);
        let (temp, dead, live) = temp_with(&s, |pid| format!("prw-sandbox-{pid}-3"));
        let other = temp.join(format!("prw-sandbox-{}-notes", dead_pid()));
        fs::create_dir_all(&other).unwrap();
        let swept = sweep(&temp, Running::read);
        assert_eq!(swept, vec![dead.clone()], "only the dead owner's folder");
        assert!(!dead.exists(), "the dead owner's folder is gone");
        assert!(live.exists(), "the live owner's folder stays");
        assert!(other.exists(), "a name with no number stays");
    }

    #[test]
    fn a_run_home_of_a_dead_run_is_swept_and_a_live_one_stays() {
        let s = Sandbox::new(PRW);
        let (temp, dead, live) = temp_with(&s, |pid| format!("{}{pid}", testkit::RunHome::PREFIX));
        let swept = sweep(&temp, Running::read);
        assert_eq!(swept, vec![dead.clone()], "only the dead run's home");
        assert!(live.exists(), "the live run's home stays");
    }

    #[test]
    fn an_owner_check_that_fails_keeps_the_folder() {
        let s = Sandbox::new(PRW);
        let (temp, dead, live) = temp_with(&s, |pid| format!("prw-sandbox-{pid}-0"));
        assert_eq!(sweep(&temp, || None), Vec::<std::path::PathBuf>::new());
        assert!(dead.exists() && live.exists(), "nothing is removed");
    }

    #[test]
    fn a_killed_test_process_leaves_no_session() {
        let s = Sandbox::new(PRW);
        let file = s.root().join("waiting.txt");
        let own = OwnTemp::new();
        let temp = own.0.clone();
        let mut child = Command::new(env::current_exe().unwrap())
            .args([
                "whole_app::run_leftovers::a_world_that_waits",
                "--exact",
                "--ignored",
                "--nocapture",
            ])
            .env(FILE, &file)
            .envs(testkit::Place::temp_env(temp.to_str().unwrap()))
            .spawn()
            .unwrap();
        let ends = std::time::Instant::now() + Duration::from_secs(180);
        while !file.exists() && std::time::Instant::now() < ends {
            std::thread::sleep(Duration::from_millis(50));
        }
        let told = fs::read_to_string(&file).unwrap_or_default();
        child.kill().unwrap();
        child.wait().unwrap();
        let mut lines = told.lines();
        let root = PathBuf::from(lines.next().expect("the child's sandbox folder"));
        let host: u32 = lines.next().expect("the host's pid").parse().unwrap();
        assert!(root.starts_with(&temp), "{root:?}");

        assert!(root.exists() && listed(host), "the host outlives its test");
        let programs = children(host);
        assert!(!programs.is_empty(), "the host runs a program");

        sweep(&temp, || None);
        assert!(root.exists() && listed(host), "an unknown owner is kept");

        sweep(&temp, Running::read);
        assert!(!root.exists(), "the dead owner's sandbox is gone");
        let ended = wait_30s(|| !listed(host) && programs.iter().all(|one| !listed(one.pid)));
        assert!(ended, "the host and its program have ended");
    }

    struct OwnTemp(PathBuf);

    impl OwnTemp {
        fn new() -> OwnTemp {
            let short = if cfg!(windows) {
                env::temp_dir()
            } else {
                PathBuf::from("/tmp")
            };
            let folder = short.join(format!("prw-leftovers-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            OwnTemp(folder)
        }
    }

    impl Drop for OwnTemp {
        fn drop(&mut self) {
            sweep(&self.0, Running::read);
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn wait_30s(mut done: impl FnMut() -> bool) -> bool {
        let ends = std::time::Instant::now() + Duration::from_secs(30);
        while std::time::Instant::now() < ends {
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    #[test]
    #[ignore = "the child of a_killed_test_process_leaves_no_session"]
    fn a_world_that_waits() {
        let Some(file) = env::var_os(FILE) else {
            return;
        };
        let w = World::new(CONFIG);
        let folder = w.folder("orders-121");
        w.start(
            "fix121",
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                "121",
                "--ticket",
                "PRJ-1",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        w.launched("fix121");
        let host = w
            .session(session_id(Kind::Fix, "PRJ-1", "orders", "121"))
            .expect("a host")["pid"]
            .as_u64()
            .unwrap();
        let whole = Path::new(&file).with_extension("part");
        fs::write(&whole, format!("{}\n{host}\n", w.s.root().display())).unwrap();
        fs::rename(&whole, &file).unwrap();
        assert!(!wait(|| false), "killed long before");
    }
}

mod server_ends {
    use crate::common;

    use common::server::Server;
    use common::PRW;
    use prw_store::applock::AppLock;
    use prw_types::statedir::StateDir;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use testkit::Sandbox;

    #[test]
    fn a_server_is_gone_when_its_test_ends() {
        let s = Sandbox::new(PRW);
        let state = StateDir::new(s.state());
        let server = Server::start(&s, &[]);
        assert!(server.is_running() && AppLock::is_running(&state).unwrap());
        drop(server);
        assert!(
            !AppLock::is_running(&state).unwrap(),
            "the server of a passing test still runs"
        );
    }

    #[test]
    fn a_server_is_gone_when_its_test_panics() {
        let s = Sandbox::new(PRW);
        let state = StateDir::new(s.state());
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let server = Server::start(&s, &[]);
            assert!(server.is_running() && AppLock::is_running(&state).unwrap());
            panic!("a failed test");
        }));
        assert!(
            !AppLock::is_running(&state).unwrap(),
            "the server of a failed test still runs"
        );
    }
}

mod table_senders {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;
    use std::path::{Path, PathBuf};

    use prw_core::state::{Event, State};
    use prw_core::table::{TableDef, Who};
    use prw_pr::event::PrEvent;
    use prw_pr::item::ItemEvent;
    use prw_pr::pr::Pr;
    use prw_store::registry::Registry;
    use prw_tickets::event::StepEvent;
    use prw_tickets::question::QuestionEvent;
    use prw_tickets::CommentEvent;

    const TABLES: [&str; 5] = ["pr", "item", "step", "question", "comment"];

    const ENTERS: [&str; 4] = [".enter(", ".fall_behind(", ".fix_again(", ".start_review("];

    const KEPT: &[(&str, &str, &str)] = &[
    (
        "pr",
        "new_head",
        "three picks (from Behind main, Check failing, Pushing) lose the lookup to the row before them in the same from and to (`rebased`, `fixed`, `pushed`)",
    ),
    (
        "pr",
        "push_held",
        "Pushing to Staged loses the lookup to `newer_fix`, the row before it in the same from and to",
    ),
    (
        "step",
        "changes",
        "Plan ready to Planning by a session: no code sends it; it only looked sent while door.rs, which quotes the word \"changes\" for its fold, counted as a sender file",
    ),
];

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                rust_files(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }

    fn typed() -> Vec<(String, &'static str, &'static str)> {
        fn of<E: Event>(
            table: &'static str,
            name: &str,
        ) -> Vec<(String, &'static str, &'static str)> {
            E::ALL
                .iter()
                .map(|event| (format!("{name}::{event:?}"), table, event.word()))
                .collect()
        }
        let mut events = [
            of::<PrEvent>("pr", "PrEvent"),
            of::<StepEvent>("step", "StepEvent"),
            of::<ItemEvent>("item", "ItemEvent"),
            of::<QuestionEvent>("question", "QuestionEvent"),
            of::<CommentEvent>("comment", "CommentEvent"),
        ]
        .concat();
        events.sort_by_key(|(name, ..)| std::cmp::Reverse(name.len()));
        events
    }

    fn source_of(path: &Path) -> String {
        let text = fs::read_to_string(path).unwrap();
        let text = text.split("#[cfg(test)]").next().unwrap_or_default();
        let mut code = String::new();
        for line in text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
        {
            code.push_str(line);
            code.push('\n');
        }
        code
    }

    fn code_of(path: &Path) -> String {
        let mut code = source_of(path);
        for (name, _, word) in typed() {
            code = code.replace(&name, &format!("\"{word}\""));
        }
        code
    }

    fn senders() -> Vec<(String, String)> {
        let mut files = Vec::new();
        rust_files(&root(), &mut files);
        files.sort();
        files
            .iter()
            .filter(|path| path.components().any(|part| part.as_os_str() == "src"))
            .filter(|path| path.components().all(|part| part.as_os_str() != "tests"))
            .map(|path| (path.strip_prefix(root()).unwrap(), code_of(path)))
            .filter(|(_, code)| {
                !code.contains("pub fn table() -> TableDef")
                    && [
                        "call.send(",
                        ".press(",
                        "move_as(",
                        ".advance(",
                        "Change::Move(",
                        "Change::MoveSession(",
                        "Option<(StepEvent, String)>",
                    ]
                    .iter()
                    .chain(ENTERS.iter())
                    .any(|call| code.contains(call))
            })
            .map(|(path, code)| (path.to_string_lossy().replace('\\', "/"), code))
            .collect()
    }

    fn quoted(text: &str) -> Vec<&str> {
        text.split('"').skip(1).step_by(2).collect()
    }

    fn named(files: &[(String, String)]) -> Vec<(&'static str, String, String)> {
        let by_function = [
            (".advance(conn, reg, ", "step"),
            (".move_as(conn, reg, ", "step"),
            (".move_as(ctx.conn, ctx.reg, ", "step"),
            (".press(conn, reg, ", "step"),
            ("self.machine.advance(", "step"),
        ];
        let typed = typed();
        let by_tbl = [
            ("PR", "pr"),
            ("ITEM", "item"),
            ("Item::TABLE", "item"),
            ("TABLE", "step"),
            ("\"step\"", "step"),
            ("\"question\"", "question"),
            ("\"comment\"", "comment"),
        ];
        let mut sites = Vec::new();
        for (file, code) in files {
            let flat: String = code.chars().filter(|c| !c.is_whitespace()).collect();
            for (call, table) in by_function {
                let call: String = call.chars().filter(|c| !c.is_whitespace()).collect();
                for part in flat.split(call.as_str()).skip(1) {
                    let tuple = part.split(')').next().unwrap_or_default();
                    if let Some(word) = quoted(tuple).first() {
                        sites.push((table, word.to_string(), file.clone()));
                    }
                }
            }
            let source: String = source_of(&root().join(file))
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            for part in source.split(".advance(").skip(1) {
                let args = part.split(')').next().unwrap_or_default();
                let event = typed.iter().find(|(name, ..)| args.contains(name.as_str()));
                if let Some((_, table, word)) = event {
                    sites.push((table, word.to_string(), file.clone()));
                }
            }
            for marker in ["Call {", "Move {"] {
                for part in code.split(marker).skip(1) {
                    let block = part.split('}').next().unwrap_or_default();
                    let field = |name: &str| {
                        block
                            .split(name)
                            .nth(1)
                            .map(|rest| rest.split(',').next().unwrap_or_default().trim())
                    };
                    let table = field("tbl:").and_then(|tbl| {
                        by_tbl
                            .iter()
                            .find(|(name, _)| *name == tbl)
                            .map(|(_, table)| *table)
                    });
                    let word = field("event:").and_then(|event| quoted(event).first().copied());
                    if let (Some(table), Some(word)) = (table, word) {
                        sites.push((table, word.to_string(), file.clone()));
                    }
                }
            }
        }
        sites
    }

    fn entered_as(files: &[(String, String)]) -> Vec<Who<'static>> {
        [
            (Who::You, "Who::You"),
            (Who::App, "Who::App"),
            (Who::Check, "Who::Check"),
            (Who::ANY_SESSION, "Who::Session("),
        ]
        .into_iter()
        .filter(|(_, name)| {
            files.iter().any(|(_, code)| {
                ENTERS.iter().any(|call| code.contains(call)) && code.contains(name)
            })
        })
        .map(|(who, _)| who)
        .collect()
    }

    fn picked_by_lookup(
        table: &TableDef,
        (from, event, to): (&str, &str, &str),
        by: &[Who],
        sent_as: &[Who],
    ) -> bool {
        let Some(entering) = Pr::parse(to).map(PrEvent::entering) else {
            return false;
        };
        by.iter().filter(|who| sent_as.contains(who)).any(|&who| {
            PrEvent::between(table, from, to, who)
                .unwrap_or(entering)
                .as_str()
                == event
        })
    }

    fn registry() -> Registry {
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_tickets::register(&mut registry);
        registry
    }

    fn found() -> BTreeSet<(String, String, String)> {
        let registry = registry();
        let files = senders();
        let sent_as = entered_as(&files);
        let mut found = BTreeSet::new();
        for name in TABLES {
            let table = registry.table(name).unwrap();
            for row in &table.rows {
                let by_lookup = name == "pr"
                    && row.from.is_some_and(|from| {
                        picked_by_lookup(table, (from, row.event, row.to), row.by, &sent_as)
                    });
                let word = format!("\"{}\"", row.event);
                let by_name = files.iter().any(|(_, code)| code.contains(&word));
                if !by_lookup && !by_name {
                    let from = row
                        .from
                        .map_or("first".into(), |from| format!("from {from}"));
                    found.insert((
                        name.to_string(),
                        row.event.to_string(),
                        format!("no sender ({from})"),
                    ));
                }
            }
        }
        for (name, word, file) in named(&files) {
            let table = registry.table(name).unwrap();
            if !table.rows.iter().any(|row| row.event == word) {
                found.insert((name.to_string(), word, format!("no row, sent in {file}")));
            }
        }
        found
    }

    #[test]
    fn every_row_has_a_sender_and_every_sender_has_a_row() {
        let found = found();
        let kept: BTreeMap<(String, String), &str> = KEPT
            .iter()
            .map(|(table, word, why)| ((table.to_string(), word.to_string()), *why))
            .collect();
        let new: Vec<String> = found
            .iter()
            .filter(|(table, word, _)| !kept.contains_key(&(table.clone(), word.clone())))
            .map(|(table, word, what)| format!("{table} · {word} · {what}"))
            .collect();
        assert!(
            new.is_empty(),
            "rows and senders that do not meet (fix them, or list them in KEPT with a reason):\n{}",
            new.join("\n")
        );
        let stale: Vec<String> = kept
            .keys()
            .filter(|(table, word)| !found.iter().any(|(t, w, _)| t == table && w == word))
            .map(|(table, word)| format!("{table} · {word}"))
            .collect();
        assert!(
            stale.is_empty(),
            "KEPT lists a word that now has a sender or a row (take it off):\n{}",
            stale.join("\n")
        );
    }

    #[test]
    fn the_rule_finds_the_senders_it_should() {
        let files = senders();
        let paths: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).collect();
        assert!(
            paths.iter().any(|p| p.ends_with("pr/src/pictures.rs")),
            "{paths:?}"
        );
        assert!(
            paths.iter().any(|p| p.ends_with("tickets/src/words.rs")),
            "{paths:?}"
        );
        assert!(
            !paths.iter().any(|p| p.ends_with("pr/src/pr.rs")),
            "a table file is no sender"
        );
        let sites = named(&files);
        assert!(sites.iter().any(|(t, w, _)| *t == "item" && w == "carried"));
        assert!(sites
            .iter()
            .any(|(t, w, _)| *t == "step" && w == "build_it"));
        assert!(sites.iter().any(|(t, w, _)| *t == "item" && w == "found"));
    }
}

mod table_walk {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use prw_core::table::{Limit, Mover, Owner, Row, StateDef, TableDef, Who};
    use prw_core::TableError;

    use prw_store::registry::Registry;
    use stateright::{Checker, Model, Property};

    const LOOPS: &[(&str, &str)] = &[];

    const ALLOWED: &[(&str, &str, &str)] = &[];

    struct Walk {
        moves: Vec<(Option<&'static str>, &'static str)>,
        start: Option<&'static str>,
        goal: Vec<&'static str>,
    }

    impl Model for Walk {
        type State = Option<&'static str>;
        type Action = &'static str;

        fn init_states(&self) -> Vec<Self::State> {
            vec![self.start]
        }

        fn actions(&self, state: &Self::State, actions: &mut Vec<Self::Action>) {
            actions.extend(
                self.moves
                    .iter()
                    .filter(|(from, _)| from == state)
                    .map(|(_, to)| *to),
            );
        }

        fn next_state(&self, _: &Self::State, to: Self::Action) -> Option<Self::State> {
            Some(Some(to))
        }

        fn properties(&self) -> Vec<Property<Self>> {
            vec![Property::always(
                "misses",
                |walk: &Walk, state: &Self::State| state.is_none_or(|id| !walk.goal.contains(&id)),
            )]
        }
    }

    impl Walk {
        fn of(table: &TableDef, start: Option<&'static str>, goal: Vec<&'static str>) -> Walk {
            Walk {
                moves: table.rows.iter().map(|row| (row.from, row.to)).collect(),
                start,
                goal,
            }
        }

        fn path(self) -> Option<Vec<&'static str>> {
            let found = self.checker().spawn_bfs().join().discovery("misses")?;
            Some(found.into_states().into_iter().flatten().collect())
        }
    }

    struct Finding {
        table: &'static str,
        state: &'static str,
        event: &'static str,
        line: String,
    }

    fn findings(table: &TableDef, loops: &[(&str, &str)]) -> Vec<Finding> {
        let looped = loops.iter().any(|(name, _)| *name == table.name);
        let goal: Vec<&'static str> = if looped {
            table
                .rows
                .iter()
                .filter(|row| row.from.is_none())
                .map(|row| row.to)
                .collect()
        } else {
            table
                .states
                .iter()
                .filter(|state| state.end)
                .map(|state| state.id)
                .collect()
        };
        let mut found = Vec::new();
        let mut say = |state, event, line: String| {
            found.push(Finding {
                table: table.name,
                state,
                event,
                line: format!("{}: {line}", table.name),
            });
        };
        if !looped && goal.is_empty() {
            say(
                "",
                "",
                "has no end state and is not in the loop list".into(),
            );
            return found;
        }
        let wanted = if looped {
            "no path back to a first state"
        } else {
            "no path to an end state"
        };
        for state in &table.states {
            let id = state.id;
            let Some(reach) = Walk::of(table, None, vec![id]).path() else {
                let froms: Vec<&str> = table
                    .rows
                    .iter()
                    .filter(|row| row.to == id)
                    .filter_map(|row| row.from)
                    .collect();
                let froms = froms.join(", ");
                say(
                    id,
                    "",
                    format!("{id} is not reached from a first row (led in only from {froms})"),
                );
                continue;
            };
            if !goal.contains(&id) && Walk::of(table, Some(id), goal.clone()).path().is_none() {
                say(id, "", format!("{id} has {wanted}: {}", reach.join(" > ")));
            }
        }
        for (at, a) in table.rows.iter().enumerate() {
            for b in &table.rows[at + 1..] {
                if (a.from, a.event) != (b.from, b.event) || a.to == b.to {
                    continue;
                }
                if let Some(who) = a.by.iter().find(|who| who.is_among(b.by)) {
                    let from = a.from.unwrap_or("first");
                    say(
                        from,
                        a.event,
                        format!(
                            "{from} + {} by {} clash: {} and {}",
                            a.event,
                            who.word(),
                            a.to,
                            b.to
                        ),
                    );
                }
            }
        }
        found
    }

    fn unmovable(table: &TableDef) -> Vec<String> {
        table
            .states
            .iter()
            .filter(|state| !state.end)
            .filter_map(|state| {
                let (who, needed): (&[Who], &str) = match state.mover {
                    Mover::You { .. } => (&[Who::You], "you"),
                    Mover::Session { .. } | Mover::Itself { .. } => {
                        (&[Who::ANY_SESSION], "a session")
                    }
                    Mover::Timer { .. }
                    | Mover::Check {
                        owner:
                            Owner::App
                            | Owner::You
                            | Owner::Session(_)
                            | Owner::Itself
                            | Owner::Nobody,
                        ..
                    } => (&[Who::App, Who::Check], "app or check"),
                    Mover::Check {
                        owner: Owner::Github | Owner::Teammates,
                        ..
                    } => (&[Who::Check], "check"),
                    Mover::End => {
                        return Some(format!("{}: {} has no mover", table.name, state.id));
                    }
                };
                let moved = table
                    .next_from(state.id)
                    .any(|row| row.by.iter().any(|by| by.is_among(who)));
                (!moved).then(|| {
                    format!(
                        "{}: {} is owned by {} but no row out of it is sent by {needed}",
                        table.name,
                        state.id,
                        state.owner.word()
                    )
                })
            })
            .collect()
    }

    fn registry() -> Registry {
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_tickets::register(&mut registry);
        prw_sessions::register(&mut registry);
        prw_reviews::register(&mut registry);
        registry
    }

    fn registered(source: &str) -> BTreeSet<&str> {
        source
            .split("prw_")
            .skip(1)
            .filter_map(|rest| rest.split_once("::register(").map(|(name, _)| name))
            .filter(|name| name.chars().all(|c| c.is_ascii_lowercase()))
            .collect()
    }

    fn state(id: &'static str, end: bool) -> StateDef {
        if end {
            StateDef::over(id, id)
        } else {
            StateDef::waits(
                id,
                id,
                Mover::Check {
                    owner: Owner::App,
                    fact: "tick",
                    limit: Limit::Remind,
                },
            )
        }
    }

    fn row(
        from: Option<&'static str>,
        event: &'static str,
        to: &'static str,
        by: &'static [Who<'static>],
    ) -> Row {
        Row {
            from,
            event,
            to,
            by,
            drawn: true,
        }
    }

    fn table(states: Vec<StateDef>, rows: Vec<Row>) -> TableDef {
        TableDef {
            name: "t",
            states,
            rows,
            ..TableDef::default()
        }
    }

    fn lines(table: &TableDef, loops: &[(&str, &str)]) -> Vec<String> {
        findings(table, loops)
            .into_iter()
            .map(|finding| finding.line)
            .collect()
    }

    #[test]
    fn an_unreached_state_is_named() {
        let by: &[Who] = &[Who::App];
        let made = table(
            vec![
                state("new", false),
                state("done", true),
                state("ghost", false),
                state("lost", false),
            ],
            vec![
                row(None, "open", "new", by),
                row(Some("new"), "close", "done", by),
                row(Some("ghost"), "go", "lost", by),
                row(Some("lost"), "back", "ghost", by),
            ],
        );

        let found = lines(&made, &[]);

        let wanted = "t: lost is not reached from a first row (led in only from ghost)";
        assert!(found.iter().any(|line| line == wanted), "{found:?}");
    }

    #[test]
    fn two_states_that_lead_only_to_each_other_have_no_path_to_an_end() {
        let by: &[Who] = &[Who::App];
        let made = table(
            vec![
                state("new", false),
                state("done", true),
                state("a", false),
                state("b", false),
            ],
            vec![
                row(None, "open", "new", by),
                row(Some("new"), "close", "done", by),
                row(Some("new"), "spin", "a", by),
                row(Some("a"), "go", "b", by),
                row(Some("b"), "go", "a", by),
            ],
        );

        assert_eq!(
            lines(&made, &[]),
            [
                "t: a has no path to an end state: new > a",
                "t: b has no path to an end state: new > a > b",
            ]
        );
    }

    #[test]
    fn two_rows_on_one_from_event_and_sender_clash() {
        let app: &[Who] = &[Who::App];
        let made = table(
            vec![
                state("new", false),
                state("done", true),
                state("gone", true),
                state("other", true),
            ],
            vec![
                row(None, "open", "new", app),
                row(Some("new"), "close", "done", app),
                row(Some("new"), "close", "gone", &[Who::App, Who::You]),
                row(Some("new"), "close", "other", &[Who::Check]),
            ],
        );

        assert_eq!(
            lines(&made, &[]),
            ["t: new + close by app clash: done and gone"]
        );
    }

    #[test]
    fn a_named_loop_passes_when_every_state_leads_back_to_a_first_state() {
        let by: &[Who] = &[Who::App];
        let made = table(
            vec![state("a", false), state("b", false)],
            vec![
                row(None, "open", "a", by),
                row(Some("a"), "go", "b", by),
                row(Some("b"), "go", "a", by),
            ],
        );

        assert_eq!(lines(&made, &[("t", "it turns")]), Vec::<String>::new());
        assert_eq!(
            lines(&made, &[]),
            ["t: has no end state and is not in the loop list"]
        );
    }

    #[test]
    fn a_state_its_owner_cannot_move_is_named() {
        let yours = || {
            StateDef::waits(
                "new",
                "new",
                Mover::You {
                    press: "close",
                    limit: Limit::Remind,
                },
            )
        };
        let made = |by: &'static [Who<'static>]| {
            table(
                vec![yours(), state("done", true)],
                vec![row(Some("new"), "close", "done", by)],
            )
        };

        assert_eq!(
            unmovable(&made(&[Who::App])),
            ["t: new is owned by you but no row out of it is sent by you"]
        );
        assert_eq!(unmovable(&made(&[Who::You])), Vec::<String>::new());
    }

    #[test]
    fn a_state_without_a_mover_is_named() {
        let broken = table(
            vec![
                StateDef {
                    mover: Mover::End,
                    ..state("new", false)
                },
                state("done", true),
            ],
            vec![
                row(None, "open", "new", &[Who::App]),
                row(Some("new"), "close", "done", &[Who::App]),
            ],
        );
        assert!(matches!(broken.check(), Err(TableError::NoMover { .. })));
        assert_eq!(unmovable(&broken), ["t: new has no mover"]);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../features");
        for rel in ["pr/src/pr.rs", "tickets/src/step.rs"] {
            let text = fs::read_to_string(root.join(rel)).unwrap();
            assert!(
                !text.contains("_ =>"),
                "{rel} uses a wildcard arm in its state match"
            );
        }
    }

    #[test]
    fn every_state_has_an_owner_who_can_move_it() {
        let found: Vec<String> = registry().tables().iter().flat_map(unmovable).collect();

        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    #[test]
    fn tables_have_no_stuck_state_and_no_clash() {
        let app = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../features/backend/src/checker.rs"),
        );
        let here = include_str!("whole_app.rs");
        let walked = here
            .split_once("mod table_walk {")
            .and_then(|(_, block)| block.split_once("fn registered("))
            .map(|(block, _)| block)
            .unwrap_or_default();
        assert_eq!(registered(&app.unwrap()), registered(walked));
        let registry = registry();
        let found: Vec<Finding> = registry
            .tables()
            .iter()
            .flat_map(|table| findings(table, LOOPS))
            .collect();
        let allowed =
            |finding: &Finding| ALLOWED.contains(&(finding.table, finding.state, finding.event));

        let new: Vec<&str> = found
            .iter()
            .filter(|finding| !allowed(finding))
            .map(|finding| finding.line.as_str())
            .collect();
        assert!(new.is_empty(), "{}", new.join("\n"));
        let stale: Vec<_> = ALLOWED
            .iter()
            .filter(|&&entry| !found.iter().any(|f| (f.table, f.state, f.event) == entry))
            .collect();
        assert!(
            stale.is_empty(),
            "ALLOWED has an entry with no finding, remove it (the ratchet only goes down): {stale:?}"
        );
        let ended: Vec<&str> = LOOPS
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| {
                registry
                    .table(name)
                    .is_none_or(|table| table.states.iter().any(|state| state.end))
            })
            .collect();
        assert!(ended.is_empty(), "no loop, take off LOOPS: {ended:?}");
    }
}

#[cfg(unix)]
mod release_devboard_isolation {
    use std::process::Command;

    #[test]
    fn the_release_program_holds_no_devboard_symbol() {
        let nm = Command::new("nm")
            .args(["-u", env!("CARGO_BIN_EXE_ticket-workflow")])
            .output()
            .ok()
            .filter(|o| o.status.success());
        let all = Command::new("nm")
            .arg(env!("CARGO_BIN_EXE_ticket-workflow"))
            .output()
            .ok()
            .filter(|o| o.status.success());
        for listed in [nm, all].into_iter().flatten() {
            let text = String::from_utf8_lossy(&listed.stdout);
            let hits: Vec<&str> = text
                .lines()
                .filter(|line| line.contains("prw_dev"))
                .take(10)
                .collect();
            assert!(
                hits.is_empty(),
                "default prw binary contains prw_dev symbols: {hits:?}"
            );
        }
    }
}

mod safe_file_writes {
    use std::fs;
    use std::path::Path;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    use serde_json::Value;
    use testkit::Sandbox;

    use crate::common::PRW;

    #[test]
    fn killed_pr_watch_twenty_times_leaves_whole_config_healthy_db_and_no_temp() {
        let s = Sandbox::new(PRW);
        let lock_file = s.state().join("config.json.lock");
        for round in 0..20 {
            let word = if round % 2 == 0 {
                "auto-review-off"
            } else {
                "auto-review-on"
            };
            let _ = fs::remove_file(&lock_file);
            let mut child = s
                .command(Path::new(PRW))
                .args([word])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(30);
            while !lock_file.exists()
                && child.try_wait().unwrap().is_none()
                && Instant::now() < deadline
            {
                std::thread::yield_now();
            }
            let _ = child.kill();
            let _ = child.wait();

            let restart = s.prw(&["auto-review-on"]);
            assert_eq!(restart.code, 0, "round {round}: {}", restart.err);

            let raw = fs::read_to_string(s.state().join("config.json")).unwrap();
            let parsed: Value = serde_json::from_str(&raw)
                .unwrap_or_else(|why| panic!("round {round} config.json broken ({why}): {raw}"));
            assert!(parsed.is_object(), "round {round}: {parsed}");

            let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
            let check: String = db
                .rx()
                .query_row("PRAGMA quick_check", [], |row| row.get(0))
                .unwrap();
            assert_eq!(check, "ok", "round {round} db quick_check: {check}");

            let temps: Vec<String> = fs::read_dir(s.state())
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|name| name.contains(".tmp."))
                .collect();
            assert!(temps.is_empty(), "round {round} temps left: {temps:?}");
        }
    }
}
