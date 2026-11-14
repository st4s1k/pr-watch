// `prw-dev run mode [normal|away]`: the dev chat's one mode, in ~/.pr-watch/dev-mode.json (the mode band's buttons and the
// /mode skill run it). Away: no quiz reaches the maintainer and nothing is pushed to the phone (away.rs, openquestion.rs);
// a blocker becomes a topic. No word prints the mode and, when away, the notes file. A mode file from before the one away
// mode (night, remote, backpack) reads as away until the next press (away.rs).
use super::files::update_record;
use crate::away::{away_mode, mode_file, MODES};
use crate::error::Error;
use std::path::Path;

pub const USAGE: &str = "usage: mode [normal|away]";

/// Keys the backpack mode left in the file: it paused runners by a hotspot check that is gone
const BACKPACK_KEYS: [&str; 2] = ["paused", "hotspot_routers"];

/// The dev chat's mode, kept in one file next to the tools folder's notes
pub struct Mode<'a> {
    tools: &'a Path,
}

impl<'a> Mode<'a> {
    pub fn new(tools: &'a Path) -> Self {
        Self { tools }
    }

    pub fn run(&self, args: &[String]) -> Result<String, Error> {
        let file = mode_file();
        match args {
            [] => Ok(self.show(&file)),
            [mode] if MODES.contains(&mode.as_str()) => {
                update_record(&file, |record| {
                    record.insert("mode".into(), mode.clone().into());
                    BACKPACK_KEYS.iter().for_each(|key| {
                        record.remove(*key);
                    });
                })?;
                Ok(format!("mode: {mode}"))
            }
            _ => Err(Error::Usage(USAGE.into())),
        }
    }

    /// The mode, and while away the notes file with its line count
    fn show(&self, file: &Path) -> String {
        if away_mode(file).is_none() {
            return "mode: normal".into();
        }
        let notes = self.tools.join("topics/away.md");
        let lines = std::fs::read_to_string(&notes).map_or(0, |text| text.lines().count());
        format!("mode: away\naway notes: {} ({lines} lines); read the newest section back when the mode goes back to normal", notes.display())
    }
}
