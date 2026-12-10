use super::Check;
use crate::program::Program;
use crate::ship::cargo::Checks;
use std::path::Path;
use std::process::Command;

pub struct FmtTests;

impl FmtTests {
    pub fn run(tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        let mut bad: Vec<String> = vec![];
        for dir in Checks::of(&Check::changed_files(tools)).crates {
            let (passed, said) = Self::crate_at(&tools.join("..").join(dir), tmp);
            if !passed {
                bad.push(format!("cargo fmt --check fails in {dir}:\n{said}"));
            }
        }
        (bad.is_empty(), bad.join("\n"))
    }

    pub fn crate_at(folder: &Path, tmp: Option<&Path>) -> (bool, String) {
        let mut cargo = Command::new(Program::cargo_of_env());
        cargo
            .args(["fmt", "--check", "--manifest-path"])
            .arg(folder.join("Cargo.toml"));
        Check::command(&mut cargo, tmp)
    }
}
