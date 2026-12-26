use crate::guard::segments;

pub(crate) struct GuardShell;

impl GuardShell {
    pub(crate) fn is_queue_path(path: &str) -> bool {
        let clean = path.trim_matches(['\'', '"']);
        clean.contains("/dev/queue/")
            || clean.starts_with("dev/queue/")
            || clean.contains("/.pr-watch-dev/queue/")
            || clean.starts_with(".pr-watch-dev/queue/")
    }

    pub(crate) fn unwrap_command(words: &[String]) -> Option<(&str, &[String])> {
        let mut i = 0;
        while i < words.len() {
            let raw = words[i].as_str();
            if matches!(raw, "do" | "then" | "else" | "elif" | "!") || Self::is_env_assign(raw) {
                i += 1;
                continue;
            }
            let cmd = Self::normalize_cmd(raw);
            match cmd {
                "env" => {
                    i = Self::skip_wrapper_flags(
                        words,
                        i + 1,
                        &["-u", "-C", "-S", "--unset", "--chdir", "--split-string"],
                        true,
                    );
                }
                "command" => {
                    let next = i + 1;
                    if words[next..]
                        .iter()
                        .take_while(|a| a.starts_with('-') && *a != "--")
                        .any(|a| a == "-v" || a == "-V")
                    {
                        return None;
                    }
                    i = Self::skip_wrapper_flags(words, next, &[], false);
                }
                "exec" => {
                    i = Self::skip_wrapper_flags(words, i + 1, &["-a"], false);
                }
                "nohup" => {
                    i += 1;
                    if words.get(i).map(String::as_str) == Some("--") {
                        i += 1;
                    }
                }
                _ => return Some((cmd, &words[i + 1..])),
            }
        }
        None
    }

    pub(crate) fn git_subcommand_index(args: &[impl AsRef<str>]) -> usize {
        let mut i = 0;
        while i < args.len() {
            let arg = args[i].as_ref();
            if arg == "--" {
                return i + 1;
            }
            if !arg.starts_with('-') {
                return i;
            }
            i += if matches!(
                arg,
                "-C" | "-c"
                    | "--git-dir"
                    | "--work-tree"
                    | "--namespace"
                    | "--super-prefix"
                    | "--config-env"
                    | "--attr-source"
            ) {
                2
            } else {
                1
            };
        }
        i
    }

    pub(crate) fn queue_edit_bash(stripped: &str) -> bool {
        let vars: Vec<String> = segments(stripped)
            .iter()
            .flatten()
            .filter_map(|w| w.split_once('='))
            .filter(|(k, v)| Self::is_env_assign(&format!("{k}={v}")) && Self::is_queue_path(v))
            .flat_map(|(k, _)| [format!("${k}"), format!("${{{k}}}")])
            .collect();
        let targets = |path: &str| {
            let clean = path.trim_matches(['\'', '"']);
            Self::is_queue_path(clean)
                || vars
                    .iter()
                    .any(|v| clean == v || clean.starts_with(&format!("{v}/")))
        };
        if Self::redirect_targets(stripped).iter().any(|t| targets(t)) {
            return true;
        }
        segments(stripped).iter().any(|words| {
            let Some((name, args)) = Self::unwrap_command(words) else {
                return false;
            };
            match name {
                "tee" | "rm" | "mv" | "touch" | "truncate" => {
                    args.iter().any(|a| !a.starts_with('-') && targets(a))
                }
                "sed" => {
                    args.iter().any(|a| {
                        a.starts_with("-i") || a == "--in-place" || a.starts_with("--in-place=")
                    }) && args.iter().any(|a| targets(a))
                }
                "cp" => Self::cp_writes_queue(args, &targets),
                _ => false,
            }
        })
    }

    fn is_env_assign(word: &str) -> bool {
        let Some((key, _)) = word.split_once('=') else {
            return false;
        };
        let mut chars = key.chars();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    }

    fn normalize_cmd(word: &str) -> &str {
        let trimmed = word.trim_start_matches('\\');
        let base = trimmed.rsplit('/').next().unwrap_or(trimmed);
        base.trim_start_matches('\\')
    }

