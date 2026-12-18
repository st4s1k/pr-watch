use std::path::Path;

use crate::limits::{expand, resolve};
use crate::search::Search;
use crate::tools::ToolCall;
use crate::Error;

pub const READS: [&str; 11] = [
    "ls", "cat", "head", "tail", "wc", "grep", "rg", "find", "diff", "stat", "tree",
];
const DENIED: [&str; 19] = [
    "--pre",
    "--filter",
    "--view",
    "--query",
    "-Q",
    "--save-config",
    "--config",
    "---",
    "-exec",
    "-ok",
    "-delete",
    "-rm",
    "-fprint",
    "-fls",
    "--hostname-bin",
    "--from-file",
    "--to-file",
    "--files0-from",
    "--ignore-file",
];

pub const CHECKS: [&str; 7] = [
    "pgrep",
    "ps",
    "bash -n",
    "sed -n",
    "kubectl kustomize",
    "javap",
    "date",
];

const DATE_ONLY: &str = "date runs only with -u, -j, -r <epoch>, and +<format>";

fn date_epoch(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

const JAVAP_ONLY: &str = "javap runs only with read flags, -cp <jar under ~/.m2>, and class names";

fn javap_flag(arg: &str) -> bool {
    matches!(
        arg,
        "-v" | "-verbose"
            | "-l"
            | "-public"
            | "-protected"
            | "-package"
            | "-p"
            | "-private"
            | "-c"
            | "-s"
            | "-constants"
            | "-sysinfo"
    ) || arg
        .strip_prefix('-')
        .is_some_and(|flags| !flags.is_empty() && flags.chars().all(|c| "vlpcs".contains(c)))
}

fn class_name(arg: &str) -> bool {
    !arg.is_empty()
        && !arg.starts_with(['-', '@'])
        && !arg.contains(['/', '\\'])
        && !arg.contains("..")
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._$".contains(c))
}

fn classpath_ok(value: &str, call: &ToolCall<'_>) -> bool {
    let m2 = resolve(&expand("~/.m2"), Path::new("/"));
    !value.is_empty()
        && value.split(':').all(|entry| {
            !entry.is_empty()
                && !entry.split(['/', '\\']).any(|part| part == "..")
                && (call.limits.may_read(entry, &call.cwd)
                    || (Path::new(entry)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
                        && resolve(&expand(entry), &call.cwd).starts_with(&m2)))
        })
}

const PS_ONLY: &str = "ps runs only with -o <fields>, -O <fields>, -p <pids>, -a, -x, -w";

fn ps_fields(list: &str) -> bool {
    !list.is_empty()
        && list.split(',').all(|part| {
            let (name, header) = part.split_once('=').unwrap_or((part, ""));
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_lowercase() || c == '%')
                && header.chars().all(|c| c.is_ascii_alphanumeric())
        })
}

fn ps_pids(list: &str) -> bool {
    !list.is_empty()
        && list
            .split(',')
            .all(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
}

fn address(text: &str) -> Option<&str> {
    if let Some(inner) = text.strip_prefix('/') {
        return inner.find('/').map(|end| &inner[end + 1..]);
    }
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() < text.len() {
        Some(rest)
    } else {
        text.strip_prefix('$')
    }
}

fn prints_clause(clause: &str) -> bool {
    let Some(rest) = address(clause) else {
        return clause == "p";
    };
    match rest.strip_prefix(',') {
        Some(second) => address(second) == Some("p"),
        None => rest == "p" || rest == "=",
    }
}

fn prints_only(script: &str) -> bool {
    !script.is_empty() && !script.contains(['\\', '\n']) && script.split(';').all(prints_clause)
}

pub const SED_ONLY: &str = "sed runs only as sed -n 'N,Mp' <file> (print lines) or sed -n '/text/=' <file> (line numbers) in your folders";

const LOOK_ONLY: [&str; 3] = [
    "~/.m2/settings.xml",
    "/var/run/docker.sock",
    "~/.docker/run/docker.sock",
];

pub fn is_read(program: &str) -> bool {
    READS.contains(&program)
}

const LOAD_NONE: &str = "LoadRestrictionsNone";

pub(crate) struct ReadCall<'a> {
    pub(crate) call: &'a ToolCall<'a>,
    pub(crate) name: &'a str,
    pub(crate) args: &'a [String],
    pub(crate) expandable: &'a [String],
}

