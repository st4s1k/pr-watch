//! The repo's own build and test commands, for the kinds that build. A table, one row per tool; a step that ships the
//! build (`deploy`, `publish`, `release`) is never allowed.
use crate::limits::expand;
use crate::tools::ToolCall;
use crate::Error;

/// The team skill's CloudBeaver query script, beside its `TEAM.md`: it refuses anything but a SELECT.
const CLOUDBEAVER_SCRIPT: &str = "~/.claude/skills/ticket-workflow/cloudbeaver-query.py";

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

/// The words after `docker inspect`: one or more image names, with `--format`/`-f` and its template anywhere.
fn inspect_ok(words: &[String]) -> bool {
    let mut images = 0;
    let mut rest = words.iter();
    while let Some(word) = rest.next() {
        if word == "--format" || word == "-f" {
            if rest.next().is_none_or(String::is_empty) {
                return false;
            }
        } else if word.starts_with('-') || word.is_empty() {
            return false;
        } else {
            images += 1;
        }
    }
    images > 0
}

/// A command of the words of a Bash call that may be a build: the program and the words after it.
pub(crate) struct BuildCall<'a> {
    pub(crate) call: &'a ToolCall<'a>,
    pub(crate) words: &'a [String],
}

impl BuildCall<'_> {
    /// `rm -r`, `rm -f` or `rm -rf` only on paths inside a `target/` folder of a folder the session may write, never
    /// through `..`: a build clears its own output.
    pub(crate) fn rm(&self) -> Result<(), Error> {
        let ToolCall { limits, cwd, .. } = self.call;
        let (flags, paths): (Vec<_>, Vec<_>) = self.words[1..]
            .iter()
            .partition(|word| word.starts_with('-'));
        let flags_ok = flags
            .iter()
            .all(|flag| flag.len() > 1 && flag[1..].chars().all(|c| c == 'r' || c == 'f'));
        let inside_target = |path: &&String| {
            let parts: Vec<&str> = path.split(['/', '\\']).collect();
            !parts.contains(&"..")
                && parts.iter().rev().skip(1).any(|part| *part == "target")
                && limits.may_write(path, cwd)
        };
        if flags_ok && !flags.is_empty() && !paths.is_empty() && paths.iter().all(inside_target) {
            Ok(())
        } else {
            Err(Error::Refused(
                "rm runs only as rm -r, -f or -rf on paths inside a target/ folder of your folders. Elsewhere use git rm. A new file is git added first."
                    .into(),
            ))
        }
    }

    /// `python3 -I <the team skill's CloudBeaver script> <connection id> <query>...`: that one script, no other flag.
    pub(crate) fn cloudbeaver(&self) -> Result<(), Error> {
        let script = expand(CLOUDBEAVER_SCRIPT);
        match self.words {
            [python, flag, path, connection, queries @ ..]
                if python == "python3"
                    && flag == "-I"
                    && expand(path) == script
                    && !connection.starts_with('-')
                    && !queries.is_empty()
                    && queries.iter().all(|query| !query.is_empty()) =>
            {
                Ok(())
            }
            _ => Err(Error::Refused(format!(
                "python3 runs only as python3 -I {CLOUDBEAVER_SCRIPT} <connection id> \"select ...\", or python3 -m pytest"
            ))),
        }
    }

    /// `docker info` and `docker version` only read the daemon's state; `docker inspect` and `docker image inspect`
    /// look at local images. Each takes the `--format` option and its template. Light: no wait for a loaded computer.
    pub(crate) fn docker(&self) -> Result<(), Error> {
        if self.docker_read() {
            Ok(())
        } else {
            Err(Error::Refused(
                "docker runs only as docker info, docker version, docker inspect or docker image inspect (with --format)".into(),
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
            Some([word, rest @ ..]) if word == "inspect" => inspect_ok(rest),
            Some([word, sub, rest @ ..]) if word == "image" && sub == "inspect" => inspect_ok(rest),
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