    fn skip_wrapper_flags(
        words: &[String],
        mut i: usize,
        two_token: &[&str],
        allow_env: bool,
    ) -> usize {
        while i < words.len() {
            let a = words[i].as_str();
            if a == "--" {
                return i + 1;
            }
            if two_token.contains(&a) {
                i += 2;
                continue;
            }
            if a.starts_with('-') || (allow_env && Self::is_env_assign(a)) {
                i += 1;
                continue;
            }
            break;
        }
        i
    }

    fn cp_writes_queue(args: &[String], targets: &dyn Fn(&str) -> bool) -> bool {
        let mut i = 0;
        let mut positional = Vec::new();
        let mut after_dash = false;
        while i < args.len() {
            let a = args[i].as_str();
            if !after_dash {
                if a == "--" {
                    after_dash = true;
                    i += 1;
                    continue;
                }
                if matches!(a, "-t" | "--target-directory") {
                    if args.get(i + 1).is_some_and(|d| targets(d)) {
                        return true;
                    }
                    i += 2;
                    continue;
                }
                if let Some(dir) = a.strip_prefix("--target-directory=") {
                    if targets(dir) {
                        return true;
                    }
                    i += 1;
                    continue;
                }
                if a.starts_with('-') {
                    i += 1;
                    continue;
                }
            }
            positional.push(a);
            i += 1;
        }
        positional.len() >= 2 && positional.last().is_some_and(|dest| targets(dest))
    }

    fn read_redirect_word(cmd: &str, bytes: &[u8], i: &mut usize) -> String {
        let mut target = String::new();
        let mut tquote = None::<u8>;
        while *i < bytes.len() {
            let tb = bytes[*i];
            if let Some(tq) = tquote {
                if tq == b'"' && tb == b'\\' && *i + 1 < bytes.len() {
                    let ch = cmd[*i + 1..].chars().next().unwrap_or(' ');
                    target.push(ch);
                    *i += 1 + ch.len_utf8();
                    continue;
                }
                if tb == tq {
                    tquote = None;
                    *i += 1;
                } else {
                    let ch = cmd[*i..].chars().next().unwrap_or(' ');
                    target.push(ch);
                    *i += ch.len_utf8();
                }
                continue;
            }
            match tb {
                b'\\' if *i + 1 < bytes.len() => {
                    let ch = cmd[*i + 1..].chars().next().unwrap_or(' ');
                    target.push(ch);
                    *i += 1 + ch.len_utf8();
                }
                b'\'' | b'"' => {
                    tquote = Some(tb);
                    *i += 1;
                }
                b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b'(' | b')' | b'<' | b'>' => break,
                _ => {
                    let ch = cmd[*i..].chars().next().unwrap_or(' ');
                    target.push(ch);
                    *i += ch.len_utf8();
                }
            }
        }
        target
    }

    fn redirect_targets(cmd: &str) -> Vec<String> {
        let bytes = cmd.as_bytes();
        let mut targets = Vec::new();
        let mut i = 0;
        let mut quote = None::<u8>;
        while i < bytes.len() {
            let b = bytes[i];
            if let Some(q) = quote {
                if q == b'"' && b == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if b == q {
                    quote = None;
                }
                i += 1;
                continue;
            }
            match b {
                b'\\' if i + 1 < bytes.len() => i += 2,
                b'\'' | b'"' => {
                    quote = Some(b);
                    i += 1;
                }
                b'>' => {
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'&' {
                        if bytes
                            .get(i + 1)
                            .is_some_and(|n| n.is_ascii_digit() || *n == b'-')
                        {
                            i += 2;
                            continue;
                        }
                        i += 1;
                    } else if i < bytes.len() && matches!(bytes[i], b'>' | b'|') {
                        i += 1;
                    }
                    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                        i += 1;
                    }
                    let target = Self::read_redirect_word(cmd, bytes, &mut i);
                    if !target.is_empty() {
                        targets.push(target);
                    }
                }
                _ => i += 1,
            }
        }
        targets
    }
}
