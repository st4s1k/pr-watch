use super::Check;
use crate::program::Program;
use std::path::Path;
use std::process::Command;

pub struct TicketboardTests;

impl TicketboardTests {
    pub fn run(tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        if !Check::changed(tools, |path| path.starts_with("dev/ticketboard/")) {
            return (true, String::new());
        }
        let mut tests = Command::new(Program::cargo_of_env());
        tests
            .args(["nextest", "run", "--manifest-path"])
            .arg(tools.join("ticketboard/crates/ticketboard/Cargo.toml"));
        Check::command(&mut tests, tmp)
    }
}
