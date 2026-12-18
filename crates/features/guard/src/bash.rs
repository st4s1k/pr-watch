use crate::builds::{self, BuildCall};
use crate::gitcall::GitCall;
use crate::keptoff::KeptOff;
use crate::pass::Pass;
use crate::prwcall::PrwCall;
use crate::rows::Rows;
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
        let programs = Rows::read_programs().join(", ");
        format!(
            "{program} is not one of this session's commands.{instead} Use `{}` with the words of your list, {git}, {programs}, rm of a file git tracks in a plan session{}.",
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
        let build = BuildCall {
            call,
            words: &self.words,
        };
        if name == "git" {
            return GitCall::of(call, args).check();
        }
        if name == "python3" && !(limits.spec.builds && builds::starts_build(name, args)) {
            if limits.spec.builds || limits.kind == Kind::Plan {
                return build.cloudbeaver().map(|()| Pass::Plain);
            }
            return Err(Error::KeptOff(self.not_yours(name)));
        }
        if name == "dotnet" && !limits.spec.builds {
            return Err(Error::KeptOff(self.not_yours(name)));
        }
        if name == "rm" {
            if limits.spec.builds {
                return build.rm().map(|()| Pass::Plain);
            }
            if limits.kind == Kind::Plan {
                return build.plan_rm().map(|()| Pass::Plain);
            }
        }
        if let Some(result) = Rows::eval(call, name, args, self.words.expandable()) {
            return result.map(|()| Pass::Plain);
        }
        if limits.spec.builds {
            return build
                .check()
                .map_err(|why| {
                    why.unwrap_or_else(|| Error::UnknownProgram {
                        program: name.to_string(),
                        message: self.not_yours(name),
                    })
                })
                .map(|()| Pass::Heavy);
        }
        Err(Error::UnknownProgram {
            program: name.to_string(),
            message: self.not_yours(name),
        })
    }
}

#[cfg(test)]
#[path = "tests/bash.rs"]
mod tests;
