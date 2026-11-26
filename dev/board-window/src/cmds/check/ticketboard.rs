use super::Check;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct TicketboardTests;

impl TicketboardTests {
    pub fn run(tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        if !Check::changed(tools, |path| path.starts_with("dev/ticketboard/")) {
            return (true, String::new());
        }
        let cargo = std::env::var_os("CARGO")
            .filter(|path| !path.is_empty())
            .map_or_else(crate::program::Program::cargo, PathBuf::from);
        let mut tests = Command::new(cargo);
        tests
            .args(["nextest", "run", "--manifest-path"])
            .arg(tools.join("ticketboard/crates/ticketboard/Cargo.toml"));
        Check::command(&mut tests, tmp)
    }
}
