use crate::limits::expand;
use crate::tools::ToolCall;
use crate::Error;

const CLOUDBEAVER_SCRIPT: &str = "~/.claude/skills/ticket-workflow/cloudbeaver-query.py";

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
    if !program.contains('/')
        || program.starts_with('/')
        || program.starts_with('~')
        || program.contains('\\')
    {
        return false;
    }
    let mut parts = program.split('/');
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

pub(crate) struct BuildCall<'a> {
    pub(crate) call: &'a ToolCall<'a>,
    pub(crate) words: &'a [String],
}

impl BuildCall<'_> {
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
            Err(Error::KeptOff(
                "rm runs only as rm -r, -f or -rf on paths inside a target/ folder of your folders. Elsewhere use git rm. A new file is git added first. A temporary file goes in your session's scratchpad".into(),
            ))
        }
    }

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
            _ => {
                let spec = self.call.limits.spec;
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
                    "python3 runs only as python3 -I {CLOUDBEAVER_SCRIPT} <connection id> \"select ...\"{tracked}{pytest}"
                )))
            }
        }
    }

    pub(crate) fn docker(&self) -> Result<(), Error> {
        if self.docker_read() {
            Ok(())
        } else {
            Err(Error::KeptOff(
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

    pub(crate) fn check(&self) -> Result<(), Option<Error>> {
        let (program, args) = self.words.split_first().ok_or(None)?;
        if !starts_build(program, args) {
            return Err(None);
        }
        if let Some(step) = args
            .iter()
            .find(|arg| NEVER.contains(&arg.split(':').next().unwrap_or(arg.as_str())))
        {
            return Err(Some(Error::Refused(format!(
                "{step} ships the build; PR Watch does that"
            ))));
        }
        let target = if own_script(program) { program } else { "." };
        if !self.call.limits.may_write(target, &self.call.cwd) {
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
