use crate::away::{Away, MODES};
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use std::path::Path;

pub const USAGE: &str = "usage: mode [normal|away]";

pub struct Mode<'a> {
    tools: &'a Path,
}

impl<'a> Mode<'a> {
    pub fn new(tools: &'a Path) -> Self {
        Self { tools }
    }

    pub fn run(&self, args: &[String]) -> Result<String, Error> {
        let away = Away::here();
        match args {
            [] => Ok(self.show(&away)),
            [mode] if MODES.contains(&mode.as_str()) => {
                away.set_mode(mode)?;
                Ok(format!("mode: {mode}"))
            }
            _ => Err(Error::Usage(USAGE.into())),
        }
    }

    fn show(&self, away: &Away) -> String {
        if !away.is_away() {
            return "mode: normal".into();
        }
        let notes = DevHome::of(self.tools).join("topics/away.md");
        let lines = std::fs::read_to_string(&notes).map_or(0, |text| text.lines().count());
        format!("mode: away\naway notes: {} ({lines} lines); read the newest section back when the mode goes back to normal", notes.display())
    }
}
