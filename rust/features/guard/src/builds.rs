//! The repo's own build and test commands, for the kinds that build. A table, one row per tool; a step that ships the
//! build (`deploy`, `publish`, `release`) is never allowed.
use std::path::Path;

use crate::limits::Limits;

/// (the program, the first words after it that make it a build: none means any)
const BUILDS: [(&str, &[&str]); 15] = [
    ("mvn", &[]),
    ("./mvnw", &[]),
    ("gradle", &[]),
    ("./gradlew", &[]),
    ("npm", &["test", "run", "ci"]),
    ("yarn", &["test", "run", "install"]),
    ("pnpm", &["test", "run", "install"]),
    ("make", &[]),
    ("go", &["build", "test", "vet"]),
    ("cargo", &["build", "test", "check", "clippy", "fmt"]),
    ("pytest", &[]),
    ("python3", &["-m"]),
    ("python", &["-m"]),
    ("tox", &[]),
    ("npx", &["tsc", "vitest", "jest"]),
];
const NEVER: [&str; 3] = ["deploy", "publish", "release"];

/// A script of the repo that is a build tool: the only program with a path the guard knows.
pub fn own_script(program: &str) -> bool {
    BUILDS
        .iter()
        .any(|(name, _)| *name == program && name.starts_with("./"))
}

/// `Ok` when `words` is a build in a folder of the session; `Err(None)` when it is no build at all.
pub fn check(words: &[String], cwd: &Path, limits: &Limits) -> Result<(), Option<String>> {
    let (program, args) = words.split_first().ok_or(None)?;
    let (_, starts) = BUILDS
        .iter()
        .find(|(name, _)| name == program)
        .ok_or(None)?;
    let first = args.first().map(String::as_str).unwrap_or("");
    let pytest = program.starts_with("python") && args.get(1).map(String::as_str) == Some("pytest");
    if !starts.is_empty() && !starts.contains(&first) || program.starts_with("python") && !pytest {
        return Err(None);
    }
    if let Some(step) = args.iter().find(|arg| NEVER.contains(&arg.as_str())) {
        return Err(Some(format!("{step} ships the build; PR Watch does that")));
    }
    if !limits.may_write(".", cwd) {
        return Err(Some(format!("{program} runs only in your own folder")));
    }
    Ok(())
}
