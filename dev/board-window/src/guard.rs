// The dev session's guard (`dev-guard`, a PreToolUse hook): a tool call that repeats a known mechanical mistake is
// refused with the reason and the way out. `refusal` reads the hook's JSON and decides; RULES is the list `dev-guard
// --list` prints. Anything it cannot read is allowed (the maintainer, 2026-11-02: mechanical rules become checks).
use regex::Regex;
use jiff::civil::{Date, DateTime};
use serde_json::Value;
use std::sync::OnceLock;

/// (name, why): one line each for `dev-guard --list`
pub const RULES: &[(&str, &str)] = &[
    ("stash", "git stash without a message, and stash pop: the stash is shared by every worktree and session"),
    ("stdin-script", "a bare `python3 -` (or node, perl, ruby) with nothing fed in waits on stdin and hangs the shell line: use a heredoc or a file"),
    ("worktree-force", "git worktree remove with --force or -f can delete work nobody pushed: run prw-dev run target-sweep drop <path> first, then remove plainly, and report the files left if it still refuses"),
    ("pkill-self", "pkill/pgrep -f with a pattern that matches its own command line: it kills the calling shell"),
    ("pkill-wide", "pkill -f with a pattern that names no absolute folder: it ends what other sessions and the runners run"),
    ("airport", "networksetup -getairportnetwork says Wi-Fi is off on working Wi-Fi: use the curl check"),
    ("wide-glob", "a ** glob over the whole Workspace folder runs for minutes: grep the writer's code for the path"),
    ("queue-edit", "an edit to a file under dev/queue/ is lost: use prw-dev run queuedir replace, replace-part or drop-part, or queue-add"),
    ("agent-model", "an agent with no model runs on Opus: name sonnet, or opus for a hard bug"),
    ("agent-max", "an agent at effort max on Sonnet or Opus. A plan or a decision runs on Fable at high. Research (a dig, a search, a review) runs on Opus at xhigh, and so does any work while Fable is at its limit"),
    ("rm-glob", "an rm with a glob and no nullglob: in zsh a glob with no match stops the whole command, and the rest is not removed"),
    ("pipe-exit", "a check piped into tail or head gives tail's exit, so the next step runs even when the check failed: run the check on its own and read its exit, or read $pipestatus[1]"),
    ("quiz-decisions", "a quiz whose words match the titles and Then lines of decisions/ files is held once, with the lines (held.rs)"),
    ("quiz-away", "a quiz in mode away, or on a turn the settle mod's resume started and the maintainer has typed nothing in, is refused (away.rs)"),
    ("note-time", "a note written into dev/topics/ or dev/memory/ with a time later than the clock: run date in a call of its own (guard.rs)"),
    ("session-message", "a message to a PR Watch session is held once: decision lines, and what the session's guard refuses (held.rs)"),
    ("quiz-png", "a quiz that names a .png the session never read is held once: read the picture and open it first (held.rs)"),
    ("quiz-png-open", "a quiz that names a picture is held once when no `open <png>` ran since the maintainer's last message, or a .png path in the turn's words is not absolute (held.rs)"),
    ("quiz-words", "a quiz with code words (a backtick, ::, a code file name, snake_case, fn, a () call, an option named by a letter) is held once (quizwords.rs)"),
    ("relative-link", "a reply that links a file by a relative path, not file:///, goes back once at the Stop hook (openquestion.rs)"),
    ("worker-quiz", "a quiz from a tab with a name other than pr-watch-dev: a worker tab reports to the dev chat, it never quizzes the maintainer (devchat.rs)"),
];

/// The guard's check of one tool call
pub struct Guard;

impl Guard {
    /// The reason to refuse this tool call, or None to allow it
    pub fn refusal(hook: &Value) -> Option<String> {
        Self::refusal_at(hook, jiff::Zoned::now().datetime())
    }

