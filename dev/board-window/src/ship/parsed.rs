use super::process::Process;
use std::fs;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const PARSE_SECONDS: u64 = 60;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parsed {
    pub ok: bool,
    pub said: String,
    pub timed_out: bool,
}

impl Parsed {
    pub fn of_file(path: &str, text: &str, limit: Duration) -> Parsed {
        let dir = Process::temp_dir("pr-watch-parse");
        let (file, said) = (dir.join("script"), dir.join("said"));
        if let Err(why) = fs::write(&file, text).and_then(|()| fs::write(&said, "")) {
            Process::give_up(&format!("{}: {why}", dir.display()));
        }
        let outs = fs::File::create(&said).and_then(|out| Ok((out.try_clone()?, out)));
        let child = outs.and_then(|(out, err)| {
            Command::new("bash")
                .arg("-n")
                .arg(&file)
                .stdin(Stdio::null())
                .stdout(out)
                .stderr(err)
                .spawn()
        });
        let ended = child.ok().map(|mut child| {
            let ended = Process::ended_within(&mut child, limit);
            if matches!(ended, super::process::WaitEnd::Running) {
                let _ = child.kill();
                let _ = child.wait();
            }
            ended
        });
        let words = fs::read_to_string(&said)
            .unwrap_or_default()
            .replace(&file.display().to_string(), path);
        let _ = fs::remove_dir_all(&dir);
        Parsed {
            ok: matches!(
                ended,
                Some(super::process::WaitEnd::Ended(Some(status))) if status.success()
            ),
            said: words,
            timed_out: matches!(ended, Some(super::process::WaitEnd::Running)),
        }
    }
}
