use std::path::Path;

use crate::bash::BashCall;
use crate::roweval::Row;
use crate::shell::{glob_dir, has_parent_or_glob_traversal, ShellWord, SimpleCommand};
use crate::tools::ToolCall;
use crate::Error;

struct ExecTarget {
    dir: &'static str,
    file: &'static str,
}

const EXEC_SENSITIVE_TARGETS: [ExecTarget; 10] = [
    ExecTarget {
        dir: ".",
        file: ".git",
    },
    ExecTarget {
        dir: ".git",
        file: "config",
    },
    ExecTarget {
        dir: ".git/hooks",
        file: "pre-push",
    },
    ExecTarget {
        dir: ".claude",
        file: "settings.json",
    },
    ExecTarget {
        dir: ".claude/hooks",
        file: "pre-tool",
    },
    ExecTarget {
        dir: ".agents",
        file: "hooks.json",
    },
    ExecTarget {
        dir: ".gemini",
        file: "settings.json",
    },
    ExecTarget {
        dir: ".",
        file: ".mcp.json",
    },
    ExecTarget {
        dir: ".claude-plugin",
        file: "plugin.json",
    },
    ExecTarget {
        dir: ".antigravity-plugin",
        file: "plugin.json",
    },
];

pub(crate) struct FindCall;

struct FindExec {
    change_dir: bool,
    words: Vec<ShellWord>,
}

impl FindCall {
    pub(crate) fn eval(
        call: &ToolCall<'_>,
        row: &Row,
        args: &[ShellWord],
        depth: usize,
    ) -> Result<(), Error> {
        if !call.limits.may_read(".", &call.cwd) {
            return Err(Error::Refused("find runs only in your own folders".into()));
        }
        let (pre_flags, starts, rest) = split_starts(args);
        let (outer, execs) = split_execs(rest)?;
        let outer_summary = row.eval_summary(call, &outer)?;
        if outer_summary
            .positionals
            .iter()
            .any(|pos| !matches!(pos.word.text.as_str(), "!" | "(" | ")"))
        {
            return Err(Error::Refused(
                "find paths must come before predicates".into(),
            ));
        }
        let mut combined = pre_flags;
        combined.extend(starts.iter().cloned());
        combined.extend(outer.iter().cloned());
        row.eval(call, &combined)?;

        if outer.iter().any(|word| word.text == "-delete") {
            for start in &starts {
                call.delete(&start.text, start.glob_prefix.as_deref())?;
            }
        }
        for exec in execs {
            if depth >= 3 {
                return Err(Error::Refused("find -exec nesting is too deep".into()));
            }
            for start in &starts {
                Self::check_exec(call, &exec, start, depth)?;
            }
        }
        Ok(())
    }

    fn check_exec(
        call: &ToolCall<'_>,
        exec: &FindExec,
        start: &ShellWord,
        depth: usize,
    ) -> Result<(), Error> {
        let start_dir = match &start.glob_prefix {
            Some(prefix) => {
                if has_parent_or_glob_traversal(&start.text) {
                    return Err(Error::Refused("find start folder cannot be proved".into()));
                }
                glob_dir(prefix)
                    .ok_or_else(|| Error::Refused("find start folder cannot be proved".into()))?
            }
            None => start.text.as_str(),
        };
        let ro = call.read_only();
        if !exec.change_dir {
            let cmd_start = SimpleCommand {
                words: substitute_start(&exec.words, start),
                redirects: Vec::new(),
            };
            BashCall::check_nested(&ro, &cmd_start, depth + 1)?;
            for target in &EXEC_SENSITIVE_TARGETS {
                let probe = ShellWord {
                    text: join_exec_target(start_dir, target),
                    glob_prefix: None,
                };
                let cmd_probe = SimpleCommand {
                    words: substitute_start(&exec.words, &probe),
                    redirects: Vec::new(),
                };
                BashCall::check_nested(&ro, &cmd_probe, depth + 1)?;
            }
            return Ok(());
        }
        let base = ro.in_dir(Path::new(start_dir));
        let entry = ShellWord {
            text: "./entry".into(),
            glob_prefix: None,
        };
        let cmd_start = SimpleCommand {
            words: substitute_start(&exec.words, start),
            redirects: Vec::new(),
        };
        let cmd_entry = SimpleCommand {
            words: substitute_start(&exec.words, &entry),
            redirects: Vec::new(),
        };
        BashCall::check_nested(&base, &cmd_start, depth + 1)?;
        BashCall::check_nested(&base, &cmd_entry, depth + 1)?;
        for target in &EXEC_SENSITIVE_TARGETS {
            let sub = base.in_dir(Path::new(target.dir));
            let file_word = ShellWord {
                text: format!("./{}", target.file),
                glob_prefix: None,
            };
            let cmd_file = SimpleCommand {
                words: substitute_start(&exec.words, &file_word),
                redirects: Vec::new(),
            };
            BashCall::check_nested(&sub, &cmd_entry, depth + 1)?;
            BashCall::check_nested(&sub, &cmd_file, depth + 1)?;
        }
        Ok(())
    }
}

