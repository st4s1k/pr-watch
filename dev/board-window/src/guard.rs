use crate::held::World;
use crate::hookspan::HookSpan;
use jiff::civil::DateTime;
use regex::Regex;
use serde_json::Value;

pub const RULES: &[(&str, &str)] = &[
    ("stash", "git stash without a message, and stash pop: the stash is shared by every worktree and session"),
    ("stdin-script", "a bare `python3 -` (or node, perl, ruby) with nothing fed in waits on stdin and hangs the shell line: use a heredoc or a file"),
    ("worktree-force", "git worktree remove with --force or -f can delete work nobody pushed: run prw-dev run target-sweep drop <path> first, then remove plainly, and report the files left if it still refuses"),
    ("pkill-self", "pkill -f with a pattern that matches its own command line: it kills the calling shell"),
    ("pkill-wide", "pkill -f with a pattern that names no absolute folder: it ends what other sessions and the runners run"),
    ("airport", "networksetup -getairportnetwork says Wi-Fi is off on working Wi-Fi: use the curl check"),
    ("wide-glob", "a ** glob over the whole Workspace folder runs for minutes: grep the writer's code for the path"),
    ("queue-edit", "an edit to a file under dev/queue/ or ~/.pr-watch-dev/queue/ is lost: use prw-dev run queuedir replace, replace-part or drop-part, or queue-add"),
    ("agent-model", "an agent with no model runs on Opus: name sonnet, or opus for a hard bug"),
    ("agent-turns", "a general-purpose or Plan agent has no turn cap and can compact in a loop: use subagent_type work, whose file caps turns at 60, and split larger work across fresh agents"),
    ("agent-max", "an agent at effort max on Sonnet or Opus. A plan or a decision runs on Fable at high. Research (a dig, a search, a review) runs on Opus at xhigh, and so does any work while Fable is at its limit"),
    ("rm-glob", "an rm with a glob and no nullglob: in zsh a glob with no match stops the whole command, and the rest is not removed"),
    ("pipe-exit", "a check piped into tail or head gives tail's exit, so the next step runs even when the check failed: run the check on its own and read its exit, or read $pipestatus[1]"),
    ("note-time", "a note written into dev/topics/ or dev/memory/ with a time more than 5 minutes later than the clock: take the time from `date` in the same command (notetime.rs)"),
    ("topic-time", "a line added to a file under ~/.pr-watch-dev/topics/ that starts with a time typed by hand, or an Edit or Write there with a time today later than the clock: take it from `date` (notetime.rs)"),
    ("wait-loop", "an until or while loop with sleep and no timeout before it runs until the session ends: bound it with `timeout 170 zsh -c 'until <check>; do sleep 10; done'`"),
    ("sleep-poll", "a bare sleep of 30s or more wastes turns polling: run the slow command with run_in_background: true and end the turn instead of sleeping and tailing /tmp/claude-*"),
    ("session-message", "a message to a PR Watch session is held once when the session's own guard refuses a command or path in it (held.rs)"),
];

pub struct Guard;

impl Guard {
    pub fn checked(hook: &Value) -> Option<String> {
        let span = HookSpan::open("guard", Some(hook));
        let reason = Self::refusal(hook).or_else(|| World::for_message(hook)?.hold(hook));
        match &reason {
            Some(why) => {
                span.verdict("deny");
                span.rule(Self::rule_of(why));
            }
            None => span.verdict("allow"),
        }
        reason
    }

    fn rule_of(reason: &str) -> &'static str {
        let word = reason.split_once(':').map_or("", |(word, _)| word);
        RULES
            .iter()
            .find(|(name, _)| *name == word)
            .map_or("held", |(name, _)| name)
    }

    pub fn refusal(hook: &Value) -> Option<String> {
        Self::refusal_at(hook, jiff::Zoned::now().datetime())
    }

    pub fn refusal_at(hook: &Value, now: DateTime) -> Option<String> {
        let (tool, input) = crate::devchat::DevChat::tool_and_input(hook)?;
        let text = |k: &str| input.get(k).and_then(Value::as_str);
        if let Some(said) = crate::notetime::refusal(&tool, &input, now) {
            return Some(said);
        }
        match tool.as_str() {
            "Bash" | "run_command" => bash(text("command").or_else(|| text("CommandLine"))?),
            "Glob" | "find_by_name" => glob(
                text("path").or_else(|| text("SearchDirectory"))?,
                text("pattern").or_else(|| text("Pattern")).unwrap_or(""),
            ),
            "Edit" | "Write" | "edit_file" | "write_file" => text("file_path")
                .or_else(|| text("Path"))
                .or_else(|| text("TargetFile"))
                .filter(|p| p.contains("/dev/queue/") || p.contains("/.pr-watch-dev/queue/"))
                .map(|_| {
                    "queue-edit: never edit a file under dev/queue/ or ~/.pr-watch-dev/queue/. Change an item with `prw-dev run queuedir replace <lane> <item> <file>` (whole text, first part), `replace-part <lane> <item> <part> <file>` (one fold part, a bare `Part N` line; an unfolded item: replace) or `drop-part <lane> <item> <part> <why>` (take a part out); a new item: `prw-dev run queue-add`.".to_string()
                }),
            "Agent" | "invoke_subagent" => agent(&input),
            _ => None,
        }
    }
}

