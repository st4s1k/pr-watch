// The ticket sessions that wait for the Mac (twin of runner/ts/macwait.ts; the maintainer, 2026-10-21: "ticket flow never waits
// on the dev pipeline; the dev runners yield"): PR Watch lists them (`prw mac-waits --json`), and while one is listed no release
// starts. Said in queue.log once per wait: "holds: PRJ-1817 waits for the Mac since 13:17", then "goes on: no ticket waits". A
// read that fails counts as no wait, its reason said once.
use super::World;
use crate::progress::lines::Lines;
use crate::Error;
use serde_json::Value;

pub const POLL: u64 = 10; // seconds between two looks while a ticket session waits
const GOES_ON: &str = "goes on: no ticket waits";

/// One session that waits: its process, since when (seconds since 1970), its folder and its ticket key
#[derive(Clone, Debug, PartialEq)]
pub struct MacWait {
    pub pid: i64,
    pub since: Option<f64>,
    pub folder: String,
    pub key: Option<String>,
}

/// The hold's line said last and the failed read said last ("": none)
#[derive(Default)]
pub struct Hold {
    pub said: String,
    pub told: String,
}

impl MacWait {
    /// The sessions in what `prw mac-waits --json` printed
    pub fn list_of(json: &Value) -> Result<Vec<MacWait>, Error> {
        let Some(waits) = json["waits"].as_array() else {
            return Err(Error::Unread(
                "prw mac-waits gave no waits list".to_string(),
            ));
        };
        let one = |m: &Value| MacWait {
            pid: m["pid"].as_i64().unwrap_or(0),
            since: m["since"].as_f64().filter(|t| t.is_finite()),
            folder: m["folder"].as_str().unwrap_or("").to_string(),
            key: m["key"].as_str().map(String::from),
        };
        Ok(waits.iter().filter(|m| m.is_object()).map(one).collect())
    }

    /// A session by its ticket key, else its folder's name
    fn who(&self) -> &str {
        let folder = self.folder.split('/').rfind(|part| !part.is_empty());
        self.key
            .as_deref()
            .filter(|k| !k.is_empty())
            .or(folder)
            .unwrap_or("a session")
    }

    /// "PRJ-1817 waits for the Mac"; several: the names joined, "wait"
    pub fn who_waits(waits: &[MacWait]) -> String {
        let names: Vec<&str> = waits.iter().map(MacWait::who).collect();
        format!(
            "{} {} for the Mac",
            names.join(", "),
            if waits.len() > 1 { "wait" } else { "waits" }
        )
    }

    /// "<prefix>holds: PRJ-1817 waits for the Mac since 13:17" (the oldest since)
    pub fn hold_line(waits: &[MacWait], prefix: &str) -> String {
        let oldest = waits.iter().filter_map(|m| m.since).min_by(f64::total_cmp);
        let since =
            oldest.and_then(|t| jiff::Timestamp::from_millisecond((t * 1000.0) as i64).ok());
        format!(
            "{prefix}holds: {}{}",
            Self::who_waits(waits),
            since
                .map(|at| format!(" since {}", Lines::hm(at)))
                .unwrap_or_default()
        )
    }

    /// The sessions that wait now: none when none does, or when the read failed (its reason said once)
    pub fn waiting(w: &mut dyn World, h: &mut Hold) -> Vec<MacWait> {
        match w.mac_waits() {
            Ok(list) => {
                h.told.clear();
                list
            }
            Err(why) => {
                let why = why.to_string();
                if h.told != why {
                    w.say(&format!("  mac-waits: {why}: the runners go on as before"));
                }
                h.told = why;
                vec![]
            }
        }
    }

    /// True while anyone waits, its line said once (again when it changes); false once none does, "goes on" said once after a hold
    /// that was said
    pub fn holds(w: &mut dyn World, h: &mut Hold, prefix: &str) -> bool {
        let list = Self::waiting(w, h);
        if !list.is_empty() {
            let line = Self::hold_line(&list, prefix);
            if line != h.said {
                w.say(&line);
            }
            h.said = line;
            return true;
        }
        if !h.said.is_empty() {
            w.say(&format!("{prefix}{GOES_ON}"));
            h.said.clear();
        }
        false
    }

    /// Returns once no ticket session waits
    pub fn hold_while(w: &mut dyn World, h: &mut Hold) {
        while Self::holds(w, h, "  ") {
            w.sleep(POLL);
        }
    }
}
