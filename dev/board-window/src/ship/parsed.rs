// A bash script parsed by `bash -n`, in a killable child (for the syntax check: checked.rs).
use super::process::Process;
use std::fs;
use std::process::{Command, Stdio};
use std::time::Duration;

/// A parser still running after this many seconds is killed
pub const PARSE_SECONDS: u64 = 60;

/// What the parser gave: `timed_out` when it was killed
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parsed {
    pub ok: bool,
    pub said: String,
    pub timed_out: bool,
}

impl Parsed {
    /// `text` of `path` parsed by bash -n (it was runner/ts/parsefile.mjs): its text written to a temp file the parser reads, what
    /// the parser says written to another (naming `path`, not the temp file), no pipe between the two, and the parser killed after
    /// `limit` (no syntax error: the check tries it once more). Found 2026-10-07: a ship hung for hours on a 677 KB file passed on
    /// stdin
    pub fn of_file(path: &str, text: &str, limit: Duration) -> Parsed {
        let dir = Process::temp_dir("pr-watch-parse");
        let (file, said) = (dir.join("script"), dir.join("said"));
        if let Err(why) = fs::write(&file, text).and_then(|()| fs::write(&said, "")) {
            Process::give_up(&format!("{}: {why}", dir.display())); // nothing parsed: no syntax error to mend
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
            if ended.is_none() {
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
            ok: ended
                .flatten()
                .flatten()
                .is_some_and(|status| status.success()),
            said: words,
            timed_out: ended == Some(None),
        }
    }
}
