use std::path::Path;

use prw_action::action::Word;
use prw_core::lent::Lent;

use crate::gitrows::{GitRows, READ_SUBS};
use crate::keptoff::KeptOff;
use crate::kinds::PutBack;
use crate::pass::Pass;
use crate::roweval::{CwdAccess, Operands, Opt, OptKind, Row, ShortMode};
use crate::shell::ShellWord;
use crate::tools::ToolCall;
use crate::Error;

const CHMOD_ONLY: &str = "git update-index runs only as --chmod=+x <path> in your folder";
const MV_PAIR: &str = "mv needs source and destination";
const MV_PLAIN_DEST: &str = "mv destination cannot use wildcards";

const ADD_OPTS: &[Opt] = &[Opt {
    names: &[
        "-A",
        "--all",
        "-N",
        "--intent-to-add",
        "-u",
        "--update",
        "-v",
        "--verbose",
        "-n",
        "--dry-run",
        "--renormalize",
        "--ignore-errors",
    ],
    kind: OptKind::Flag,
}];

const RM_OPTS: &[Opt] = &[Opt {
    names: &["-r", "-f", "-n", "--dry-run", "--cached", "-q", "--quiet"],
    kind: OptKind::Flag,
}];

const MV_OPTS: &[Opt] = &[Opt {
    names: &["-f", "-n", "-v", "-k"],
    kind: OptKind::Flag,
}];

const ADD_ROW: Row = write_row("git add", ADD_OPTS);
const RM_ROW: Row = write_row("git rm", RM_OPTS);
const MV_ROW: Row = write_row("git mv", MV_OPTS);

const fn write_row(program: &'static str, options: &'static [Opt]) -> Row {
    Row {
        program,
        sub: &[],
        options,
        operands: Operands::OptionalTexts,
        short_mode: ShortMode::Clusters,
        require_flag: None,
        cwd_access: CwdAccess::Any,
        usage: None,
    }
}

pub(crate) struct GitCall<'a> {
    call: &'a ToolCall<'a>,
    folder: &'a Path,
    folder_glob: bool,
    args: &'a [ShellWord],
}

