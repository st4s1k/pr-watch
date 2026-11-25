// The ticket board's tests part of the dev side's check: cargo nextest run in dev/ticketboard/crates/ticketboard/. The crate is
// out of the workspace and out of board-window, so no other suite runs its tests. They run when the commits since main change
// dev/ticketboard/ (the crate stands alone: nothing else can break it).
use super::Check;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The ticket board's tests part of the check, as one type
pub struct TicketboardTests;

impl TicketboardTests {
    /// The crate's tests, when the commits since main change the ticket board: whether they passed, and all they said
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