    /// `refusal` with the local clock given (a test sets it)
    pub fn refusal_at(hook: &Value, now: DateTime) -> Option<String> {
        let input = hook.get("tool_input")?;
        let text = |k: &str| input.get(k).and_then(Value::as_str);
        let tool = hook.get("tool_name")?.as_str()?;
        if let Some(late) = note_time(tool, input, now) {
            return Some(late);
        }
        match tool {
            "Bash" => bash(text("command")?),
            "Glob" => glob(text("path")?, text("pattern").unwrap_or("")),
            "Edit" | "Write" => text("file_path").filter(|p| p.contains("/dev/queue/")).map(|_| {
                "queue-edit: never edit a file under dev/queue/. Change an item with `prw-dev run queuedir replace <lane> <item> <file>` (whole text, first part), `replace-part <lane> <item> <part> <file>` (one part) or `drop-part <lane> <item> <part> <why>` (take a part out); a new item: `prw-dev run queue-add`.".to_string()
            }),
            "Agent" => agent(input),
            "AskUserQuestion" => crate::devchat::DevChat::name(hook).filter(|name| name != crate::devchat::NAME).map(|name| {
                format!("worker-quiz: this tab ({name}) never quizzes the maintainer. Report to pr-watch-dev with SendMessage and let it ask.")
            }),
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
    segments(cmd).iter().find_map(|words| {
        let first = words.iter().find(|w| !w.contains('='))?.as_str();
        match first {
            "git" => stash(words).or_else(|| worktree_force(words)),
            "pkill" => pkill_self(words, cmd).or_else(|| pkill_wide(words)),
            "pgrep" => pkill_self(words, cmd),
            _ => None,
        }
    })
}

fn rm_glob(cmd: &str) -> bool {
    let rm = Regex::new(r"(^|[;&|(\s])rm\s[^;&|\n]*\*").expect("regex");
    rm.is_match(cmd) && !cmd.contains("nullglob") && !cmd.contains("(N)")
}

// A pipeline that ends in tail or head, then `&&` or `||` right after it, or a `$?` read later in the command
fn pipe_exit(cmd: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"\|\s*(?:tail|head)\b(?:[^;&|\n]|\d?>&\d)*(?:&&|\|\||[\s\S]*\$\?)").expect("regex")
    });
    re.is_match(cmd)
}

fn wide_glob_message() -> String {
    "wide-glob: a ** over the whole Workspace folder runs for minutes. Grep the writer's code for the path.".into()
}

fn glob(path: &str, pattern: &str) -> Option<String> {
    let path = path.trim_end_matches('/');
    let home = std::env::var("HOME").unwrap_or_default();
    let wide = (!home.is_empty() && path == format!("{home}/Workspace"))
        || path.ends_with("/pr-watch-work")
        || path.ends_with("/pr-watch-work.noindex");
    (wide && pattern.contains("**")).then(wide_glob_message)
}

fn agent(input: &Value) -> Option<String> {
    let kind = input.get("subagent_type").and_then(Value::as_str);
    let model = input.get("model").and_then(Value::as_str).unwrap_or_default();
    let max = input.get("effort").and_then(Value::as_str) == Some("max");
    if max && kind != Some("fork") && model != "fable" {
        return Some("agent-max: no agent runs at max on Sonnet or Opus. A plan or a decision that would need max runs on Fable at high. Research that would need max (a dig, a search, a review) runs on Opus at xhigh. So does any work while Fable is at its limit (DECISIONS \"The dev chat's agents run on Sonnet; a plan that needs max runs on Fable at high, and research on Opus at xhigh\").".into());
    }
    let no_model = input.get("model").and_then(Value::as_str).is_none_or(str::is_empty);
    (no_model && matches!(kind, None | Some("general-purpose") | Some("Plan"))).then(|| {
        "agent-model: name a model. sonnet for work, opus only for a design debate or a hard bug (dev/specs/model-effort-tree.md).".into()
    })
}

// `git [-C x] stash ...`: a bare stash, pop, and push without -m are refused
fn stash(words: &[String]) -> Option<String> {
    let mut i = 1;
    while i < words.len() && words[i].starts_with('-') {
        i += if matches!(words[i].as_str(), "-C" | "-c") { 2 } else { 1 };
    }
    if words.get(i)? != "stash" {
        return None;
    }
    let rest = &words[i + 1..];
    let has_message = |w: &[String]| w.iter().any(|a| a == "-m" || a == "--message" || a.starts_with("--message="));
    let bad = match rest.first().map(String::as_str) {
        None => true,
        Some("pop") => true,
        Some("push") => !has_message(&rest[1..]),
        Some(a) if a.starts_with('-') => !has_message(rest),
        Some(_) => false,
    };
    bad.then(|| {
        "stash: the stash is shared by every worktree and session. Set work aside with a WIP commit; if you must, `git stash push -m <tag>`, then `git stash apply <sha>`, never pop.".into()
    })
}

// `git [-C x] worktree remove ... --force` (or -f): refused, a forced removal can delete work nobody pushed
fn worktree_force(words: &[String]) -> Option<String> {
    let mut i = 1;
    while i < words.len() && words[i].starts_with('-') {
        i += if matches!(words[i].as_str(), "-C" | "-c") { 2 } else { 1 };
    }
    if words.get(i)? != "worktree" || words.get(i + 1)? != "remove" {
        return None;
    }
    words[i + 2..].iter().any(|w| w == "--force" || w == "-f").then(|| {
        "worktree-force: a forced removal can delete work nobody pushed (2026-11-17: both builds of the night used it). Run `dev/board-window/target/release/prw-dev run target-sweep drop <path>` first, which deletes the build folder, then the plain `git worktree remove <path>`. If that still refuses, do not force it: report the files left.".into()
    })
}

