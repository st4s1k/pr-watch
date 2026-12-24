use crate::{Action, BuildRequest, BundleError, ReleaseFiles};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

pub struct Cli;

impl Cli {
    fn repo_root() -> Result<PathBuf, BundleError> {
        let out = Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .map_err(|err| BundleError::Failed(format!("git rev-parse failed: {err}")))?;
        if !out.status.success() {
            return Err(BundleError::Failed(format!(
                "git rev-parse failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if raw.is_empty() {
            return Err(BundleError::Failed(
                "not inside a git repository".to_string(),
            ));
        }
        Ok(PathBuf::from(raw))
    }

    pub fn run() -> ExitCode {
        let request = match BuildRequest::parse(std::env::args().skip(1)) {
            Ok(req) => req,
            Err(err) => {
                eprintln!("{err}");
                return ExitCode::from(err.exit_code());
            }
        };

        match request.action {
            Action::Help => {
                print!("{}", BuildRequest::help_text());
                ExitCode::SUCCESS
            }
            Action::List => match Self::repo_root().and_then(|repo| ReleaseFiles::in_repo(&repo)) {
                Ok(files) => {
                    for path in files.paths() {
                        println!("{path}");
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::from(err.exit_code())
                }
            },
            Action::Build => {
                eprintln!("not built yet: use bin/build-app.sh");
                ExitCode::from(2)
            }
        }
    }
}
