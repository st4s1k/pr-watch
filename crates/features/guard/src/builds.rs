//! The repo's own build and test commands, for the kinds that build. A table, one row per tool; a step that ships the
//! build (`deploy`, `publish`, `release`) is never allowed.
use crate::tools::ToolCall;
use crate::Error;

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

/// True when `program` run with `args` is a build or a test run of the table, wherever it runs.
pub fn starts_build<S: AsRef<str>>(program: &str, args: &[S]) -> bool {
    let Some((_, starts)) = BUILDS.iter().find(|(name, _)| *name == program) else {
        return false;
    };
    let word = |at: usize| args.get(at).map_or("", AsRef::as_ref);
    let python = program.starts_with("python");
    (starts.is_empty() || starts.contains(&word(0))) && (!python || word(1) == "pytest")
}

/// A command of the words of a Bash call that may be a build: the program and the words after it.
pub(crate) struct BuildCall<'a> {
    pub(crate) call: &'a ToolCall<'a>,
    pub(crate) words: &'a [String],
}

impl BuildCall<'_> {
    /// `docker info` and `docker version` only read the daemon's state, with the `--format` option and its template.
    /// Light: no wait for a loaded computer.
    pub(crate) fn docker(&self) -> Result<(), Error> {
        if self.docker_read() {
            Ok(())
        } else {
            Err(Error::Refused(
                "docker runs only as docker info or docker version (with --format)".into(),
            ))
        }
    }

    fn docker_read(&self) -> bool {
        match self.words.get(1..) {
            Some([word, rest @ ..]) if word == "info" || word == "version" => match rest {
                [] => true,
                [flag, template] => (flag == "--format" || flag == "-f") && !template.is_empty(),
                _ => false,
            },
            _ => false,
        }
    }

    /// `Ok` when the words are a build in a folder of the session; `Err(None)` when it is no build at all.
    pub(crate) fn check(&self) -> Result<(), Option<Error>> {
        let (program, args) = self.words.split_first().ok_or(None)?;
        if !starts_build(program, args) {
            return Err(None);
        }
        if let Some(step) = args.iter().find(|arg| NEVER.contains(&arg.as_str())) {
            return Err(Some(Error::Refused(format!(
                "{step} ships the build; PR Watch does that"
            ))));
        }
        if !self.call.limits.may_write(".", &self.call.cwd) {
            return Err(Some(Error::Refused(format!(
                "{program} runs only in your own folder"
            ))));
        }
        Ok(())
    }
}
