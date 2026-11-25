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
        let twin = crate::buildsdisk::BuildsDisk::here().target_for(Path::new(folder));
        let mut built = [twin, Some(Path::new(folder).join("target"))]
            .into_iter()
            .flatten()
            .map(|target| target.join("debug/sweep-leftovers"));
        let Some(sweep) = built.find(|sweep| sweep.is_file()) else {
            return Ok(String::new());
        };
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
