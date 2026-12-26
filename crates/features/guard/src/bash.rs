use crate::builds::{self, BuildCall};
use crate::findexec::FindCall;
use crate::gitcall::GitCall;
use crate::keptoff::KeptOff;
use crate::pass::Pass;
use crate::prwcall::PrwCall;
use crate::rows::Rows;
use crate::scripts::Scripts;
use crate::shell::{Redirect, SimpleCommand};
use crate::tools::ToolCall;
use crate::Error;
use prw_action::action::Word;
use prw_core::session::{Kind, Tool};

pub(crate) struct BashCall<'a> {
    pub(crate) call: &'a ToolCall<'a>,
    pub(crate) parts: &'a [SimpleCommand],
    pub(crate) depth: usize,
}

impl BashCall<'_> {
    pub(crate) fn check_nested(
        call: &ToolCall<'_>,
        cmd: &SimpleCommand,
        depth: usize,
    ) -> Result<(), Error> {
        BashCall {
            call,
            parts: std::slice::from_ref(cmd),
            depth,
        }
        .check()
        .map(|_| ())
    }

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
            "{program} is not one of this session's commands.{instead} Use `{}` with the words of your list, {git}, {programs}, cp, mkdir, touch, tee, rm of an allowed temp/target or plan-tracked file{}.",
            self.call.limits.kind.binary(),
            if spec.builds {
                " and the repo's own build and test commands"
            } else {
                ""
            }
        )
    }

    pub(crate) fn check(&self) -> Result<Pass, Error> {
        let mut combined = Pass::Allowed;
        let mut worst: Option<(u8, String, Error)> = None;
        for part in self.parts {
            match self.check_part(part) {
                Ok(pass) => {
                    if pass == Pass::Heavy {
                        combined = Pass::Heavy;
                    } else if pass == Pass::Lent
                        && self.parts.len() == 1
                        && part.redirects.is_empty()
                    {
                        combined = Pass::Lent;
                    }
                }
                Err(err) => {
                    let rank = error_rank(&err);
                    let label = part_label(part);
                    let take = worst.as_ref().is_none_or(|(best, _, _)| rank > *best);
                    if take {
                        worst = Some((rank, label, err));
                    }
                }
            }
        }
        match worst {
            None => Ok(combined),
            Some((_, label, err)) => {
                if self.parts.len() > 1 {
                    Err(label_error(err, &label))
                } else {
                    Err(err)
                }
            }
        }
    }

    fn check_part(&self, part: &SimpleCommand) -> Result<Pass, Error> {
        for redirect in &part.redirects {
            match redirect {
                Redirect::Read(path) => self.call.read(path)?,
                Redirect::Write(path) => {
                    if path != "/dev/null" {
                        self.call.write(path)?;
                    }
                }
                Redirect::DupStderrToStdout | Redirect::HeredocQuoted => {}
            }
        }
        self.check_words(part)
    }

    fn check_words(&self, part: &SimpleCommand) -> Result<Pass, Error> {
        let call = self.call;
        let limits = call.limits;
        let Some((first, args)) = part.words.split_first() else {
            return Ok(Pass::Plain);
        };
        let program = first.text.as_str();
        let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
        let base = name.strip_suffix(".exe").unwrap_or(name);
        let texts = part.texts();
        let arg_texts = &texts[1..];
        if base == limits.kind.binary() {
            if call.read_only {
                return Err(Error::Refused(
                    "find -exec runs only read-only commands".into(),
                ));
            }
            return PrwCall {
                program,
                args: arg_texts,
                call,
            }
            .check()
            .map(|()| Pass::Plain);
        }
        if Tool::is_own_program(base) {
            return Err(Error::NoGap(format!(
                "run `{}`, not `{base}`, in a {} session",
                limits.kind.binary(),
                limits.kind.word()
            )));
        }
        let scripts = Scripts(call);
        if program.contains(['/', '\\']) && !builds::own_script(program) {
            if let Some(form) = scripts.form_for(program) {
                return Err(Error::NoGap(format!(
                    "name the program, not a path: run it as {form}"
                )));
            }
            return Err(Error::Refused(format!(
                "name the program, not a path ({program})"
            )));
        }
        if base == "xargs" {
            return Err(Error::KeptOff(
                "xargs takes paths from stdin so they cannot be verified; use find -exec ... +"
                    .into(),
            ));
        }
        if base == "sleep" {
            let msg = if crate::kinds::has_word(limits.kind, Word::WaitBuild) {
                format!(
                    "sleeping is kept off; wait for a build with `{} wait-build`",
                    limits.kind.binary()
                )
            } else {
                "sleeping is kept off".into()
            };
            return Err(Error::KeptOff(msg));
        }
        if let Some(line) = KeptOff::line(name) {
            return Err(Error::KeptOff(line.into()));
        }
        if scripts.runs(&texts) {
            if call.read_only {
                return Err(Error::Refused(
                    "find -exec runs only read-only commands".into(),
                ));
            }
            return Ok(Pass::Plain);
        }
        if name == "git" {
            return GitCall::of(call, args).check();
        }
        self.check_program(call, &texts, args, name)
    }

    fn check_program(
        &self,
        call: &ToolCall<'_>,
        texts: &[String],
        args: &[crate::shell::ShellWord],
        name: &str,
    ) -> Result<Pass, Error> {
        let limits = call.limits;
        let build = BuildCall { call, words: texts };
        if name == "python3" && !(limits.spec.builds && builds::starts_build(name, &texts[1..])) {
            if call.read_only {
                return Err(Error::Refused(
                    "find -exec runs only read-only commands".into(),
                ));
            }
            if limits.spec.builds || limits.kind == Kind::Plan {
                return build.cloudbeaver().map(|()| Pass::Plain);
            }
            return Err(Error::KeptOff(self.not_yours(name)));
        }
        if name == "dotnet" && !limits.spec.builds {
            return Err(Error::KeptOff(self.not_yours(name)));
        }
        if name == "rm" {
            if call.read_only {
                return Err(Error::Refused(
                    "find -exec runs only read-only commands".into(),
                ));
            }
            return crate::writerows::WriteRows::eval_rm(call, args).map(|()| Pass::Plain);
        }
        if name == "mv" {
            if call.read_only {
                return Err(Error::Refused(
                    "find -exec runs only read-only commands".into(),
                ));
            }
            return crate::writerows::WriteRows::eval_mv(call, args, &self.not_yours(name))
                .map(|()| Pass::Plain);
        }
        if name == "find" {
            return FindCall::eval(call, Rows::find_row(), args, self.depth).map(|()| Pass::Plain);
        }
        if let Some(result) = Rows::eval(call, name, args) {
            return result.map(|()| Pass::Plain);
        }
        if let Some(result) = crate::writerows::WriteRows::eval(call, name, args) {
            if call.read_only {
                return Err(Error::Refused(
                    "find -exec runs only read-only commands".into(),
                ));
            }
            return result.map(|()| Pass::Plain);
        }
        if limits.spec.builds {
            if call.read_only {
                return Err(Error::Refused(
                    "find -exec runs only read-only commands".into(),
                ));
            }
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

fn part_label(part: &SimpleCommand) -> String {
    match part.words.as_slice() {
        [first, second, ..] if first.text == "git" => format!("git {}", second.text),
        [first, ..] => first.text.clone(),
        [] => String::new(),
    }
}

fn error_rank(err: &Error) -> u8 {
    match err {
        Error::KeptOff(_) | Error::DeniedOption(_) | Error::ChatOnly(_) => 4,
        Error::WrongForm(_) | Error::NoGap(_) => 3,
        Error::Refused(_) | Error::UnknownProgram { .. } | Error::UnknownOption { .. } => 2,
        Error::Expands | Error::NoWhy | Error::Shell(_) => 1,
        Error::Stdin(_) | Error::Call(_) | Error::Limits(_) | Error::NoKind { .. } => 5,
    }
}

fn label_error(err: Error, label: &str) -> Error {
    if label.is_empty() {
        return err;
    }
    let text = err.to_string();
    if text.contains(label) {
        return err;
    }
    let msg = format!("{label}: {text}");
    match err {
        Error::Refused(_) => Error::Refused(msg),
        Error::UnknownProgram { program, .. } => Error::UnknownProgram {
            program,
            message: msg,
        },
        Error::UnknownOption {
            program, option, ..
        } => Error::UnknownOption {
            program,
            option,
            message: msg,
        },
        Error::NoGap(_) => Error::NoGap(msg),
        Error::KeptOff(_) => Error::KeptOff(msg),
        Error::DeniedOption(_) => Error::DeniedOption(msg),
        Error::ChatOnly(_) => Error::ChatOnly(msg),
        Error::WrongForm(_) => Error::WrongForm(msg),
        Error::Shell(_) => Error::Shell(msg),
        Error::Expands
        | Error::NoWhy
        | Error::Stdin(_)
        | Error::Call(_)
        | Error::Limits(_)
        | Error::NoKind { .. } => err,
    }
}

#[cfg(test)]
#[path = "tests/bash.rs"]
mod tests;
