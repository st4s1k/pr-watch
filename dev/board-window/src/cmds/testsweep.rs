use crate::cmds::files::say;
use crate::error::Error;
use std::path::Path;
use std::process::Command;

const ARGS: &str = "usage: prw-dev run test-sweep <folder>";

const NONE: &str = "swept 0 leftover folders";

pub struct TestSweep;

impl TestSweep {
    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        let [folder] = args else {
            return Err(Error::Usage(ARGS.into()));
        };
        let sweep = Path::new(folder).join("target/debug/sweep-leftovers");
        if !sweep.is_file() {
            return Ok(String::new());
        }
        let said = Command::new(sweep)
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .unwrap_or_default();
        if !said.is_empty() && said != NONE {
            say(tools, &format!("test-sweep: {said} ({folder})"));
        }
        Ok(said)
    }
}
