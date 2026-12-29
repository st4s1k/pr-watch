use prw_core::session::Kind;
use prw_types::hostpath::HostPath;

use crate::limits::{expand, skills_dir};
use crate::tools::ToolCall;
use crate::Error;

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

pub fn own_script(program: &str) -> bool {
    if !program.contains('/') || program.starts_with('~') || program.contains('\\') {
        return false;
    }
    let rest = program.strip_prefix('/').unwrap_or(program);
    let mut parts = rest.split('/');
    let Some(file) = parts.next_back() else {
        return false;
    };
    if parts.any(|part| part.is_empty() || part == "..") {
        return false;
    }
    BUILDS
        .iter()
        .any(|(name, _)| name.strip_prefix("./") == Some(file))
}

pub fn starts_build<S: AsRef<str>>(program: &str, args: &[S]) -> bool {
    let starts = if own_script(program) {
        &[][..]
    } else if let Some((_, starts)) = BUILDS.iter().find(|(name, _)| *name == program) {
        starts
    } else {
        return false;
    };
    let word = |at: usize| args.get(at).map_or("", AsRef::as_ref);
    let python = program.starts_with("python");
    (starts.is_empty() || starts.contains(&word(0))) && (!python || word(1) == "pytest")
}

fn ships_the_build(arg: &str) -> bool {
    let named_plugin = |part: &str| {
        part.strip_prefix("maven-")
            .and_then(|rest| rest.strip_suffix("-plugin"))
            .or_else(|| part.strip_suffix("-maven-plugin"))
            .is_some_and(|word| NEVER.contains(&word))
    };
    !arg.starts_with('-')
        && arg
            .split(':')
            .any(|part| NEVER.contains(&part) || named_plugin(part))
}

pub(crate) struct BuildCall<'a> {
    pub(crate) call: &'a ToolCall<'a>,
    pub(crate) words: &'a [String],
}

impl BuildCall<'_> {
    pub(crate) fn plan_rm(&self) -> Result<(), Error> {
        let ToolCall { limits, cwd, .. } = self.call;
        let paths = &self.words[1..];
        let each_ok = |path: &String| {
            !path.starts_with('-')
                && !path.contains(['*', '?', '['])
                && !path.split(['/', '\\']).any(|part| part == "..")
                && limits.may_write(path, cwd)
                && limits.is_tracked(path, cwd)
        };
        if !paths.is_empty() && paths.iter().all(each_ok) {
            Ok(())
        } else {
            Err(Error::KeptOff(
                "rm runs only on a file git tracks inside your checkout, with no flag or glob; git restore brings it back".into(),
            ))
        }
    }

    pub(crate) fn cloudbeaver(&self) -> Result<(), Error> {
        let script = skills_dir().join("ticket-workflow/cloudbeaver-query.py");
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
            _ => {
                let limits = self.call.limits;
                let shown = HostPath::short_home(&script);
                if limits.kind == Kind::Plan {
                    return Err(Error::KeptOff(format!(
                        "in a plan session, python3 runs only as python3 -I {shown} <connection id> \"select ...\"; build, fix and check sessions run tracked repo scripts as python3 -I <script>"
                    )));
                }
                let spec = limits.spec;
                let tracked = if spec.scripts {
                    ", python3 -I <script git tracks in your folder>"
                } else {
                    ""
                };
                let pytest = if spec.builds {
                    ", or python3 -m pytest"
                } else {
                    ""
                };
                Err(Error::KeptOff(format!(
                    "python3 runs only as python3 -I {shown} <connection id> \"select ...\"{tracked}{pytest}"
                )))
            }
        }
    }

    pub(crate) fn check(&self) -> Result<(), Option<Error>> {
        let (program, args) = self.words.split_first().ok_or(None)?;
        if !starts_build(program, args) {
            return Err(None);
        }
        if let Some(step) = args.iter().find(|arg| ships_the_build(arg)) {
            return Err(Some(Error::Refused(format!(
                "{step} ships the build; PR Watch does that"
            ))));
        }
        if ToolCall::is_under_git(&self.call.cwd) {
            return Err(Some(Error::KeptOff(
                "cannot run build commands under .git".into(),
            )));
        }
        let allowed = if own_script(program) {
            self.call.limits.in_own_folder(program, &self.call.cwd)
        } else {
            self.call.limits.may_write(".", &self.call.cwd)
        };
        if !allowed {
            return Err(Some(Error::Refused(format!(
                "{program} runs only in your own folder"
            ))));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/builds.rs"]
mod tests;
