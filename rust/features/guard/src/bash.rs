//! A Bash call: its one plain command, checked by its program. A program is allowed by name only; anything that is not
//! one of the kind's own is refused with what to do instead.
use std::path::Path;

use crate::builds;
use crate::ghcall;
use crate::gitcall;
use crate::limits::Limits;
use crate::prwcall;
use crate::reads;
use crate::shell;

/// What a refused call is told to do instead, for a program that is not the kind's.
fn not_yours(program: &str, limits: &Limits) -> String {
    format!(
        "{program} is not one of this session's commands. Use `prw` with the words of your list, git reads, `gh` reads \
         ({}), grep, rg, find, ls, cat{}.",
        limits.spec.gh.join(", "),
        if limits.spec.builds {
            " and the repo's own build and test commands"
        } else {
            ""
        }
    )
}

/// Why the command may not run, or `Ok(heavy)`: true when it is a build that waits for the computer. `session` is the
/// one that runs it, whose own saved output its reads may name.
pub fn check(
    text: &str,
    (cwd, session): (&Path, Option<&str>),
    limits: &Limits,
) -> Result<bool, String> {
    let words = shell::words(text)?;
    let (program, args) = words.split_first().expect("a command has a program");
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    if name.strip_suffix(".exe").unwrap_or(name) == "prw" {
        return prwcall::check(program, args, limits).map(|()| false);
    }
    if program.contains('/') && !builds::own_script(program) {
        return Err(format!("name the program, not a path ({program})"));
    }
    match name {
        "git" => gitcall::check(args, cwd, limits).map(|()| false),
        "gh" => ghcall::check(args, limits).map(|()| false),
        _ if reads::is_read(name) => {
            reads::check(name, args, (cwd, session), limits).map(|()| false)
        }
        _ if limits.spec.builds => builds::check(&words, cwd, limits)
            .map_err(|why| why.unwrap_or_else(|| not_yours(name, limits)))
            .map(|()| true),
        _ => Err(not_yours(name, limits)),
    }
}