// `pkill -f <pattern>`: refused when the pattern, as a regex, matches the whole command text
fn pkill_self(words: &[String], cmd: &str) -> Option<String> {
    let has_f = words.iter().skip(1).any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('f'));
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

// `pkill -f <pattern>`: refused when the pattern names no absolute folder (it ends other sessions' and the runners' processes)
fn pkill_wide(words: &[String]) -> Option<String> {
    let has_f = words.iter().skip(1).any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('f'));
    if !has_f {
        return None;
    }
    let pattern: String = words.iter().skip(1).find(|w| !w.starts_with('-'))?.chars().filter(|c| !matches!(c, '[' | ']')).collect();
    let home = std::env::var("HOME").unwrap_or_default();
    let named = pattern.starts_with('/') || (!home.is_empty() && pattern.contains(&format!("{home}/")));
    (!named).then(|| {
        "pkill-wide: the pattern can end other sessions' and the runners' processes (2026-11-14 it stopped a full suite). Name your own folder in it, `pkill -f '<your folder>/[t]arget'`, or `kill <pid>` of what you started.".into()
    })
}

// The command's words, split at ; & | and newlines outside quotes; quotes removed
fn segments(cmd: &str) -> Vec<Vec<String>> {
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

// A stdin script (`python3 -`, `node -` …) that starts a command, not fed by a pipe, with no `<` on its own line
fn stdin_script(cmd: &str) -> bool {
    let re = Regex::new(r"(?m)(?:^|[;&(])\s*(?:python3?|node|perl|ruby)\s+-(?:\s|$)(.*)$").unwrap();
    let fed = re.captures_iter(cmd).all(|c| c[1].contains('<'));
    !fed
}

// The note-time rule: a note written into dev/topics/ or dev/memory/ whose time is later than the clock is
// refused (the maintainer, 2026-11-06: the dev chat guessed times ahead of `date` seven times on 2026-11-05 and 06). Only
// the times a note leads with are read: a bullet's "- HH:MM", a heading's "(date HH:MM)", "Opened: date HH:MM", and the
// "(date HH:MM)" after a line's first words. Quoted lines and times inside a sentence are not read.
const DATE: &str = r"(?P<d>\d{4}-\d{2}-\d{2})";
const TIME: &str = r"(?P<h>\d{2}):(?P<m>\d{2})";

/// The four note-head shapes; each names the time h:m and, when it has one, the date d
fn heads() -> &'static [Regex] {
    static HEADS: OnceLock<Vec<Regex>> = OnceLock::new();
    HEADS.get_or_init(|| {
        [
            format!(r"^- {TIME}(?: \({DATE}\))?(?:[.,\s]|$)"),
            format!(r"^##.*\({DATE} {TIME}\)"),
            format!(r"Opened: {DATE} {TIME}"),
            format!(r"^(?:- )?\w[^()>]{{0,60}}?\({DATE} {TIME}\)"),
        ]
        .iter()
        .map(|p| Regex::new(p).expect("note-time pattern"))
        .collect()
    })
}

/// The refusal for this Bash, Write or Edit call, or None: it writes into dev/topics/ or dev/memory/ a note time past `now`
fn note_time(tool: &str, input: &Value, now: DateTime) -> Option<String> {
    let text = |k: &str| input.get(k).and_then(Value::as_str);
    let (target, body) = match tool {
        "Bash" => (text("command")?, text("command")?),
        "Write" => (text("file_path")?, text("content")?),
        "Edit" => (text("file_path")?, text("new_string")?),
        _ => return None,
    };
    if !["dev/topics/", "dev/memory/"].iter().any(|d| target.contains(d)) {
        return None;
    }
    body.lines().filter(|l| !l.trim_start().starts_with('>')).find_map(|line| later_than(line, now))
}

fn later_than(line: &str, now: DateTime) -> Option<String> {
    let (hour, minute) = (now.hour() as i32, now.minute() as i32);
    heads().iter().find_map(|re| {
        let c = re.captures(line)?;
        let (h, m) = (c["h"].parse::<i8>().ok()?, c["m"].parse::<i8>().ok()?);
        let date = c.name("d").and_then(|d| d.as_str().parse::<Date>().ok());
        let ahead = match date {
            Some(d) => d.at(h, m, 0, 0) > now.date().at(hour as i8, minute as i8, 0, 0),
            // no date: today, unless it is over 12 hours ahead (at 00:06 "23:56" is yesterday)
            None => (1..=720).contains(&(h as i32 * 60 + m as i32 - hour * 60 - minute)),
        };
        let time = match date {
            Some(d) => format!("{d} {h:02}:{m:02}"),
            None => format!("{h:02}:{m:02}"),
        };
        ahead.then(|| {
            format!("{time} is later than now ({hour:02}:{minute:02}): run date in a call of its own, then write the note with the time it printed.")
        })
    })
}