fn bash(cmd: &str) -> Option<String> {
    if cmd.contains("-getairportnetwork") {
        return Some("airport: it says Wi-Fi is off on working Wi-Fi. Use `curl -sS -m 8 -o /dev/null -w \"%{http_code}\" https://<GitHub host>/api/v3/`.".into());
    }
    if cmd.contains("Workspace/**") {
        return Some(wide_glob_message());
    }
    if rm_glob(cmd) {
        return Some("rm-glob: in zsh a glob with no match stops the whole command, so nothing after it is removed. Start with `setopt nullglob;`, or add `(N)` to the glob.".into());
    }
    if pipe_exit(cmd) {
        return Some("pipe-exit: a check piped into tail or head gives tail's exit, so the next step runs even when the check failed (2026-11-17: a failed writing check, the line was appended anyway). Run the check on its own and read its exit, or read $pipestatus[1].".into());
    }
    if stdin_script(cmd) {
        return Some("stdin-script: a bare `python3 -` (or node, perl, ruby) with nothing fed in waits on stdin and hangs the line. Feed it a heredoc, or edit with Edit.".into());
    }
    if wait_loop(cmd) {
        return Some("wait-loop: an until or while loop with sleep and no time limit runs until the session ends. Bound it with `timeout 170 zsh -c 'until <check>; do sleep 10; done'`.".into());
    }
    if sleep_poll(cmd) {
        return Some("sleep-poll: do not poll with sleep >= 30s. Run the slow command with run_in_background: true and end the turn instead of sleeping and tailing /tmp/claude-*.".into());
    }
    segments(cmd).iter().find_map(|words| {
        let first = words.iter().find(|w| !w.contains('='))?.as_str();
        match first {
            "git" => stash(words).or_else(|| worktree_force(words)),
            "pkill" => pkill_self(words, cmd).or_else(|| pkill_wide(words)),
            _ => None,
        }
    })
}

fn rm_glob(cmd: &str) -> bool {
    if cmd.contains("nullglob") || cmd.contains("(N)") {
        return false;
    }
    let stripped = strip_heredocs(cmd);
    let re = lazy_regex::regex!(r"(?:^|[;&|(\s])rm\s([^;&|\n]*)");
    re.captures_iter(&stripped).any(|cap| {
        let Some(args) = cap.get(1) else {
            return false;
        };
        let text = args.as_str();
        if !text.contains('*') {
            return false;
        }
        if stripped[args.end()..].trim_start().starts_with("&&") {
            return true;
        }
        let mut after_dash = false;
        let paths = segments(text)
            .into_iter()
            .next()
            .into_iter()
            .flatten()
            .filter(|w| {
                if after_dash {
                    return true;
                }
                if w == "--" {
                    after_dash = true;
                    return false;
                }
                !w.starts_with('-')
            })
            .count();
        paths > 1
    })
}

fn pipe_exit(cmd: &str) -> bool {
    let re = lazy_regex::regex!(
        r#"\|\s*(?:tail|head)\b(?:[^;&|\n]|\d?>&\d)*(?:(&&)|(\|\|)\s*([^\s;&|)'"]*)|[;\n][^;&|\n]*\$\?)"#
    );
    re.captures_iter(cmd).any(|cap| {
        if cap.get(2).is_some() && matches!(cap.get(3).map(|m| m.as_str()), Some("true" | ":")) {
            return false;
        }
        let before = &cmd[..cap.get(0).map_or(0, |m| m.start())];
        if before.ends_with('|') {
            return false;
        }
        !has_pipefail(before) && !is_read_only_pipe(before)
    })
}

fn has_pipefail(before: &str) -> bool {
    lazy_regex::regex!(r"(?:set\s+-[a-zA-Z]*o\s+pipefail|setopt\s+pipefail)\b").is_match(before)
}

