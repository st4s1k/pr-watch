#[cfg(unix)]
mod unix {
    use rustix::io::Errno;
    use rustix::process::{kill_process_group, Pid, Signal};
    use std::env;
    use std::io::{self, Read, Write};
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};
    use wait_timeout::ChildExt;

    const DUMP_TIMEOUT: Duration = Duration::from_secs(25);
    const TERM_WAIT: Duration = Duration::from_secs(2);
    const POLL_STEP: Duration = Duration::from_millis(25);
    #[cfg(target_os = "linux")]
    const EXEC_ENV: &str = "PRW_STACK_ON_TERM_EXEC";

    struct TermSignal {
        seen: Arc<AtomicBool>,
    }

    impl TermSignal {
        fn install() -> io::Result<Self> {
            let seen = Arc::new(AtomicBool::new(false));
            signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&seen))?;
            Ok(Self { seen })
        }

        fn seen(&self) -> bool {
            self.seen.load(Ordering::SeqCst)
        }

        fn exit_code() -> i32 {
            128 + signal_hook::consts::SIGTERM
        }
    }

    fn install_term_handler() -> io::Result<TermSignal> {
        TermSignal::install()
    }

    fn spawn_drain(
        pipe: Option<impl Read + Send + 'static>,
        stream: &'static str,
    ) -> Option<thread::JoinHandle<Vec<u8>>> {
        pipe.map(|mut reader| {
            thread::spawn(move || {
                let mut buf = Vec::new();
                if let Err(why) = reader.read_to_end(&mut buf) {
                    eprintln!("stack-on-term: read {stream} failed: {why}");
                }
                buf
            })
        })
    }

    fn run_tool(program: &str, args: &[&str]) -> io::Result<Vec<u8>> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let out_handle = spawn_drain(child.stdout.take(), "stdout");
        let err_handle = spawn_drain(child.stderr.take(), "stderr");

        let deadline = Instant::now() + DUMP_TIMEOUT;
        let mut timed_out = false;
        loop {
            match child.try_wait() {
                Ok(Some(_)) | Err(_) => break,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        timed_out = true;
                        if let Err(why) = child.kill() {
                            if why.kind() != io::ErrorKind::InvalidInput {
                                eprintln!("stack-on-term: kill tool failed: {why}");
                            }
                        }
                        if let Err(why) = child.wait() {
                            eprintln!("stack-on-term: wait tool failed: {why}");
                        }
                        break;
                    }
                    thread::sleep(POLL_STEP);
                }
            }
        }

        let mut combined = Vec::new();
        if let Some(handle) = out_handle {
            if let Ok(bytes) = handle.join() {
                combined.extend_from_slice(&bytes);
            }
        }
        if let Some(handle) = err_handle {
            if let Ok(bytes) = handle.join() {
                if !bytes.is_empty() {
                    if !combined.is_empty() && !combined.ends_with(b"\n") {
                        combined.push(b'\n');
                    }
                    combined.extend_from_slice(&bytes);
                }
            }
        }
        if timed_out {
            combined.extend_from_slice(b"\nstack-on-term: stack tool timed out\n");
        }
        Ok(combined)
    }

    #[cfg(target_os = "macos")]
    fn capture_stacks(pid: i32) -> Vec<u8> {
        let pid_str = pid.to_string();
        match run_tool(
            "sample",
            &[&pid_str, "1", "1000", "-mayDie", "-file", "/dev/stdout"],
        ) {
            Ok(bytes) => bytes,
            Err(why) => format!("stack-on-term: sample failed: {why}\n").into_bytes(),
        }
    }

    #[cfg(target_os = "linux")]
    fn capture_stacks(pid: i32) -> Vec<u8> {
        let pid_str = pid.to_string();
        match run_tool(
            "gdb",
            &["-batch", "-n", "-ex", "thread apply all bt", "-p", &pid_str],
        ) {
            Ok(bytes) => bytes,
            Err(why) if why.kind() == io::ErrorKind::NotFound => {
                match run_tool("eu-stack", &["-p", &pid_str]) {
                    Ok(bytes) => bytes,
                    Err(eu_why) => {
                        format!("stack-on-term: gdb and eu-stack unavailable: {eu_why}\n")
                            .into_bytes()
                    }
                }
            }
            Err(why) => format!("stack-on-term: gdb failed: {why}\n").into_bytes(),
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    fn capture_stacks(_pid: i32) -> Vec<u8> {
        b"stack-on-term: no stack tool configured for this OS\n".to_vec()
    }

    fn write_stacks(out: &mut impl Write, pid: i32, output: &[u8]) -> io::Result<()> {
        writeln!(out, "\n=== stack-on-term: pid {pid} ===")?;
        out.write_all(output)?;
        if !output.ends_with(b"\n") {
            writeln!(out)?;
        }
        writeln!(out, "=== stack-on-term: end ===")?;
        out.flush()
    }

    fn dump_stacks(pid: i32) {
        let output = capture_stacks(pid);
        let result = {
            let mut stderr = io::stderr().lock();
            write_stacks(&mut stderr, pid, &output)
        };
        if let Err(why) = result {
            if why.kind() != io::ErrorKind::BrokenPipe {
                eprintln!("stack-on-term: write stacks failed: {why}");
            }
        }
    }

    fn signal_process_group(child_pid: i32, signal: Signal, label: &str) {
        let Some(pgid) = Pid::from_raw(child_pid) else {
            return;
        };
        if let Err(why) = kill_process_group(pgid, signal) {
            if why != Errno::SRCH {
                eprintln!("stack-on-term: killpg {label} failed: {why}");
            }
        }
    }

    fn terminate_child(child: &mut Child, child_pid: i32) {
        signal_process_group(child_pid, Signal::TERM, "SIGTERM");
        match child.wait_timeout(TERM_WAIT) {
            Ok(Some(_)) => return,
            Ok(None) => {}
            Err(why) => eprintln!("stack-on-term: wait child failed: {why}"),
        }
        signal_process_group(child_pid, Signal::KILL, "SIGKILL");
        if let Err(why) = child.wait() {
            eprintln!("stack-on-term: wait child after SIGKILL failed: {why}");
        }
    }

    fn exit_code_from_status(status: libc::c_int) -> i32 {
        if libc::WIFEXITED(status) {
            libc::WEXITSTATUS(status)
        } else if libc::WIFSIGNALED(status) {
            128 + libc::WTERMSIG(status)
        } else {
            1
        }
    }

    #[cfg(target_os = "linux")]
    fn exec_trampoline(program: &std::ffi::OsStr, args: &[std::ffi::OsString]) -> i32 {
        if let Err(why) = rustix::process::set_ptracer(rustix::process::PTracer::Any) {
            if why != Errno::INVAL && why != Errno::PERM {
                eprintln!("stack-on-term: set_ptracer failed: {why}");
            }
        }
        let err = Command::new(program)
            .args(args)
            .env_remove(EXEC_ENV)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .exec();
        eprintln!("stack-on-term: spawn {}: {err}", program.to_string_lossy());
        127
    }

    fn spawn_child(program: &std::ffi::OsStr, args: &[std::ffi::OsString]) -> io::Result<Child> {
        #[cfg(target_os = "linux")]
        let mut cmd = if let Ok(self_exe) = env::current_exe() {
            let mut cmd = Command::new(self_exe);
            cmd.arg(program).args(args).env(EXEC_ENV, "1");
            cmd
        } else {
            let mut cmd = Command::new(program);
            cmd.args(args);
            cmd
        };
        #[cfg(not(target_os = "linux"))]
        let mut cmd = {
            let mut cmd = Command::new(program);
            cmd.args(args);
            cmd
        };
        cmd.stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .process_group(0);
        cmd.spawn()
    }

    pub fn run() -> i32 {
        let mut args = env::args_os().skip(1);
        let Some(program) = args.next() else {
            eprintln!("stack-on-term: missing command");
            return 2;
        };
        let rest: Vec<_> = args.collect();
        #[cfg(target_os = "linux")]
        if env::var_os(EXEC_ENV).is_some() {
            return exec_trampoline(&program, &rest);
        }
        let term = match install_term_handler() {
            Ok(term) => term,
            Err(why) => {
                eprintln!("stack-on-term: register SIGTERM failed: {why}");
                return 1;
            }
        };
        let mut child = match spawn_child(&program, &rest) {
            Ok(child) => child,
            Err(why) => {
                eprintln!("stack-on-term: spawn {}: {why}", program.to_string_lossy());
                return 127;
            }
        };
        let Ok(child_pid) = i32::try_from(child.id()) else {
            return 1;
        };
        let mut status: libc::c_int = 0;
        loop {
            if term.seen() {
                dump_stacks(child_pid);
                terminate_child(&mut child, child_pid);
                return TermSignal::exit_code();
            }
            let waited = unsafe { libc::waitpid(child_pid, &raw mut status, libc::WNOHANG) };
            if waited == child_pid {
                return exit_code_from_status(status);
            }
            if waited == 0 {
                thread::sleep(POLL_STEP);
                continue;
            }
            if waited < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            return 1;
        }
    }
}

#[cfg(not(unix))]
mod non_unix {
    use std::env;
    use std::process::{Command, Stdio};

    pub fn run() -> i32 {
        let mut args = env::args_os().skip(1);
        let Some(program) = args.next() else {
            eprintln!("stack-on-term: missing command");
            return 2;
        };
        match Command::new(&program)
            .args(args)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
        {
            Ok(status) => status.code().unwrap_or(1),
            Err(why) => {
                eprintln!("stack-on-term: spawn {}: {why}", program.to_string_lossy());
                127
            }
        }
    }
}

fn main() {
    #[cfg(unix)]
    let code = unix::run();
    #[cfg(not(unix))]
    let code = non_unix::run();
    std::process::exit(code);
}