fn join_exec_target(start_dir: &str, target: &ExecTarget) -> String {
    let rel = if target.dir == "." {
        target.file.to_string()
    } else {
        format!("{}/{}", target.dir, target.file)
    };
    let trimmed = start_dir.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() || trimmed == "." {
        rel
    } else {
        format!("{trimmed}/{rel}")
    }
}

fn is_pre_flag(word: &str) -> bool {
    matches!(word, "-H" | "-P" | "-E" | "-d")
}

fn is_expr_start(word: &str) -> bool {
    word.starts_with('-') || matches!(word, "!" | "(" | ")")
}

fn split_starts(args: &[ShellWord]) -> (Vec<ShellWord>, Vec<ShellWord>, &[ShellWord]) {
    let pre_end = args
        .iter()
        .position(|word| !is_pre_flag(&word.text))
        .unwrap_or(args.len());
    let pre_flags = args[..pre_end].to_vec();
    let tail = &args[pre_end..];
    let idx = tail
        .iter()
        .position(|word| is_expr_start(&word.text))
        .unwrap_or(tail.len());
    let starts = if idx == 0 {
        vec![ShellWord {
            text: ".".into(),
            glob_prefix: None,
        }]
    } else {
        tail[..idx].to_vec()
    };
    (pre_flags, starts, &tail[idx..])
}

fn is_exec_flag(flag: &str) -> bool {
    flag == "-exec" || flag == "-execdir" || flag == "-ok" || flag == "-okdir"
}

fn split_execs(rest: &[ShellWord]) -> Result<(Vec<ShellWord>, Vec<FindExec>), Error> {
    let mut outer = Vec::new();
    let mut execs = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        if is_exec_flag(&rest[i].text) {
            let change_dir = matches!(rest[i].text.as_str(), "-execdir" | "-okdir");
            let start = i + 1;
            let Some(end) = rest[start..]
                .iter()
                .position(|w| w.glob_prefix.is_none() && (w.text == ";" || w.text == "+"))
            else {
                return Err(Error::Refused("find -exec needs `;` or `+`".into()));
            };
            if end == 0 {
                return Err(Error::Refused("find -exec needs a command".into()));
            }
            execs.push(FindExec {
                change_dir,
                words: rest[start..start + end].to_vec(),
            });
            i = start + end + 1;
        } else {
            outer.push(rest[i].clone());
            i += 1;
        }
    }
    Ok((outer, execs))
}

fn substitute_start(inner: &[ShellWord], start: &ShellWord) -> Vec<ShellWord> {
    let mut out = Vec::new();
    for word in inner {
        if word.text == "{}" {
            out.push(start.clone());
        } else if word.text.contains("{}") {
            let text = word.text.replace("{}", &start.text);
            let glob_prefix = if word.glob_prefix.is_some() || start.glob_prefix.is_some() {
                text.find(['*', '?', '['])
                    .map(|pos| text[..pos].to_string())
            } else {
                None
            };
            out.push(ShellWord { text, glob_prefix });
        } else {
            out.push(word.clone());
        }
    }
    out
}