fn outer_stage(stage: &str) -> &str {
    let mut stack = Vec::new();
    let mut quote = None::<char>;
    for (i, c) in stage.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '\'' | '"') => quote = Some(c),
            (None, '(') => stack.push(i + 1),
            (None, ')') => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack.last().map_or(stage, |&start| &stage[start..])
}

fn is_read_only_pipe(before: &str) -> bool {
    let pipeline = before.rsplit([';', '\n']).next().unwrap_or(before);
    let pipeline = pipeline.rsplit("&&").next().unwrap_or(pipeline);
    let pipeline = pipeline.rsplit("||").next().unwrap_or(pipeline);
    let first_stage = pipeline.split('|').next().unwrap_or(pipeline);
    let Some(words) = segments(outer_stage(first_stage)).into_iter().next() else {
        return false;
    };
    let mut iter = words.iter().skip_while(|w| w.contains('='));
    let Some(cmd) = iter.next().map(String::as_str) else {
        return false;
    };
    if matches!(
        cmd,
        "grep"
            | "rg"
            | "egrep"
            | "fgrep"
            | "ls"
            | "find"
            | "cat"
            | "ps"
            | "wc"
            | "sort"
            | "uniq"
            | "diff"
            | "sed"
            | "awk"
            | "cut"
            | "tr"
            | "echo"
            | "printf"
            | "jq"
            | "lsof"
            | "df"
            | "du"
            | "pbpaste"
    ) {
        return true;
    }
    if cmd == "sips" {
        return iter
            .next()
            .map(String::as_str)
            .is_some_and(|a| a == "-g" || a == "--getProperty");
    }
    if cmd == "git" {
        let rest: Vec<&str> = iter.map(String::as_str).collect();
        let mut i = 0;
        while i < rest.len() && rest[i].starts_with('-') {
            i += if matches!(rest[i], "-C" | "-c") { 2 } else { 1 };
        }
        return match rest.get(i).copied() {
            Some(
                "status" | "log" | "grep" | "tag" | "show" | "diff" | "branch" | "ls-tree"
                | "ls-files" | "ls-remote" | "rev-list" | "shortlog" | "merge-tree",
            ) => true,
            Some("worktree" | "stash") => rest.get(i + 1).copied() == Some("list"),
            _ => false,
        };
    }
    if cmd == "tmux" {
        let rest: Vec<&str> = iter.map(String::as_str).collect();
        let mut i = 0;
        while i < rest.len() && rest[i].starts_with('-') {
            i += if matches!(rest[i], "-L" | "-S" | "-f") {
                2
            } else {
                1
            };
        }
        return matches!(
            rest.get(i).copied(),
            Some("capture-pane" | "list-sessions" | "list-panes" | "list-windows" | "ls")
        );
    }
    if cmd == "prw-dev" || cmd.ends_with("/prw-dev") {
        let rest: Vec<&str> = iter.map(String::as_str).collect();
        if rest.first().copied() == Some("run") {
            return matches!(rest.get(1).copied(), Some("status" | "progress"));
        }
    }
    false
}

fn wide_glob_message() -> String {
    "wide-glob: a ** over the whole Workspace folder runs for minutes. Grep the writer's code for the path.".into()
}

fn glob(path: &str, pattern: &str) -> Option<String> {
    let path = path.trim_end_matches('/');
    let home = std::env::var("HOME").unwrap_or_default();
    let wide = (!home.is_empty() && path == format!("{home}/Workspace"))
        || path.ends_with("/pr-watch-work")
        || path.ends_with("/pr-watch-work.noindex")
        || path == "/Volumes/prw-work";
    (wide && pattern.contains("**")).then(wide_glob_message)
}

