use crate::cmds::devhome::DevHome;
use crate::cmds::devsetup::compilers::CompilerLimit;
use crate::cmds::files;
use crate::cmds::strings::Strings;
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::windowstest::BRANCH_PREFIX;
use crate::decisionswriting::DecisionsWriting;
use crate::error::IoAt;
use crate::program::Program;
use crate::quotes::Quotes;
use crate::reader::procs;
use crate::ship::cargo::Cargo;
use crate::ship::hold::{LockWorld, Slot, Step};
use crate::ship::process::Process;
use crate::ship::short;
use crate::toolsland::notes::Notes;
use crate::Error;
use std::cell::Cell;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::io::{Read, Write as _};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::os::unix::process::{parent_id, CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const HOOKS: [&str; 4] = ["commit-msg", "pre-commit", "pre-push", "post-merge"];
const PROGRAM: &str = "board-window/target/release/dev-git-hook";

fn is_attribution(line: &str) -> bool {
    prw_core::cli::Cli::ALL
        .iter()
        .any(|cli| cli.provider().info().is_attribution_line(line))
}

pub struct GitHooks;

impl GitHooks {
    pub fn strip_attribution(message: &str) -> String {
        let mut kept: Vec<&str> = message.lines().filter(|l| !is_attribution(l)).collect();
        while kept.last().is_some_and(|l| l.trim().is_empty()) {
            kept.pop();
        }
        kept.iter().fold(String::new(), |mut out, l| {
            let _ = writeln!(out, "{l}");
            out
        })
    }

    pub fn commit_msg(file: &Path) -> i32 {
        let is_queue =
            git_out(&["symbolic-ref", "-q", "HEAD"]).as_deref() == Some("refs/heads/queue");
        Self::commit_msg_with(file, &Strings::here(), is_queue)
    }

    fn commit_msg_with(file: &Path, strings: &Strings, is_queue: bool) -> i32 {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("commit-msg: {}: {e}", file.display());
                return 1;
            }
        };
        let stripped = Self::strip_attribution(&text);
        if !is_queue {
            if let Err(e) = strings.check_text(&stripped) {
                eprintln!("Commit refused: {e}");
                return 1;
            }
            let quote_hits = Quotes::hits(&stripped);
            if !quote_hits.is_empty() {
                eprintln!(
                    "Commit refused: quote of the maintainer in commit message, line {}. {}",
                    quote_hits[0],
                    Quotes::GUIDANCE
                );
                return 1;
            }
        }
        let beside = PathBuf::from(format!("{}.strip", file.display()));
        let done = std::fs::write(&beside, &stripped).and_then(|()| std::fs::rename(&beside, file));
        match done {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("commit-msg: {}: {e}", file.display());
                1
            }
        }
    }

    pub fn pre_commit() -> i32 {
        if git_out(&["symbolic-ref", "-q", "HEAD"]).as_deref() == Some("refs/heads/queue") {
            return 0;
        }
        let Ok(root) = Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .output()
        else {
            return 0;
        };
        if !root.status.success() {
            return 0;
        }
        let root = PathBuf::from(String::from_utf8_lossy(&root.stdout).trim());
        Notes::strip_staged_meta(&root);
        let (passed, said) = Strings::here().check(&root, true);
        if !passed {
            println!("{}", said.trim_end_matches('\n'));
            eprintln!("Commit refused: personal or company strings above (prw-dev run strings).");
            return 1;
        }
        let quote_hits = Quotes::staged_hits(&root);
        if !quote_hits.is_empty() {
            for (file, line) in &quote_hits {
                println!("{file}:{line}: quote of the maintainer");
            }
            eprintln!(
                "Commit refused: quote of the maintainer above. {}",
                Quotes::GUIDANCE
            );
            return 1;
        }
        if !formatted(&root) {
            eprintln!("Commit refused: staged Rust files are not formatted (cargo fmt).");
            return 1;
        }
        let flagged = DecisionsWriting::flagged(&root);
        if flagged.is_empty() {
            return 0;
        }
        println!("{flagged}");
        eprintln!("Commit refused: the decision lines you add break the writing rules (prw writing check; skill writing-std).");
        1
    }

    pub fn turn_for(
        stdin: &str,
        lock: &Path,
        pid: &str,
        who: &str,
        w: &LockWorld,
        main_now: &dyn Fn() -> String,
    ) -> Result<(), Error> {
        if !pushes_main(stdin) {
            return Ok(());
        }
        let waited = Cell::new(false);
        let noted = LockWorld {
            stopped: w.stopped,
            alive: w.alive,
            sleep: &|seconds| {
                waited.set(true);
                (w.sleep)(seconds);
            },
            say: w.say,
            ahead: w.ahead,
        };
        noted.hold(
            lock,
            pid,
            &Step {
                who,
                what: "push to main",
                next: "pushes to main",
            },
        );
        if !waited.get() {
            return Ok(());
        }
        let sent = sent_over_main(stdin);
        if sent.chars().all(|c| c == '0') {
            return Ok(());
        }
        let now = main_now();
        if now == sent {
            return Ok(());
        }
        let _ = std::fs::remove_dir_all(lock);
        Err(Error::Refused(format!(
            "main moved on origin while this push waited ({} to {}): nothing pushed. Push with prw-dev run hand-push.",
            short(sent),
            short(&now)
        )))
    }

    pub fn pre_push(remote: &str, stdin: &str) -> i32 {
        if let Err(e) = Self::check_push_commits(remote, stdin) {
            eprintln!("{e}");
            return 1;
        }
        if !pushes_main(stdin) {
            return 0;
        }
        let lock = ship_lock();
        let holder = pid_of(&lock);
        if !holder.is_empty() && ancestor(&holder) {
            return 0;
        }
        let look = std::env::var("SHIP_LOCK_LOOK")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(5.0);
        let told = Cell::new(false);
        let w = LockWorld {
            stopped: &String::new,
            alive: &|pid| pid.parse::<i32>().is_ok_and(|p| p > 0 && files::alive(p)),
            sleep: &|_| std::thread::sleep(Duration::from_secs_f64(look.max(0.0))),
            say: &|line| {
                if !told.replace(true) {
                    eprintln!("{}", line.trim());
                }
            },
            ahead: false,
        };
        let _ = lock.parent().map(std::fs::create_dir_all);
        let main_now = || {
            git_out(&["ls-remote", remote, "refs/heads/main"])
                .and_then(|out| out.split_whitespace().next().map(str::to_string))
                .unwrap_or_default()
        };
        let holder = std::env::var("SHIP_LOCK_FOR")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let who = holder.as_deref().unwrap_or("a push by hand");
        match Self::turn_for(stdin, &lock, &parent_id().to_string(), who, &w, &main_now) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        }
    }

    pub fn check_push_commits(remote: &str, stdin: &str) -> Result<(), Error> {
        let expected = git_out(&["config", "user.email"]);
        let expected = expected.as_deref().filter(|s| !s.is_empty());
        let strings = Strings::here();
        for line in stdin.lines() {
            let mut parts = line.split_whitespace();
            let (_, Some(local_sha), Some(remote_ref), Some(remote_sha)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if !guarded_push_ref(remote_ref) || all_zeros(local_sha) {
                continue;
            }
            let log = if all_zeros(remote_sha) {
                git_out(&[
                    "log",
                    "--format=%H%x1f%ae%x1f%ce%x1f%B%x1e",
                    local_sha,
                    "--not",
                    &format!("--remotes={remote}"),
                ])
            } else {
                git_out(&[
                    "log",
                    "--format=%H%x1f%ae%x1f%ce%x1f%B%x1e",
                    &format!("{remote_sha}..{local_sha}"),
                ])
                .or_else(|| {
                    git_out(&[
                        "log",
                        "--format=%H%x1f%ae%x1f%ce%x1f%B%x1e",
                        local_sha,
                        "--not",
                        &format!("--remotes={remote}"),
                    ])
                })
            };
            if let Some(log) = log {
                check_commits_output(&log, expected, &strings)?;
            }
        }
        Ok(())
    }

    pub fn post_merge() -> i32 {
        let Some(dir) = git_out(&["rev-parse", "--path-format=absolute", "--git-dir"]) else {
            return 0;
        };
        let Some(main) = Program::main_checkout(Path::new(".")) else {
            return 0;
        };
        if std::fs::canonicalize(&dir).ok() != std::fs::canonicalize(main.join(".git")).ok() {
            return 0;
        }
        let Some(messages) = git_out(&["log", "--reverse", "--format=%B", "ORIG_HEAD..HEAD"])
        else {
            return 0;
        };
        let changed = git_out(&["diff", "--name-only", "ORIG_HEAD", "HEAD"]).unwrap_or_default();
        let changed_files: Vec<&str> = changed.lines().filter(|l| !l.is_empty()).collect();
        let parts = merge_parts(&messages, &changed_files);
        let window_changed = changed_files.iter().any(|f| {
            *f == "dev/board-window"
                || f.starts_with("dev/board-window/")
                || f.starts_with("crates/host/")
                || f.starts_with("crates/adapters/src/session/")
                || f.starts_with("crates/core/src/session/")
        });
        if parts.is_empty() && !window_changed {
            return 0;
        }
        let tools = main.join("dev");
        let log = DevHome::of(&tools).join("state/live-after.log");
        let sha = git_out(&["rev-parse", "--short", "HEAD"]).unwrap_or_default();
        let started = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .and_then(|out| {
                let err = out.try_clone()?;
                Program::part(&tools)
                    .args(["live-after", &sha])
                    .args(&parts)
                    .stdin(std::process::Stdio::null())
                    .stdout(out)
                    .stderr(err)
                    .process_group(0)
                    .spawn()
            });
        let what = if parts.is_empty() {
            "building prw-dev".to_string()
        } else {
            format!("running prw-dev run setup {}", parts.join(" "))
        };
        match started {
            Ok(_) => println!("live-after: {what} ({sha}), output in {}", log.display()),
            Err(e) => eprintln!("live-after: {what} not started: {e}"),
        }
        0
    }

    fn head_sha(tools: &Path) -> String {
        Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(tools)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    }

    fn sweep_main_target(tools: &Path, step: &str) {
        let Some(repo) = tools.parent() else {
            return;
        };
        let folder = repo.display().to_string();
        if let Err(why) = TargetSweep::run(tools, &[step.to_string(), folder]) {
            eprintln!("live-after: target-sweep {step}: {why}");
        }
    }

    pub fn live_after(tools: &Path, args: &[String]) -> i32 {
        let (sha, parts) = args
            .split_first()
            .map_or(("", &[][..]), |(sha, parts)| (sha.as_str(), parts));
        let then = if parts.is_empty() {
            String::new()
        } else {
            format!(", then prw-dev run setup {}", parts.join(" "))
        };
        println!("== {} {sha}: build{then} ==", crate::run::now_iso());
        let slot = (!Process::holds_slot()).then(|| {
            Slot::here(
                &Cargo::slots_in(&Cargo::home())[0],
                &Step {
                    who: "live-after",
                    what: "prw-dev build",
                    next: "builds prw-dev",
                },
            )
        });
        let head = Self::head_sha(tools);
        let mark = DevHome::of(tools).join("state/.live-after-sha");
        let already =
            !head.is_empty() && std::fs::read_to_string(&mark).is_ok_and(|s| s.trim() == head);
        if !already {
            Self::sweep_main_target(tools, "stamp");
            let manifest = tools.join("board-window/Cargo.toml");
            let mut build = Command::new(Program::cargo());
            build
                .args(["build", "--release", "--manifest-path"])
                .arg(&manifest)
                .current_dir(tools);
            if let Some(program) = CompilerLimit::present(tools) {
                build.env("RUSTC_WRAPPER", program);
            }
            let built = build.output();
            match built {
                Ok(out) if out.status.success() => {
                    if let Some(repo) = tools.parent() {
                        if let Err(why) =
                            crate::cmds::devsetup::board::BoardTools::install_host(repo, tools)
                        {
                            eprintln!("live-after: pr-watch-session not installed: {why}");
                        }
                    }
                    if !head.is_empty() {
                        if let Some(dir) = mark.parent() {
                            let _ = std::fs::create_dir_all(dir);
                        }
                        let _ = std::fs::write(&mark, &head);
                    }
                }
                Ok(out) => {
                    eprintln!("{}", String::from_utf8_lossy(&out.stderr));
                    return 1;
                }
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            }
        }
        drop(slot);
        if parts.is_empty() {
            return 0;
        }
        crate::program::Program::part(tools)
            .arg("setup")
            .args(parts)
            .status()
            .ok()
            .and_then(|status| status.code())
            .unwrap_or(1)
    }

    pub fn main(argv0: &str, args: &[String]) -> i32 {
        let name = Path::new(argv0)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        match (name, args.first()) {
            ("commit-msg", Some(file)) => Self::commit_msg(Path::new(file)),
            ("pre-commit", _) => Self::pre_commit(),
            ("post-merge", _) => Self::post_merge(),
            ("pre-push", remote) => {
                let mut stdin = String::new();
                let _ = std::io::stdin().read_to_string(&mut stdin);
                Self::pre_push(remote.map_or("origin", String::as_str), &stdin)
            }
            _ => {
                eprintln!("usage: commit-msg <message file> | pre-commit | pre-push | post-merge (the name this program is linked as)");
                2
            }
        }
    }

    pub fn install(tools: &Path) -> Result<String, Error> {
        let tools = std::path::absolute(tools)?;
        if !tools.join("../.git").is_dir() {
            return Err(Error::Refused(format!("{} is not a clone's own folder (its .git is no folder): run it in the clone, not a worktree", tools.join("..").display())));
        }
        let program = tools.join(PROGRAM);
        if !program.is_file() {
            return Err(Error::Refused(
                "dev-git-hook not built: prw-dev run setup board first".into(),
            ));
        }
        let folder = DevHome::of(&tools).join("state/git-hooks");
        std::fs::create_dir_all(&folder).at(folder.display().to_string())?;
        let mut changed = Vec::new();
        for name in HOOKS {
            if link(&program, &folder.join(name))? {
                changed.push(format!("linked {name}"));
            }
        }
        let repo = tools.join("..");
        let current = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["config", "core.hooksPath"])
            .output()
            .at("git")?;
        if String::from_utf8_lossy(&current.stdout).trim() != folder.to_string_lossy() {
            let set = Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["config", "core.hooksPath"])
                .arg(&folder)
                .status()
                .at("git")?;
            if !set.success() {
                return Err(Error::Failed("git config core.hooksPath failed".into()));
            }
            changed.push(format!("core.hooksPath set to {}", folder.display()));
        }
        Ok(if changed.is_empty() {
            "git hooks: nothing changed".into()
        } else {
            format!("git hooks: {}", changed.join(", "))
        })
    }
}

