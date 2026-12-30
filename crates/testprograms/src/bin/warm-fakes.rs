use std::env;
use std::fs;
use std::process::{Command, Stdio};

const WARM: [&str; 4] = ["fake-", "ticket-workflow", "pr-watch", "pr-watch-session"];

fn main() {
    let exe = env::current_exe().unwrap_or_else(|why| panic!("own path: {why}"));
    let Some(parent) = exe.parent() else {
        panic!("own folder: {}", exe.display());
    };
    let folder = parent.to_path_buf();
    let home = env::temp_dir().join(format!("prw-warm-{}", std::process::id()));
    fs::create_dir_all(&home).unwrap_or_else(|why| panic!("an empty home: {why}"));
    let mut started = 0;
    for entry in fs::read_dir(&folder)
        .unwrap_or_else(|why| panic!("the target folder: {why}"))
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_program = entry.path().is_file() && !name.contains('.') && name != "warm-fakes";
        if !is_program || !WARM.iter().any(|start| name.starts_with(start)) {
            continue;
        }
        if let Ok(mut child) = Command::new(entry.path())
            .arg("--version")
            .env_clear()
            .env("HOME", &home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Err(why) = child.kill() {
                if why.kind() != std::io::ErrorKind::InvalidInput {
                    eprintln!("warm-fakes: kill failed: {why}");
                }
            }
            if let Err(why) = child.wait() {
                eprintln!("warm-fakes: wait failed: {why}");
            }
            started += 1;
        }
    }
    if let Err(why) = fs::remove_dir_all(&home) {
        if why.kind() != std::io::ErrorKind::NotFound {
            eprintln!("warm-fakes: remove temp home failed: {why}");
        }
    }
    println!("warmed {started} programs");
}
