use super::Check;
use crate::program::Program;
use crate::ship::cargo::Checks;
use crate::ship::lints::Lints;
use std::path::Path;
use std::process::Command;

pub struct LintTests;

impl LintTests {
    pub fn run(tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        let mut bad: Vec<String> = vec![];
        for dir in Checks::of(&Check::changed_files(tools)).crates {
            let folder = tools.join("..").join(dir);
            let mut cargo = Command::new(Program::cargo_of_env());
            cargo
                .args(Lints::ARGS)
                .arg("--manifest-path")
                .arg(folder.join("Cargo.toml"));
            let (passed, output) = Check::command(&mut cargo, tmp);
            bad.extend(Lints::of(&folder).verdict(&output, passed));
        }
        (bad.is_empty(), bad.join("\n"))
    }
}