fn formatted(root: &Path) -> bool {
    let home = std::env::var("HOME").unwrap_or_default();
    let cargo_bin = PathBuf::from(home).join(".cargo/bin/rustfmt");
    let rustfmt = if cargo_bin.is_file() {
        cargo_bin
    } else {
        PathBuf::from("rustfmt")
    };
    formatted_with(root, Path::new("git"), &rustfmt)
}

fn formatted_with(root: &Path, git: &Path, rustfmt: &Path) -> bool {
    let staged = staged_rust(root, git);
    if staged.is_empty() {
        return true;
    }
    let made = Process::temp_dir("prw-fmt");
    let dir = std::fs::canonicalize(&made).unwrap_or(made);
    let clean = formatted_in(&dir, root, &staged, rustfmt);
    let _ = std::fs::remove_dir_all(&dir);
    clean
}

fn staged_rust(root: &Path, git: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let Some(listed) = Command::new(git)
        .arg("-C")
        .arg(root)
        .args([
            "diff",
            "--cached",
            "--raw",
            "-z",
            "--no-abbrev",
            "--no-renames",
            "--diff-filter=ACMR",
            "--",
            "*.rs",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
    else {
        return Vec::new();
    };
    let mut fields = listed.stdout.split(|b| *b == 0);
    let mut wanted: Vec<(&[u8], PathBuf)> = Vec::new();
    while let (Some(meta), Some(name)) = (fields.next(), fields.next()) {
        let parts: Vec<&[u8]> = meta.split(|b| *b == b' ').collect();
        if let [_, mode, _, id, _] = parts[..] {
            if mode.starts_with(b"100") {
                wanted.push((id, PathBuf::from(OsStr::from_bytes(name))));
            }
        }
    }
    if wanted.is_empty() {
        return Vec::new();
    }
    let ids: Vec<u8> = wanted
        .iter()
        .flat_map(|(id, _)| id.iter().copied().chain(*b"\n"))
        .collect();
    let Ok(mut child) = Command::new(git)
        .arg("-C")
        .arg(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Vec::new();
    };
    let feeder = child.stdin.take().map(|mut input| {
        std::thread::spawn(move || {
            let _ = input.write_all(&ids);
        })
    });
    let read = child.wait_with_output();
    if let Some(feeder) = feeder {
        let _ = feeder.join();
    }
    let Ok(read) = read else {
        return Vec::new();
    };
    let mut rest = &read.stdout[..];
    let mut texts = Vec::new();
    for (_, name) in wanted {
        let Some(end) = rest.iter().position(|b| *b == b'\n') else {
            break;
        };
        let header: Vec<&[u8]> = rest[..end].split(|b| *b == b' ').collect();
        rest = &rest[end + 1..];
        let [_, b"blob", size] = header[..] else {
            continue;
        };
        let Some(size) = std::str::from_utf8(size)
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
        else {
            break;
        };
        let Some(text) = rest.get(..size) else {
            break;
        };
        texts.push((name, text.to_vec()));
        rest = rest.get(size + 1..).unwrap_or_default();
    }
    texts
}

fn formatted_in(dir: &Path, root: &Path, staged: &[(PathBuf, Vec<u8>)], rustfmt: &Path) -> bool {
    for config in ["rustfmt.toml", ".rustfmt.toml"] {
        let found = root.join(config);
        if found.is_file() {
            let _ = std::fs::copy(&found, dir.join(config));
        }
    }
    let files: Vec<PathBuf> = staged
        .iter()
        .filter_map(|(name, text)| {
            let file = dir.join(name);
            let written = file
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&file, text));
            written.is_ok().then_some(file)
        })
        .collect();
    if files.is_empty() {
        return true;
    }
    let Ok(out) = Command::new(rustfmt)
        .args([
            "--check",
            "--edition",
            "2021",
            "--config",
            "skip_children=true",
        ])
        .args(&files)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return true;
    };
    if out.stdout.is_empty() {
        return true;
    }
    let inside = format!("{}/", dir.display());
    print!(
        "{}",
        String::from_utf8_lossy(&out.stdout).replace(&inside, "")
    );
    false
}

