use super::board::BoardTools;
use super::Setup;
use crate::cmds::devhome::DevHome;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct CompilerLimit;

impl CompilerLimit {
    pub const PROGRAM: &'static str = "prw-cargo-slot";

    pub fn installed(tools: &Path) -> PathBuf {
        DevHome::of(tools).join("bin").join(Self::PROGRAM)
    }

    pub fn present(tools: &Path) -> Option<PathBuf> {
        Some(Self::installed(tools)).filter(|program| program.is_file())
    }

    pub fn config_in(work: &Path) -> PathBuf {
        work.join(".cargo/config.toml")
    }

    pub fn config_text(wrapper: &Path) -> String {
        format!(
            "# The compiler count of every build under this folder, written by prw-dev run setup board (decisions/at-most-two-cargo-builds-at-once-on-this-mac.md).\n[build]\nrustc-wrapper = \"{}\"\n[target.aarch64-apple-darwin]\nrunner = [\"/usr/sbin/taskpolicy\", \"-c\", \"utility\"]\n",
            wrapper.display()
        )
    }

    pub fn wrapper_in(config: &str) -> Option<PathBuf> {
        config.lines().find_map(|line| {
            let value = line
                .trim()
                .strip_prefix("rustc-wrapper")?
                .trim_start()
                .strip_prefix('=')?;
            Some(PathBuf::from(value.trim().trim_matches('"')))
        })
    }

    pub fn switch_on(work: &Path, wrapper: &Path) -> std::io::Result<bool> {
        let config = Self::config_in(work);
        let text = Self::config_text(wrapper);
        if fs::read_to_string(&config).is_ok_and(|now| now == text) {
            return Ok(false);
        }
        fs::create_dir_all(work.join(".cargo"))?;
        fs::write(&config, text)?;
        Ok(true)
    }

    pub fn gone(work: &Path) -> Option<PathBuf> {
        let text = fs::read_to_string(Self::config_in(work)).ok()?;
        Self::wrapper_in(&text).filter(|program| !program.is_file())
    }

    fn install(cargo: &Path, manifest: &Path, dest: &Path) -> Result<(), crate::Error> {
        let target = manifest.parent().unwrap_or(manifest).join("target");
        let built = Command::new(cargo)
            .args(["build", "--release", "--manifest-path"])
            .arg(manifest)
            .arg("--target-dir")
            .arg(&target)
            .env_remove("RUSTC_WRAPPER")
            .output()
            .map_err(|why| crate::Error::Failed(why.to_string()))?;
        if !built.status.success() {
            return Err(crate::Error::Failed(
                String::from_utf8_lossy(&built.stderr).trim().to_string(),
            ));
        }
        BoardTools::put_program(&target.join("release").join(Self::PROGRAM), dest)
    }

    pub fn ensure(s: &mut Setup) {
        let manifest = s.t.join("cargo-slot/Cargo.toml");
        if !manifest.is_file() {
            return;
        }
        let cargo = Setup::home().join(".cargo/bin/cargo");
        if !Setup::executable(&cargo) {
            s.say("compiler limit: no cargo yet");
            s.need("prw-dev run setup rust, then prw-dev run setup board");
            return;
        }
        let program = Self::installed(&s.t);
        if let Err(why) = Self::install(&cargo, &manifest, &program) {
            s.say(format!("compiler limit: the build failed: {why}"));
            s.need(format!(
                "{} build --release --manifest-path {}",
                cargo.display(),
                manifest.display()
            ));
            return;
        }
        match Self::switch_on(&s.work, &program) {
            Ok(true) => s.say(format!(
                "compiler limit: {} names {}",
                Self::config_in(&s.work).display(),
                program.display()
            )),
            Ok(false) => s.say(format!("compiler limit: there ({})", program.display())),
            Err(why) => {
                s.say(format!("compiler limit: the config was not written: {why}"));
                s.need("prw-dev run setup board");
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/compilers.rs"]
mod tests;
