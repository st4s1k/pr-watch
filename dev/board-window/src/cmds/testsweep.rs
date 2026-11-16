// `prw-dev run test-sweep <folder>`: what dead test processes left in the temp folder goes when a run in <folder> ends
// (the maintainer, 2026-11-10: "make sure things that tend to blow up in size are handled on the spot after usefulness is
// expired"). The sweep itself is the testkit's (crates/testkit/src/sweep.rs), built in <folder> by the run's own tests.
use crate::cmds::files::say;
use crate::error::Error;
use std::path::Path;
use std::process::Command;

const ARGS: &str = "usage: prw-dev run test-sweep <folder>";

const NONE: &str = "swept 0 leftover folders";

/// The sweep of leftover test folders, as one type
pub struct TestSweep;

impl TestSweep {
    /// The sweep's one line ("swept N leftover folders"), or nothing when <folder> has no built sweep or it does not start.
    /// A sweep that removed something is a line in queue.log.
    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        let [folder] = args else { return Err(Error::Usage(ARGS.into())) };
        let sweep = Path::new(folder).join("target/debug/sweep-leftovers");
        if !sweep.is_file() {
            return Ok(String::new());
        }
        let said = Command::new(sweep).output().map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string()).unwrap_or_default();
        if !said.is_empty() && said != NONE {
            say(tools, &format!("test-sweep: {said} ({folder})"));
        }
        Ok(said)
    }
}