impl<'a> GitCall<'a> {
    pub(crate) fn of(call: &'a ToolCall<'a>, args: &'a [ShellWord]) -> GitCall<'a> {
        let (folder, folder_glob, args) = match args {
            [flag, folder, rest @ ..] if flag.text == "-C" => (
                Path::new(folder.text.as_str()),
                folder.glob_prefix.is_some(),
                rest,
            ),
            _ => (Path::new("."), false, args),
        };
        GitCall {
            call,
            folder,
            folder_glob,
            args,
        }
    }

    pub(crate) fn check(&self) -> Result<Pass, Error> {
        let (call, args) = (self.call, self.args);
        let spec = &call.limits.spec;
        if self.folder_glob {
            return Err(Error::Refused("git -C folder cannot use wildcards".into()));
        }
        let Some(first) = args.first() else {
            return Err("git needs a command".into());
        };
        let sub = first.text.as_str();
        if sub.starts_with('-') {
            return Err(Error::KeptOff(
                "git's own options (-c, --git-dir) can run commands; leave them out".into(),
            ));
        }
        if sub == "push" {
            return Err(Error::Refused(self.push_line()));
        }
        if call.read_only && !GitRows::is_read(sub) {
            return Err(Error::Refused(
                "find -exec runs only read-only commands".into(),
            ));
        }
        if self.is_lent() {
            return Ok(Pass::Lent);
        }
        if !call
            .limits
            .may_write(&self.folder.to_string_lossy(), &call.cwd)
        {
            if let Some(tail) = call
                .limits
                .ref_repo_line(&self.folder.to_string_lossy(), &call.cwd)
            {
                return Err(Error::NoGap(format!(
                    "git runs only in your own folder; {tail}"
                )));
            }
        }
        if let Some(line) = KeptOff::line(&format!("git {sub}")) {
            return Err(Error::KeptOff(line.into()));
        }
        let is_read = GitRows::is_read(sub);
        if !is_read && !spec.git_writes.contains(&sub) {
            return Err(Error::Refused(format!(
                "PR Watch does git {sub}. You may read ({}){}",
                READ_SUBS.join(", "),
                if spec.git_writes.is_empty() {
                    String::new()
                } else {
                    format!(" and {}", spec.git_writes.join(", "))
                }
            )));
        }
        let folder = self.folder.to_string_lossy();
        let scoped = call.in_dir(self.folder);
        if is_read {
            if !call.limits.may_read(&folder, &call.cwd) {
                return Err(call.limits.outside_read(&folder, &call.cwd));
            }
            GitRows::eval_read(&scoped, sub, &args[1..])?;
            return Ok(Pass::Plain);
        }
        if !call.limits.may_write(&folder, &call.cwd) {
            return Err("git runs only in your own folder".into());
        }
        if ToolCall::is_under_git(&scoped.cwd) {
            return Err(Error::KeptOff(
                "cannot run git write commands inside .git".into(),
            ));
        }
        self.check_write(&scoped, sub, &args[1..])?;
        Ok(Pass::Plain)
    }

    fn check_write(
        &self,
        scoped: &ToolCall<'_>,
        sub: &str,
        rest: &[ShellWord],
    ) -> Result<(), Error> {
        let texts: Vec<String> = rest.iter().map(|word| word.text.clone()).collect();
        match sub {
            "update-index" => Self::chmod_x(scoped, &texts),
            "checkout" | "restore" => self.put_back(scoped),
            "add" => ADD_ROW.eval(scoped, rest),
            "rm" => Self::rm(scoped, rest),
            "mv" => Self::mv(scoped, rest),
            _ => Ok(()),
        }
    }

    fn rm(scoped: &ToolCall<'_>, rest: &[ShellWord]) -> Result<(), Error> {
        for operand in RM_ROW.eval_summary(scoped, rest)?.positionals {
            let path = operand.word.text.as_str();
            if path.contains(['*', '?', '[', '\\']) || path.starts_with(':') {
                return Err(Self::not_named(path));
            }
            Self::taken(scoped, operand.word)?;
        }
        Ok(())
    }

    fn not_named(path: &str) -> Error {
        Error::Refused(format!(
            "{path}: git rm and git mv name each path; leave out wildcards and : pathspecs"
        ))
    }

    fn taken(scoped: &ToolCall<'_>, word: &ShellWord) -> Result<(), Error> {
        let path = word.text.as_str();
        if word.glob_prefix.is_some() {
            return Err(Self::not_named(path));
        }
        Self::not_home(path)?;
        for one in [Self::folded(scoped, path).as_str(), path] {
            scoped.keep_agent_file(one)?;
            scoped.keep_agent_folder(one)?;
        }
        if scoped.limits.holds_own_folder(path, &scoped.cwd) {
            return Err(Error::Refused(format!(
                "{path} holds your whole folder; git rm and git mv take only paths inside it"
            )));
        }
        Ok(())
    }

    fn not_home(path: &str) -> Result<(), Error> {
        if path.starts_with('~') {
            Err(Error::Refused(format!(
                "{path}: git takes ~ as a folder name, not your home; name the path from your folder"
            )))
        } else {
            Ok(())
        }
    }

    fn folded(scoped: &ToolCall<'_>, path: &str) -> String {
        crate::limits::clean(&crate::limits::expand(path), &scoped.cwd)
            .to_string_lossy()
            .into_owned()
    }

    fn mv(scoped: &ToolCall<'_>, rest: &[ShellWord]) -> Result<(), Error> {
        let operands = MV_ROW.eval_summary(scoped, rest)?.positionals;
        let Some((dest, sources)) = operands.split_last() else {
            return Err(Error::Refused(MV_PAIR.into()));
        };
        if sources.is_empty() {
            return Err(Error::Refused(MV_PAIR.into()));
        }
        if dest.word.glob_prefix.is_some() {
            return Err(Error::Refused(MV_PLAIN_DEST.into()));
        }
        Self::not_home(&dest.word.text)?;
        for src in sources {
            Self::taken(scoped, src.word)?;
            scoped.write_from(&Self::folded(scoped, &dest.word.text), src.word, true)?;
            scoped.write_from(&dest.word.text, src.word, true)?;
        }
        Ok(())
    }

    fn chmod_x(scoped: &ToolCall<'_>, rest: &[String]) -> Result<(), Error> {
        match rest {
            [flag, paths @ ..] if flag == "--chmod=+x" => Self::inside(scoped, paths, CHMOD_ONLY),
            _ => Err(CHMOD_ONLY.into()),
        }
    }

    fn put_back(&self, scoped: &ToolCall<'_>) -> Result<(), Error> {
        let put_back = scoped.limits.spec.put_back;
        let line = put_back.line();
        let texts: Vec<String> = self.args.iter().map(|word| word.text.clone()).collect();
        match texts.as_slice() {
            [sub, source, dashes, paths @ ..]
                if sub == "checkout" && put_back.takes(source) && dashes == "--" =>
            {
                Self::inside(scoped, paths, line)
            }
            [sub, rest @ ..] if sub == "restore" => {
                let paths = Self::restore_paths(rest, put_back, line)?;
                Self::inside(scoped, &paths, line)
            }
            _ => Err(line.into()),
        }
    }

    fn restore_paths(
        mut rest: &[String],
        put_back: PutBack,
        line: &str,
    ) -> Result<Vec<String>, Error> {
        let mut saw_source = false;
        while let Some((first, tail)) = rest.split_first() {
            if first == "--" {
                return Ok(tail.to_vec());
            }
            if matches!(first.as_str(), "--staged" | "-S" | "--worktree" | "-W") {
                rest = tail;
                continue;
            }
            let source_and_next = if first == "--source" {
                let Some((source, after)) = tail.split_first() else {
                    return Err(line.into());
                };
                Some((source.as_str(), after))
            } else {
                first.strip_prefix("--source=").map(|source| (source, tail))
            };
            if let Some((source, next)) = source_and_next {
                if saw_source || source.starts_with('-') || !put_back.takes(source) {
                    return Err(line.into());
                }
                saw_source = true;
                rest = next;
                continue;
            }
            if first.starts_with('-') {
                return Err(line.into());
            }
            return Ok(rest.to_vec());
        }
        Ok(rest.to_vec())
    }

    fn inside(scoped: &ToolCall<'_>, paths: &[String], refused: &str) -> Result<(), Error> {
        let ToolCall { limits, cwd, .. } = scoped;
        let within = |path: &String| {
            !path.starts_with('-')
                && !path.split(['/', '\\']).any(|part| part == "..")
                && limits.may_write(path, cwd)
        };
        if !paths.is_empty() && paths.iter().all(within) {
            Ok(())
        } else {
            Err(refused.into())
        }
    }

    fn is_lent(&self) -> bool {
        let cwd = &self.call.cwd;
        let words: Vec<String> = std::iter::once("git".to_string())
            .chain(self.args.iter().map(|word| word.text.clone()))
            .collect();
        self.call
            .limits
            .may_write(&self.folder.to_string_lossy(), cwd)
            && self
                .call
                .state_dir
                .is_some_and(|state| Lent::new(state).allows(&cwd.join(self.folder), &words))
    }

    fn push_line(&self) -> String {
        let staged = self.call.limits.spec.words.iter().find(|word| {
            matches!(
                word.name,
                Word::FixesStaged | Word::CheckStaged | Word::PrStaged
            )
        });
        match staged {
            Some(word) => format!(
                "PR Watch pushes, you do not: stage your files and run `{} {}`",
                self.call.limits.kind.binary(),
                word.name
            ),
            None => "PR Watch pushes, you do not".into(),
        }
    }
}

#[cfg(test)]
#[path = "tests/gitcall.rs"]
mod tests;
