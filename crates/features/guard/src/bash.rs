use crate::builds::{self, BuildCall};
use crate::gitcall::GitCall;
use crate::keptoff::KeptOff;
use crate::pass::Pass;
use crate::prwcall::PrwCall;
use crate::reads::{self, ReadCall};
use crate::scripts::Scripts;
use crate::shell::Words;
use crate::tools::ToolCall;
use crate::Error;
use prw_core::session::{Kind, Tool};

pub(crate) struct BashCall<'a> {
    pub(crate) call: &'a ToolCall<'a>,
    pub(crate) words: Words,
}

impl BashCall<'_> {
    fn not_yours(&self, program: &str) -> String {
        let spec = &self.call.limits.spec;
        let git = if spec.git_writes.is_empty() {
            "git reads".to_string()
        } else {
            format!("git reads and git {}", spec.git_writes.join(", "))
        };
        let instead = match program {
            "mv" | "rm" if spec.git_writes.contains(&program) => {
                format!(" Use git {program}. A new file is git added first.")
            }
            _ => String::new(),
        };
        format!(
            "{program} is not one of this session's commands.{instead} Use `{}` with the words of your list, {git}, grep, rg, find, ls, cat, pwd, pgrep -fl, ps -o <fields> -p <pid>, bash -n, sed -n, kubectl kustomize or kustomize build (one flag: --load-restrictor LoadRestrictionsNone), rm of a file git tracks in a plan session, javap, date{}.",
            self.call.limits.kind.binary(),
            if spec.builds {
                " and the repo's own build and test commands"
            } else {
                ""
            }
        )
    }

    pub(crate) fn check(&self) -> Result<Pass, Error> {
        let call = self.call;
        let limits = call.limits;
        let Some((program, args)) = self.words.split_first() else {
            return Ok(Pass::Plain);
        };
        let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
        let base = name.strip_suffix(".exe").unwrap_or(name);
        if base == limits.kind.binary() {
            return PrwCall {
                program,
                args,
                call,
            }
            .check()
            .map(|()| Pass::Plain);
        }
        if Tool::parse(base).is_some() || base == "prw" {
            return Err(Error::NoGap(format!(
                "run `{}`, not `{base}`, in a {} session",
                limits.kind.binary(),
                limits.kind.word()
            )));
        }
        let scripts = Scripts(call);
        if program.contains('/') && !builds::own_script(program) {
            if let Some(form) = scripts.form_for(program) {
                return Err(Error::NoGap(format!(
                    "name the program, not a path: run it as {form}"
                )));
            }
            return Err(Error::Refused(format!(
                "name the program, not a path ({program})"
            )));
        }
        if let Some(line) = KeptOff::line(name) {
            return Err(Error::KeptOff(line.into()));
        }
        if scripts.runs(&self.words) {
            return Ok(Pass::Plain);
        }
        let reading = |name, args| ReadCall {
            call,
            name,
            args,
            expandable: self.words.expandable(),
        };
        let build = BuildCall {
            call,
            words: &self.words,
        };
        match name {
            "git" => GitCall::of(call, args).check(),
            "pgrep" => reading("pgrep", args).pgrep().map(|()| Pass::Plain),
            "ps" => reading("ps", args).ps().map(|()| Pass::Plain),
            "sed" => {
                if args.iter().any(|arg| {
                    arg == "-i"
                        || arg.starts_with("-i")
                        || arg == "--in-place"
                        || arg.starts_with("--in-place=")
                }) {
                    return Err(Error::KeptOff(KeptOff::SED_IN_PLACE.into()));
                }
                let files = ReadCall::sed_files(args).ok_or_else(|| reads::SED_ONLY.to_string())?;
                reading("sed", files).check().map(|()| Pass::Plain)
            }
            "docker" if limits.spec.builds => build.docker().map(|()| Pass::Plain),
            "python3" if !(limits.spec.builds && builds::starts_build(name, args)) => {
                if limits.spec.builds || limits.kind == Kind::Plan {
                    build.cloudbeaver().map(|()| Pass::Plain)
                } else {
                    Err(Error::KeptOff(self.not_yours(name)))
                }
            }
            "dotnet" if !limits.spec.builds => Err(Error::KeptOff(self.not_yours(name))),
            "rm" if limits.spec.builds => build.rm().map(|()| Pass::Plain),
            "rm" if limits.kind == Kind::Plan => build.plan_rm().map(|()| Pass::Plain),
            "bash" => reading("bash", args).syntax().map(|()| Pass::Plain),
            "kubectl" | "kustomize" => reading(name, args).kustomize().map(|()| Pass::Plain),
            "javap" => reading("javap", args).javap().map(|()| Pass::Plain),
            "date" => reading("date", args).date().map(|()| Pass::Plain),
            "pwd" if args.is_empty() => Ok(Pass::Plain),
            _ if reads::is_read(name) => reading(name, args).check().map(|()| Pass::Plain),
            _ if limits.spec.builds => build
                .check()
                .map_err(|why| {
                    why.unwrap_or_else(|| Error::UnknownProgram {
                        program: name.to_string(),
                        message: self.not_yours(name),
                    })
                })
                .map(|()| Pass::Heavy),
            _ => Err(Error::UnknownProgram {
                program: name.to_string(),
                message: self.not_yours(name),
            }),
        }
    }
}

#[cfg(test)]
#[path = "tests/bash.rs"]
mod tests;
