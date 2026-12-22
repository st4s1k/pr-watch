mod fix;
mod signaturefault;
mod spawnedpty;

use std::io;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::Duration;

use crate::cli::loginstatus::LoginStatus;
use crate::cli::Cli;
use crate::process::Failed;
use crate::session::Tool;
use crate::ProgramsError;
use prw_processes::Processes;
use prw_types::statedir::StateDir;

pub use fix::*;
pub use signaturefault::*;
pub use spawnedpty::*;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Programs: Send + Sync {
    fn find(&self, name: &str) -> Option<PathBuf>;
    fn version(&self, program: &Path) -> String;
    fn fix(&self, tool: &str) -> Fix;
    fn install(&self, tool: &str) -> Result<String, ProgramsError>;
    fn verify_signature(&self, app: &Path) -> Result<(), SignatureFault>;
    fn team_of(&self, app: &Path) -> Option<String>;
    fn run_check(
        &self,
        dir: &Path,
        command: &str,
        limit: Duration,
    ) -> Result<(bool, String), Failed>;
    fn tmux(&self, args: &[String]) -> Result<String, Failed>;
    fn launchctl_bootout(&self, target: &str) -> Result<(), Failed>;
    fn mac_name(&self) -> String;
    fn spawn_piped(
        &self,
        program: &str,
        args: &[String],
        env: &[(String, String)],
    ) -> io::Result<Child>;
    fn docker_prune(&self, env: &[(String, String)]) -> Result<String, Failed>;
    fn prw(&self, tool: Tool, args: &[String]) -> io::Result<Child>;
    fn ps(&self, args: &[String]) -> Result<String, Failed>;
    fn processes(&self) -> Result<Processes, Failed>;
    fn spawn_pty(
        &self,
        program: &str,
        args: &[String],
        cols: u16,
        rows: u16,
    ) -> io::Result<SpawnedPty>;
    fn sign_in(&self, cli: Cli, state: &StateDir) -> LoginStatus;
}
