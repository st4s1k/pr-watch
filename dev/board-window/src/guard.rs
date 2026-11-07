// The dev session's guard (`dev-guard`, a PreToolUse hook): a tool call that repeats a known mechanical mistake is
// refused with the reason and the way out. `refusal` reads the hook's JSON and decides; RULES is the list `dev-guard
// --list` prints. Anything it cannot read is allowed (the maintainer, 2026-11-02: mechanical rules become checks).
use regex::Regex;
use jiff::civil::DateTime;
use serde_json::Value;

/// (name, why): one line each for `dev-guard --list`
pub const RULES: &[(&str, &str)] = &[
    ("stash", "git stash without a message, and stash pop: the stash is shared by every worktree and session"),
    ("pkill-self", "pkill/pgrep -f with a pattern that matches its own command line: it kills the calling shell"),
    ("airport", "networksetup -getairportnetwork says Wi-Fi is off on working Wi-Fi: use the curl check"),
    ("wide-glob", "a ** glob over the whole Workspace folder runs for minutes: grep the writer's code for the path"),
    ("queue-edit", "an edit to a file under dev/queue/ is lost: use run-queue.sh queue-add"),
    ("agent-model", "an agent with no model runs on Opus: name sonnet, or opus for a hard bug"),
    ("quiz-decisions", "a quiz whose words match DECISIONS.md lines is held once, with the lines (held.rs)"),
    ("quiz-away", "a quiz in mode night, remote or backpack, or on a turn the settle mod's resume started and the maintainer has typed nothing in, is refused (away.rs)"),
    ("note-time", "a note written into dev/topics/ or dev/memory/ with a time later than the clock: run date in a call of its own (notetime.rs)"),
    ("session-message", "a message to a PR Watch session is held once: DECISIONS lines, and what the session's guard refuses (held.rs)"),
    ("quiz-png", "a quiz that names a .png the session never read is held once: read the picture and open it first (pngread.rs)"),
    ("build-load", "a build agent while the load is above twice the cores, the runners' hold: one build at a time, wait for the load"),
];

/// The reason to refuse this tool call, or None to allow it
pub fn refusal(hook: &Value) -> Option<String> {
    refusal_at(hook, jiff::Zoned::now().datetime())
}

/// `refusal` with the local clock given (a test sets it)
pub fn refusal_at(hook: &Value, now: DateTime) -> Option<String> {
    refusal_with_load(hook, now, system_load())
}

/// `refusal_at` with the load given too: (1-minute load, cores), None when unreadable (a test sets it)
pub fn refusal_with_load(hook: &Value, now: DateTime, load: Option<(f64, usize)>) -> Option<String> {
    let input = hook.get("tool_input")?;
    let text = |k: &str| input.get(k).and_then(Value::as_str);
    let tool = hook.get("tool_name")?.as_str()?;
    if let Some(late) = crate::notetime::refusal(tool, input, now) {
        return Some(late);
    }
    match tool {
        "Bash" => bash(text("command")?),
        "Glob" => glob(text("path")?, text("pattern").unwrap_or("")),
        "Edit" | "Write" => text("file_path").filter(|p| p.contains("/dev/queue/")).map(|_| {
            "queue-edit: never edit a file under dev/queue/. Remove it and run `run-queue.sh queue-add`.".to_string()
        }),
        "Agent" => agent(input, load),
        _ => None,
    }
}

fn bash(cmd: &str) -> Option<String> {
    if cmd.contains("-getairportnetwork") {
        return Some("airport: it says Wi-Fi is off on working Wi-Fi. Use `curl -sS -m 8 -o /dev/null -w \"%{http_code}\" https://<GitHub host>/api/v3/`.".into());
    }
    if cmd.contains("Workspace/**") {
        return Some(wide_glob_message());
    }
    segments(cmd).iter().find_map(|words| {
        let first = words.iter().find(|w| !w.contains('='))?.as_str();
        match first {
            "git" => stash(words),
            "pkill" | "pgrep" => pkill_self(words, cmd),
            _ => None,
        }
    })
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

fn agent(input: &Value, load: Option<(f64, usize)>) -> Option<String> {
    let kind = input.get("subagent_type").and_then(Value::as_str);
    if let Some(held) = kind.filter(|k| *k == "build" || k.ends_with("(build)")).and_then(|_| build_load(load?)) {
        return Some(held);
    }
    let no_model = input.get("model").and_then(Value::as_str).is_none_or(str::is_empty);
    (no_model && matches!(kind, None | Some("general-purpose") | Some("Plan"))).then(|| {
        "agent-model: name a model. sonnet for work, opus only for a design debate or a hard bug (dev/specs/model-effort-tree.md).".into()
    })
}

/// The Mac's 1-minute load and its cores; None when either cannot be read
fn system_load() -> Option<(f64, usize)> {
    let mut one = [0f64; 1];
    // SAFETY: getloadavg fills at most the one slot we give it.
    let got = unsafe { libc::getloadavg(one.as_mut_ptr(), 1) };
    let cores = std::thread::available_parallelism().ok()?.get();
    (got >= 1).then_some((one[0], cores))
}

// A build agent waits while the load is above the runners' hold, twice the cores. 2026-11-07, the dev chat added it:
// three times it started builds beside the runners, and the load reached 218 on 10 cores.
fn build_load((load, cores): (f64, usize)) -> Option<String> {
    let hold = 2 * cores;
    (load > hold as f64).then(|| {
        format!("build-load: the load is {load:.0} on {cores} cores, above the runners' hold of {hold}. One build agent at a time: wait until the load is under {hold} (an until-loop in Bash run_in_background), or send \"go\" to a build agent that already waits.")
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
        "pkill-self: the pattern matches this command's own text, so it kills the calling shell. Write one letter in brackets, `pkill -f '[p]rw-dev'` or `kill $(cat dev/state/prw-dev.pid)`.".into()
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
