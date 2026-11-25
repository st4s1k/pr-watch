// The one check before a push (it was runner/ts/syntax.ts, for shell scripts): each .sh file the item changed parses, read
// from git (no checkout, no test run: the tests job tests each release). Seconds. A parser killed at its timeout (60 s) is no
// syntax error: that file is checked once more, and a second timeout ends the check. The Python parser is not ported: the
// lanes that ship change no .py file.
use super::{short, ShipWorld};

/// How the check ended: the files that do not parse, its log, and the file it timed out on twice ("": none)
#[derive(Debug, PartialEq)]
pub struct Checked {
    pub bad: Vec<String>,
    pub log: String,
    pub timed_out: String,
}

impl Checked {
    /// The files of `sha` that do not parse (none: it parses), and the log of what the parser said; a file timed out on twice ends
    /// it with no answer
    pub fn of(w: &mut dyn ShipWorld, sha: &str) -> Checked {
        let log = w.log_of("syntax", sha);
        let mut bad = vec![];
        let mut said = String::new();
        for path in w
            .changed(sha)
            .into_iter()
            .filter(|path| path.ends_with(".sh"))
        {
            let Some(text) = w.file_at(sha, &path) else {
                continue;
            }; // the item removed it
            let mut parsed = w.parse(&path, &text);
            if parsed.timed_out {
                w.say(&format!(
                    "  the parse check timed out on {path}: checking it once more"
                ));
                parsed = w.parse(&path, &text);
            }
            said += &parsed.said;
            if parsed.timed_out {
                w.write(&log, &said);
                return Checked {
                    bad,
                    log,
                    timed_out: path,
                };
            }
            if !parsed.ok {
                bad.push(path);
            }
        }
        w.write(&log, &said);
        let build = short(sha);
        w.say(&if bad.is_empty() {
            format!("  {build} parses (the tests job tests its release)")
        } else {
            format!("  {build} does not parse: {}", bad.join(" "))
        });
        Checked {
            bad,
            log,
            timed_out: String::new(),
        }
    }
}