impl ReadCall<'_> {
    pub(crate) fn pgrep(&self) -> Result<(), Error> {
        let args = self.args;
        let flags_ok = args
            .iter()
            .filter_map(|arg| arg.strip_prefix('-'))
            .all(|flags| !flags.is_empty() && flags.chars().all(|flag| "fla".contains(flag)));
        if flags_ok && args.iter().filter(|arg| !arg.starts_with('-')).count() == 1 {
            Ok(())
        } else {
            Err("pgrep runs only with -f, -l, -a and one pattern".into())
        }
    }

    pub(crate) fn ps(&self) -> Result<(), Error> {
        let mut args = self.args.iter();
        while let Some(arg) = args.next() {
            let ok = match arg.as_str() {
                "-o" | "-O" => args.next().is_some_and(|list| ps_fields(list)),
                "-p" => args.next().is_some_and(|list| ps_pids(list)),
                flags => flags
                    .strip_prefix('-')
                    .is_some_and(|f| !f.is_empty() && f.chars().all(|c| "axw".contains(c))),
            };
            if !ok {
                return Err(PS_ONLY.into());
            }
        }
        Ok(())
    }

    pub(crate) fn syntax(&self) -> Result<(), Error> {
        match self.args {
            [flag, path]
                if flag == "-n"
                    && !path.split(['/', '\\']).any(|part| part == "..")
                    && self.call.limits.may_write(path, &self.call.cwd) =>
            {
                Ok(())
            }
            _ => {
                let tracked = if self.call.limits.spec.scripts {
                    ", or bash <script git tracks>"
                } else {
                    ""
                };
                Err(Error::Refused(format!(
                    "bash runs only as bash -n <script>{tracked} in your folder"
                )))
            }
        }
    }

    pub(crate) fn kustomize(&self) -> Result<(), Error> {
        let (sub, usage) = match self.name {
            "kustomize" => ("build", "kustomize build"),
            _ => ("kustomize", "kubectl kustomize"),
        };
        let refusal = || {
            Error::from(format!(
                "{} runs only as {usage} [--load-restrictor LoadRestrictionsNone] [<dir>] in your folder",
                self.name
            ))
        };
        let [first, rest @ ..] = self.args else {
            return Err(refusal());
        };
        if first != sub {
            return Err(refusal());
        }
        let rest = match rest {
            [flag, value, tail @ ..] if flag == "--load-restrictor" && value == LOAD_NONE => tail,
            [flag, tail @ ..] if flag.strip_prefix("--load-restrictor=") == Some(LOAD_NONE) => tail,
            _ => rest,
        };
        let dir = match rest {
            [] => ".",
            [dir] => dir.as_str(),
            _ => return Err(refusal()),
        };
        if !dir.starts_with('-')
            && !dir.contains("://")
            && !dir.contains("git::")
            && !dir.split(['/', '\\']).any(|part| part == "..")
            && self.call.limits.may_write(dir, &self.call.cwd)
        {
            Ok(())
        } else {
            Err(refusal())
        }
    }

    pub(crate) fn javap(&self) -> Result<(), Error> {
        if !self.call.limits.may_read(".", &self.call.cwd) {
            return Err(JAVAP_ONLY.into());
        }
        let mut args = self.args.iter();
        let mut classes = 0usize;
        while let Some(arg) = args.next() {
            if let Some(cp) = arg.strip_prefix("--class-path=") {
                if !classpath_ok(cp, self.call) {
                    return Err(JAVAP_ONLY.into());
                }
                continue;
            }
            if matches!(arg.as_str(), "-cp" | "-classpath" | "--class-path") {
                match args.next() {
                    Some(cp) if classpath_ok(cp, self.call) => continue,
                    _ => return Err(JAVAP_ONLY.into()),
                }
            }
            if javap_flag(arg) {
                continue;
            }
            if class_name(arg) {
                classes += 1;
                continue;
            }
            return Err(JAVAP_ONLY.into());
        }
        if classes == 0 {
            return Err(JAVAP_ONLY.into());
        }
        Ok(())
    }

    pub(crate) fn date(&self) -> Result<(), Error> {
        let mut args = self.args.iter();
        let mut format = false;
        while let Some(arg) = args.next() {
            if arg.starts_with('+') {
                if format {
                    return Err(DATE_ONLY.into());
                }
                format = true;
                continue;
            }
            let ok = match arg.as_str() {
                "-r" => args.next().is_some_and(|epoch| date_epoch(epoch)),
                "--utc" | "--universal" => true,
                flags => flags
                    .strip_prefix('-')
                    .is_some_and(|f| !f.is_empty() && f.chars().all(|c| "uj".contains(c))),
            };
            if !ok {
                return Err(DATE_ONLY.into());
            }
        }
        Ok(())
    }

    pub(crate) fn sed_files(args: &[String]) -> Option<&[String]> {
        match args {
            [flag, script, files @ ..]
                if flag == "-n"
                    && prints_only(script)
                    && !files.is_empty()
                    && !files.iter().any(|file| file.starts_with('-')) =>
            {
                Some(files)
            }
            _ => None,
        }
    }

    pub(crate) fn check(&self) -> Result<(), Error> {
        let ToolCall {
            limits,
            cwd,
            session,
            ..
        } = self.call;
        let (program, args) = (self.name, self.args);
        if let Some(option) = args
            .iter()
            .find(|arg| DENIED.iter().any(|denied| arg.starts_with(denied)))
        {
            return Err(Error::Refused(format!(
                "{option} can run a command or write a file; leave it out"
            )));
        }
        if !limits.may_read(".", cwd) {
            return Err(Error::Refused(format!(
                "{program} runs only in your own folders"
            )));
        }
        let paths = match Search::of(program) {
            Some(search) => search.paths(args, self.expandable),
            None => args.iter().map(String::as_str).collect(),
        };
        let outside = paths.into_iter().find(|arg| {
            let far = arg.starts_with(['/', '~'])
                || Path::new(arg).is_absolute()
                || arg.split(['/', '\\']).any(|part| part == "..");
            let on_disk = cwd.join(expand(arg)).symlink_metadata().is_ok();
            let look = limits.spec.builds
                && ["ls", "stat"].contains(&program)
                && LOOK_ONLY.iter().any(|path| expand(path) == expand(arg));
            (far || on_disk)
                && !look
                && !limits.may_read(arg, cwd)
                && !limits.is_own_tool_output(arg, cwd, session.as_ref())
        });
        match outside {
            Some(path) => Err(limits.outside_read(path, cwd)),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "tests/reads.rs"]
mod tests;
