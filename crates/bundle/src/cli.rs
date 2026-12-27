use crate::{
    Action, BuildEnv, BuildRequest, BundleError, Bundler, ChecksumSigner, RealTools, ReleaseFiles,
};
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

    fn report_error(err: &BundleError) -> ExitCode {
        match err {
            BundleError::Usage(msg) => eprintln!("{msg}"),
            BundleError::Failed(msg) => eprintln!("✗ {msg}"),
        }
        ExitCode::from(err.exit_code())
    }

    pub fn run() -> ExitCode {
        let request = match BuildRequest::parse(std::env::args().skip(1)) {
            Ok(req) => req,
            Err(err) => return Self::report_error(&err),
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
                Err(err) => Self::report_error(&err),
            },
            Action::Sign => match ChecksumSigner::from_env().and_then(|signer| {
                request
                    .sign_files
                    .iter()
                    .map(|path| signer.sign_file(path))
                    .collect::<Result<Vec<_>, _>>()
            }) {
                Ok(written) => {
                    for path in written {
                        println!("{}", path.display());
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => Self::report_error(&err),
            },
            Action::Build => {
                let repo = match Self::repo_root() {
                    Ok(repo) => repo,
                    Err(err) => return Self::report_error(&err),
                };
                let env = BuildEnv::from_process();
                let mut bundler = Bundler::new(RealTools);
                match bundler.run(&request, &repo, &env) {
                    Ok(Some(dmg_sha)) => {
                        println!("{dmg_sha}");
                        ExitCode::SUCCESS
                    }
                    Ok(None) => ExitCode::SUCCESS,
                    Err(err) => Self::report_error(&err),
                }
            }
        }
    }
}
