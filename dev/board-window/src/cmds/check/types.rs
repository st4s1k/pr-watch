use super::Check;
use crate::cmds::claudemod::{ClaudeMod, TypesGiven};
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

pub struct TypesTests;

impl TypesTests {
    pub fn run(tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        let mut errors = String::new();
        for claude_mod in ClaudeMod::all(tools) {
            let (passed, said) = Self::of_mod(&claude_mod, tmp);
            if !passed {
                let _ = writeln!(errors, "{}:", claude_mod.name);
                for line in Check::tail(&said) {
                    let _ = writeln!(errors, "{line}");
                }
            }
        }
        (errors.is_empty(), errors)
    }

    fn of_mod(claude_mod: &ClaudeMod, tmp: Option<&Path>) -> (bool, String) {
        match claude_mod.give_types() {
            Err(why) => {
                return (
                    false,
                    format!("the repo's copy of the types could not be written: {why}"),
                )
            }
            Ok(TypesGiven::Copied { from_claude_code }) => println!(
                "      types: none from Claude Code in {}; the repo's copy, from Claude Code {}",
                claude_mod.name,
                from_claude_code.as_deref().unwrap_or("?")
            ),
            Ok(TypesGiven::AlreadyThere | TypesGiven::NoCopy) => {}
        }
        let mut tsc = Command::new("tsc");
        tsc.arg("-p").arg(&claude_mod.folder).arg("--noEmit");
        Check::command(&mut tsc, tmp)
    }
}