fn guarded_push_ref(remote_ref: &str) -> bool {
    remote_ref == "refs/heads/main"
        || remote_ref.starts_with("refs/heads/ci/check/")
        || remote_ref.starts_with(&format!("refs/heads/{BRANCH_PREFIX}"))
}

fn all_zeros(sha: &str) -> bool {
    !sha.is_empty() && sha.chars().all(|c| c == '0')
}

fn check_commits_output(
    log: &str,
    expected_email: Option<&str>,
    strings: &Strings,
) -> Result<(), Error> {
    for record in log.split('\x1e') {
        let record = record.trim_start_matches('\n');
        if record.is_empty() {
            continue;
        }
        let mut fields = record.splitn(4, '\x1f');
        let (Some(sha), Some(author), Some(committer), Some(body)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if let Some(expected) = expected_email {
            if author.trim() != expected {
                return Err(Error::Refused(format!(
                    "Push refused: commit {} has author email {} (expected {expected}).",
                    short(sha.trim()),
                    author.trim()
                )));
            }
            if committer.trim() != expected {
                return Err(Error::Refused(format!(
                    "Push refused: commit {} has committer email {} (expected {expected}).",
                    short(sha.trim()),
                    committer.trim()
                )));
            }
        }
        if body.lines().any(is_attribution) {
            return Err(Error::Refused(format!(
                "Push refused: commit {} has an AI attribution trailer.",
                short(sha.trim())
            )));
        }
        if let Err(e) = strings.check_text(body) {
            return Err(Error::Refused(format!(
                "Push refused: commit {} rejected: {e}",
                short(sha.trim())
            )));
        }
    }
    Ok(())
}

fn main_line(stdin: &str) -> Option<&str> {
    stdin
        .lines()
        .find(|l| l.split_whitespace().nth(2) == Some("refs/heads/main"))
}

fn pushes_main(stdin: &str) -> bool {
    main_line(stdin).is_some()
}

fn sent_over_main(stdin: &str) -> &str {
    main_line(stdin)
        .and_then(|l| l.split_whitespace().nth(3))
        .unwrap_or_default()
}

fn ship_lock() -> PathBuf {
    if let Some(lock) = std::env::var_os("SHIP_LOCK") {
        return PathBuf::from(lock);
    }
    let main = Program::main_checkout(Path::new(".")).unwrap_or_default();
    DevHome::of(main.join("dev")).join("state/.ship.lock")
}

fn ancestor(pid: &str) -> bool {
    let Ok(table) = procs::ps() else { return false };
    let mut at = std::process::id().to_string();
    for _ in 0..50 {
        if at == pid {
            return true;
        }
        match table.iter().find(|p| p.pid == at) {
            Some(p) if p.ppid.parse::<u32>().is_ok_and(|n| n > 1) => at = p.ppid.clone(),
            _ => return false,
        }
    }
    false
}

fn pid_of(lock: &Path) -> String {
    std::fs::read_to_string(lock.join("pid"))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn live_after_parts(message: &str) -> Vec<String> {
    const MARK: &str = "Live after prw-dev run setup ";
    let mut parts: Vec<String> = Vec::new();
    let marked = message.match_indices(MARK).filter(|(at, _)| {
        let before = &message[..*at];
        before.is_empty()
            || before.ends_with('\n')
            || [". ", "! ", "? "].iter().any(|end| before.ends_with(end))
    });
    for (at, _) in marked {
        let rest = message[at + MARK.len()..]
            .lines()
            .next()
            .unwrap_or_default();
        for word in rest.split_whitespace() {
            let name = word.trim_end_matches(['.', ',', ';', ':']);
            let is_part = name.starts_with(|c: char| c.is_ascii_lowercase())
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
            if !is_part {
                break;
            }
            if !parts.iter().any(|p| p == name) {
                parts.push(name.to_string());
            }
            if name != word {
                break;
            }
        }
    }
    parts
}

fn merge_parts(messages: &str, changed_files: &[&str]) -> Vec<String> {
    let mut parts = live_after_parts(messages);
    for part in crate::cmds::devsetup::Setup::parts_for_files(changed_files) {
        if !parts.iter().any(|p| p == &part) {
            parts.push(part);
        }
    }
    parts
}

fn git_out(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn link(program: &Path, at: &Path) -> Result<bool, Error> {
    if std::fs::read_link(at).is_ok_and(|t| t == program) {
        return Ok(false);
    }
    let _ = std::fs::remove_file(at);
    symlink(program, at).at(at.display().to_string())?;
    Ok(true)
}

#[cfg(test)]
#[path = "tests/githooks.rs"]
mod tests;