fn agent(input: &Value) -> Option<String> {
    let kind = input
        .get("subagent_type")
        .or_else(|| input.get("TypeName"))
        .and_then(Value::as_str);
    let model = input
        .get("model")
        .or_else(|| input.get("Model"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let max = input.get("effort").and_then(Value::as_str) == Some("max");
    if max && kind != Some("fork") && model != "fable" {
        return Some("agent-max: no agent runs at max on Sonnet or Opus. A plan or a decision that would need max runs on Fable at high. Research that would need max (a dig, a search, a review) runs on Opus at xhigh. So does any work while Fable is at its limit (DECISIONS \"The dev chat's agents run on Sonnet; a plan that needs max runs on Fable at high, and research on Opus at xhigh\").".into());
    }
    let general = matches!(kind, None | Some("general-purpose" | "Plan"));
    if model.is_empty() && general {
        return Some("agent-model: name a model. sonnet for work, opus only for a design debate or a hard bug (dev/specs/model-effort-tree.md).".into());
    }
    general.then(|| {
        "agent-turns: use subagent_type work: its file caps turns at 60; the Agent tool takes no max_turns. Split larger work across fresh agents instead of compacting in a loop.".into()
    })
}

fn stash(words: &[String]) -> Option<String> {
    let mut i = 1;
    while i < words.len() && words[i].starts_with('-') {
        i += if matches!(words[i].as_str(), "-C" | "-c") {
            2
        } else {
            1
        };
    }
    if words.get(i)? != "stash" {
        return None;
    }
    let rest = &words[i + 1..];
    let has_message = |w: &[String]| {
        w.iter()
            .any(|a| a == "-m" || a == "--message" || a.starts_with("--message="))
    };
    let bad = match rest.first().map(String::as_str) {
        None | Some("pop") => true,
        Some("push") => !has_message(&rest[1..]),
        Some(a) if a.starts_with('-') => !has_message(rest),
        Some(_) => false,
    };
    bad.then(|| {
        "stash: the stash is shared by every worktree and session. Set work aside with a WIP commit; if you must, `git stash push -m <tag>`, then `git stash apply <sha>`, never pop.".into()
    })
}

fn worktree_force(words: &[String]) -> Option<String> {
    let mut i = 1;
    while i < words.len() && words[i].starts_with('-') {
        i += if matches!(words[i].as_str(), "-C" | "-c") {
            2
        } else {
            1
        };
    }
    if words.get(i)? != "worktree" || words.get(i + 1)? != "remove" {
        return None;
    }
    words[i + 2..].iter().any(|w| w == "--force" || w == "-f").then(|| {
        "worktree-force: a forced removal can delete work nobody pushed (2026-11-17: both builds of the night used it). Run `dev/board-window/target/release/prw-dev run target-sweep drop <path>` first, which deletes the build folder, then the plain `git worktree remove <path>`. If that still refuses, do not force it: report the files left.".into()
    })
}

fn pkill_self(words: &[String], cmd: &str) -> Option<String> {
    let has_f = words
        .iter()
        .skip(1)
        .any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('f'));
    if !has_f {
        return None;
    }
    let pattern = words.iter().skip(1).find(|w| !w.starts_with('-'))?;
    let hit = match Regex::new(pattern) {
        Ok(re) => re.is_match(cmd),
        Err(_) => cmd.contains(pattern.as_str()),
    };
    hit.then(|| {
        "pkill-self: the pattern matches this command's own text, so it kills the calling shell. Write one letter in brackets, `kill $(cat dev/state/prw-dev.pid)`.".into()
    })
}

fn pkill_wide(words: &[String]) -> Option<String> {
    let has_f = words
        .iter()
        .skip(1)
        .any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('f'));
    if !has_f {
        return None;
    }
    let pattern: String = words
        .iter()
        .skip(1)
        .find(|w| !w.starts_with('-'))?
        .chars()
        .filter(|c| !matches!(c, '[' | ']'))
        .collect();
    let home = std::env::var("HOME").unwrap_or_default();
    let named =
        pattern.starts_with('/') || (!home.is_empty() && pattern.contains(&format!("{home}/")));
    (!named).then(|| {
        "pkill-wide: the pattern can end other sessions' and the runners' processes (2026-11-14 it stopped a full suite). Name your own folder in it, `pkill -f '<your folder>/[t]arget'`, or `kill <pid>` of what you started.".into()
    })
}

pub(crate) fn segments(cmd: &str) -> Vec<Vec<String>> {
    let (mut out, mut words, mut word) = (Vec::new(), Vec::new(), String::new());
    let (mut quote, mut has_word) = (None::<char>, false);
    let end_word = |words: &mut Vec<String>, word: &mut String, has: &mut bool| {
        if *has {
            words.push(std::mem::take(word));
        }
        *has = false;
    };
    for c in cmd.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => (quote, has_word) = (Some(c), true),
            (None, ' ' | '\t') => end_word(&mut words, &mut word, &mut has_word),
            (None, ';' | '&' | '|' | '\n' | '(' | ')') => {
                end_word(&mut words, &mut word, &mut has_word);
                if !words.is_empty() {
                    out.push(std::mem::take(&mut words));
                }
            }
            (None, c) => (word.push(c), has_word = true).1,
        }
    }
    end_word(&mut words, &mut word, &mut has_word);
    if !words.is_empty() {
        out.push(words);
    }
    out
}

