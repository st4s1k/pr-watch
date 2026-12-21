use super::release::ShipRelease;
use super::{short, ShipWorld};

#[derive(Debug, PartialEq)]
pub struct Checked {
    pub bad: Vec<String>,
    pub log: String,
    pub timed_out: String,
}

impl Checked {
    pub fn of(w: &dyn ShipWorld, release: &dyn ShipRelease, sha: &str) -> Checked {
        let log = w.log_of("syntax", sha);
        let mut bad = vec![];
        let mut said = String::new();
        let changed = w.changed(sha).unwrap_or_default();
        for path in changed.into_iter().filter(|path| {
            std::path::Path::new(path)
                .extension()
                .is_some_and(|e| e == "sh")
        }) {
            let Some(text) = w.file_at(sha, &path) else {
                continue;
            };
            let mut parsed = w.parse(&path, &text);
            if parsed.timed_out {
                release.say(&format!(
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
        release.say(&if bad.is_empty() {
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
