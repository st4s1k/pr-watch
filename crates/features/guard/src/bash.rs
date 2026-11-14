//! A Bash call: its one plain command, checked by its program. A program is allowed by name only; anything that is not
//! one of the kind's own is refused with what to do instead.
use std::path::Path;

use crate::builds;
use crate::ghcall;
use crate::gitcall;
use crate::keptoff;
use crate::limits::Limits;
use crate::pass::Pass;
use crate::prwcall;
use crate::reads;
use crate::shell;
use crate::Error;

/// What a refused call is told to do instead, for a program that is not the kind's.
fn not_yours(program: &str, limits: &Limits) -> String {
    format!(
        "{program} is not one of this session's commands. Use `prw` with the words of your list, git reads, `gh` reads \
         ({}), grep, rg, find, ls, cat, pgrep -fl, bash -n, sed -n{}.",
        limits.spec.gh.join(", "),
        if limits.spec.builds {
            " and the repo's own build and test commands"
        } else {
            ""
        }
    )
}

/// Why the command may not run, or how it passes. `session` is the
/// one that runs it, whose own saved output its reads may name.
pub fn check(
    text: &str,
    (cwd, session): (&Path, Option<&str>),
    limits: &Limits,
) -> Result<Pass, Error> {
    let words = shell::words(text)?;
    let (program, args) = words.split_first().expect("a command has a program");
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    if name.strip_suffix(".exe").unwrap_or(name) == "prw" {
        return prwcall::check(program, args, limits).map(|()| Pass::Plain);
    }
    if program.contains('/') && !builds::own_script(program) {
        return Err(Error::Refused(format!(
            "name the program, not a path ({program})"
        )));
    }
    if let Some(line) = keptoff::line(name) {
        return Err(Error::KeptOff(line));
    }
    match name {
        "git" => gitcall::check(args, cwd, limits),
        "gh" => ghcall::check(args, limits).map(|()| Pass::Plain),
        "pgrep" => reads::pgrep(args).map(|()| Pass::Plain),
        "sed" => {
            let files = reads::sed_files(args).ok_or_else(|| reads::SED_ONLY.to_string())?;
            reads::check("sed", files, (cwd, session), limits).map(|()| Pass::Plain)
        }
        "docker" if limits.spec.builds => builds::docker(args).map(|()| Pass::Plain),
        "bash" => reads::syntax(args, cwd, limits).map(|()| Pass::Plain),
        _ if reads::is_read(name) => {
            reads::check(name, args, (cwd, session), limits).map(|()| Pass::Plain)
        }
        _ if limits.spec.builds => builds::check(&words, cwd, limits)
            .map_err(|why| why.unwrap_or_else(|| Error::Refused(not_yours(name, limits))))
            .map(|()| Pass::Heavy),
        _ => Err(Error::Refused(not_yours(name, limits))),
    }
}