fn stdin_script(cmd: &str) -> bool {
    let re = lazy_regex::regex!(r"(?m)(?:^|[;&(])\s*(?:python3?|node|perl|ruby)\s+-(?:\s|$)(.*)$");
    let fed = re.captures_iter(cmd).all(|c| c[1].contains('<'));
    !fed
}

fn wait_loop(cmd: &str) -> bool {
    let stripped = strip_heredocs(cmd);
    let cmd = stripped.as_str();
    let loop_re = lazy_regex::regex!(r#"(?:^|[;&|(\n\s'"])(?:until|while)\b"#);
    let timeout_re = lazy_regex::regex!(r"\btimeout\s+\d+");
    let deadline_re = lazy_regex::regex!(r#"\bdate\s+['"]?\+%s\b|\bSECONDS\b"#);
    let do_re = lazy_regex::regex!(r"\bdo\b");
    let done_re = lazy_regex::regex!(r"\bdone\b");
    let sleep_re = lazy_regex::regex!(r"\bsleep\b");
    loop_re.find_iter(cmd).any(|m| {
        let prefix = statement_prefix(&cmd[..m.start()]);
        if timeout_re.is_match(prefix) {
            return false;
        }
        let after = &cmd[m.end()..];
        let Some(do_m) = do_re.find(after) else {
            return false;
        };
        let rest = &after[do_m.end()..];
        let end = done_re
            .find(rest)
            .map_or(after.len(), |d| do_m.end() + d.start());
        let body = &after[do_m.end()..end];
        sleep_re.is_match(body) && !deadline_re.is_match(&after[..end])
    })
}

fn statement_prefix(before: &str) -> &str {
    let bytes = before.as_bytes();
    let mut start = 0;
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if b == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if in_double {
            if b == b'"' {
                in_double = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' => in_single = true,
            b'"' => in_double = true,
            b';' | b'\n' => start = i + 1,
            b'&' if bytes.get(i + 1) == Some(&b'&') => {
                start = i + 2;
                i += 2;
                continue;
            }
            b'|' if bytes.get(i + 1) == Some(&b'|') => {
                start = i + 2;
                i += 2;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    &before[start..]
}

fn strip_heredocs(cmd: &str) -> String {
    let open_re =
        lazy_regex::regex!(r#"(?:^|[^<])<<(-?)\s*(?:'([^']+)'|"([^"]+)"|\\?([A-Za-z0-9_.-]+))"#);
    let mut out = Vec::new();
    let mut pending: std::collections::VecDeque<(String, bool)> = std::collections::VecDeque::new();
    for line in cmd.lines() {
        if let Some((delim, strip_tabs)) = pending.front() {
            let trimmed = if *strip_tabs {
                line.trim_start_matches('\t')
            } else {
                line
            };
            if trimmed == delim {
                pending.pop_front();
            }
            continue;
        }
        out.push(line);
        for cap in open_re.captures_iter(line) {
            let strip_tabs = cap.get(1).is_some_and(|m| m.as_str() == "-");
            if let Some(delim) = cap
                .get(2)
                .or_else(|| cap.get(3))
                .or_else(|| cap.get(4))
                .map(|m| m.as_str().to_string())
            {
                pending.push_back((delim, strip_tabs));
            }
        }
    }
    out.join("\n")
}

fn sleep_poll(cmd: &str) -> bool {
    let stripped = strip_heredocs(cmd);
    segments(&stripped).iter().any(|words| {
        let mut rest = words
            .iter()
            .map(String::as_str)
            .skip_while(|w| w.contains('=') || matches!(*w, "do" | "then" | "else" | "elif" | "!"));
        if rest.next() != Some("sleep") {
            return false;
        }
        let total: f64 = rest.filter_map(parse_sleep_secs).sum();
        total >= 30.0
    })
}

fn parse_sleep_secs(arg: &str) -> Option<f64> {
    let (num, mult) = match arg.as_bytes().last() {
        Some(b's') => (&arg[..arg.len() - 1], 1.0),
        Some(b'm') => (&arg[..arg.len() - 1], 60.0),
        Some(b'h') => (&arg[..arg.len() - 1], 3600.0),
        Some(b'd') => (&arg[..arg.len() - 1], 86400.0),
        _ => (arg, 1.0),
    };
    let value: f64 = num.parse().ok()?;
    let secs = value * mult;
    (secs.is_finite() && secs >= 0.0).then_some(secs)
}
