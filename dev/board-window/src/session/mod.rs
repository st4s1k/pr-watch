// One headless Claude session, in Rust (part 6 of the dev tools' move, the sixth slice: `prw-dev run session`, cmd.rs; it was
// runner/ts/session.ts): it starts once ready (waits.rs); one the network or a Pause cut off goes on in the same session when
// it is green again, and so does one that ended while its background task still ran (claude -p stops it 10 min after the last
// turn; 2026-10-09: a build's review agent so, no READY line, the runner stopped), told to run it again in the foreground (at
// most 6 times in all). Its model, effort and workflows: the dev board's for the runner's lane and the session's stage
// (settingsline.rs, read once: a session keeps them to its end; "default": no --model, no --effort, Claude Code's own); the
// one retry of a failed build or fix always Opus, high. A build or fix tries Antigravity first when the lane runs on it
// (agy.rs). Its answer, the last READY, WAITING, FAILED or PARKED line, and how it ended (ends.rs) go back to its caller as an
// `End`. Its prompt opens with runner/charter.md, who does what (the maintainer, 2026-10-08: "maybe it shouldn't be a memory,
// but something a watchdog knows"). Nothing it does shows on the maintainer's screen: its prompt says so and a guard refuses
// what would (texts.rs). Pure: the runner's world comes in as a `World`, the real one is world.rs.
pub mod agy;
pub mod cmd;
pub mod ends;
pub mod settingsline;
pub mod tell;
mod texts;
pub mod waits;
pub mod world;

pub use texts::{cut_off_prompt, fill_prompt, guard_settings, model_note, BACKGROUND_PROMPT, NO_WAKEUPS, SCREEN_RULE, WORKFLOWS_NOTE};

use crate::reader::agy::AgyCatalog;
use crate::reader::settings::JOBS;
use crate::ship::macwait::Hold;
use agy::{agy_args, agy_effort, agy_name, is_fable, not_claudes, pool_name, pools_of, refusal_line, refusal_until, refused, tokens_line, Pool, Quota, AGY_GOES_ON, TOO_LOW};
use ends::{background_stopped, credit_gone, fable_limited, limit_line, limit_wait, limited, login_end, no_reset, offline, LimitWait};
use jiff::Timestamp;
use serde::Serialize;
use serde_json::Value;

pub const MOST_CUTS: u32 = 6; // a cut-off session goes on at most this many times
pub const AFTER_DROP: u64 = 60; // seconds before it goes on after the API dropped, the network up

/// A session's settings as the settings tool says them: "" when not said
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    pub model: String,
    pub effort: String,
    pub flows: String,
}

/// The settings of a retry: Opus, high (the maintainer, 2026-10-15: "choose apropriate efforts plz")
pub fn retry() -> Settings {
    Settings { model: "opus".into(), effort: "high".into(), flows: String::new() }
}

/// What a caller says of the session it starts: the item's size (S, M, L, XL; the settings' "by size"), a retry (Opus, high:
/// the one more session after a failed build or fix), its own settings, not the lane's (queue-add's fold question), the plan
/// sessions this build follows and the failed builds it takes over from (their answer files' names, kept in its .how for what
/// the item cost), the runner's stop (`ends`, a lane id): its coming ends the wait while paused, the session not started
/// again; `over`: ends the wait too, at each look
#[derive(Default)]
pub struct Opts<'a> {
    pub size: String,
    pub retry: bool,
    pub settings: Option<Settings>,
    pub plans: Vec<String>,
    pub before: Vec<String>,
    pub ends: String,
    pub over: Option<&'a mut dyn FnMut() -> bool>,
}

/// An `over` that ends a wait at its second look: a session that may not start at once is not waited for (queue-add's fold
/// question)
pub fn second_look() -> impl FnMut() -> bool {
    let mut looks = 0;
    move || {
        looks += 1;
        looks > 1
    }
}

/// How a session ended, as its caller reads it (JSON, with node's names): its result line ("" when none), its answer file,
/// whether the account's usage limit (Fable's alone: `fable_limit`), the network, its login or the API credit stopped it, how
/// long to wait for that limit, the model it ran on (the lane's; for "default" the one Claude Code said it started on, ""
/// when none), and whether its stop came while it waited to start again
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct End {
    pub result: String,
    pub answer: String,
    pub limited: bool,
    pub fable_limit: bool,
    pub offline: bool,
    pub login: bool,
    pub credit: bool,
    pub limit_wait: LimitWait,
    pub model: String,
    pub stopped: bool,
}

/// What a session needs of the world: the waits (the holds, the health check, the login and its probe, the ticket sessions
/// that wait for the Mac), the lane's settings and source, the answer files, claude itself, Antigravity's files, git and the cost
pub trait World {
    /// The Stop's record (state/STOPPED), "" when none
    fn stopped(&mut self) -> String;
    /// The top Pause or the runner's own
    fn paused(&mut self) -> bool;
    /// Its stop came: a lane id, or STOPPED for the board's Stop ("": never)
    fn came(&mut self, stop: &str) -> bool;
    /// This lane waits by a rule, with its words ("" ends it)
    fn waiting(&mut self, why: &str);
    /// The health check: none when green, else its "red: <why>"
    fn red(&mut self) -> Option<String>;
    /// state/login-failed, "" when none: "<HH:MM>\n<probed, seconds since 1970>"
    fn login_read(&mut self) -> String;
    fn login_write(&mut self, text: &str);
    fn login_clear(&mut self);
    /// The time now, in seconds since 1970
    fn seconds(&mut self) -> i64;
    /// HH:MM now
    fn clock(&mut self) -> String;
    /// claude -p "Say ok" on the cheapest model: true when it answers
    fn probe(&mut self) -> bool;
    /// True while a ticket session waits for the Mac, its line said once (ship/macwait.rs's `holds`)
    fn mac_holds(&mut self, h: &mut Hold) -> bool;
    /// A queue.log line
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
    /// runner/charter.md: who does what, the maintainer's intent
    fn charter(&mut self) -> String;
    /// "" the feature runner, bugs, testfix, tools or refactor
    fn lane(&mut self) -> String;
    /// The runner whose own Pause holds it (queue, bugs, tools; "" none)
    fn pauses(&mut self) -> String;
    /// The lock the runner holds: it starts while stopping now
    fn held(&mut self) -> String;
    /// claude's --settings: the screen guard's
    fn guard(&mut self) -> String;
    /// claude's --mcp-config
    fn mcp(&mut self) -> String;
    fn now(&mut self) -> Timestamp;
    /// This lane's settings for that stage and item size ("" unknown)
    fn settings(&mut self, stage: &str, size: &str) -> Settings;
    /// A new answer file: sessions/<time>-<label>.txt
    fn answer_file(&mut self, label: &str) -> String;
    /// Names the session to its caller (the ship beside)
    fn started(&mut self, answer: &str);
    fn write(&mut self, path: &str, text: &str);
    /// "" when none
    fn read(&mut self, path: &str) -> String;
    /// claude <args> (`bin`: claude or agy) in its folder, until it ends; its stream through `live` (the tmux pane, live.log,
    /// <answer> and its .sid, a conversation id for agy), its pid in <answer>.pid
    fn claude(&mut self, answer: &str, label: &str, args: &[String], bin: &str);
    /// What this lane's or job's sessions run on now, read each run
    fn source(&mut self, pool: Pool, stage: &str) -> String;
    /// runner/prompt-agy.md: what an Antigravity session is told more
    fn agy_note(&mut self) -> String;
    /// Antigravity's models and efforts, as the devboard last read them (state/agy-models.json); the fallback list when none
    fn agy_catalog(&mut self) -> AgyCatalog {
        AgyCatalog::fallback("no list was read")
    }
    /// A pool of Antigravity refused (at `left` % when the last read said): it rests until then (seconds since 1970), said once
    fn agy_refused(&mut self, words: &str, until: i64, pool: Pool, left: Option<u8>);
    /// The pool's last quota read
    fn agy_quota(&mut self, pool: Pool) -> Option<Quota>;
    /// A pool with under TOO_LOW % left: it rests until its refill, said once
    fn agy_skipped(&mut self, pool: Pool, q: &Quota);
    /// A session on it ended with no result and no refusal: how many in a row
    fn agy_missed(&mut self, pool: Pool) -> u32;
    /// A session on it answered
    fn agy_ok(&mut self, pool: Pool);
    /// The API credit ran out: the flag off, said once
    fn credit_used_up(&mut self, label: &str);
    /// The full sha of that commit in the session's folder: itself when it is one, the folder's HEAD when only that starts
    /// with it, "" when it is no commit
    fn commit_of(&mut self, sha: &str) -> String;
    /// What they cost, these sessions alone
    fn usage(&mut self, sids: &[String]) -> String;
}

/// The stage or job key a session's label takes its settings from: a job's own key for groom, docsweep, doctor and triage;
/// the lane's plan or build line for the rest
pub fn stage_of(label: &str) -> &str {
    match label {
        job if JOBS.iter().any(|(key, ..)| *key == job) => job,
        "plan" => "plan",
        "review" => "review",
        _ => "build",
    }
}

/// Its result: the last READY, WAITING, FAILED or PARKED line of its answer; a line wrapped in backticks or ** counts
/// (2026-10-15: a build ended with "`READY ...`" and the runner said "no result line")
pub fn result_of(answer: &str) -> String {
    let bare = |line: &str| {
        let mut l = line.trim();
        while let Some(rest) = l.strip_prefix('`').or_else(|| l.strip_prefix("**")) {
            l = rest;
        }
        while let Some(rest) = l.strip_suffix('`').or_else(|| l.strip_suffix("**")) {
            l = rest;
        }
        l.to_string()
    };
    let is_result = |l: &String| ["READY ", "WAITING ", "FAILED ", "PARKED "].iter().any(|word| l.starts_with(word));
    answer.split('\n').map(bare).rfind(is_result).unwrap_or_default()
}

/// Its READY with the sha made sure of (2026-10-25: a build answered a sha with its first 9 characters right and the rest
/// made up; the runner trusted it). A real commit: as it is. Only HEAD starts with it: HEAD, said in queue.log. Neither: a
/// FAILED answer. Not a sha ("-", a word, a path) and the words after the sha stay
pub fn sure_of(w: &mut dyn World, result: &str, label: &str) -> String {
    let mut words = result.splitn(3, ' ');
    let (word, sha, rest) = (words.next().unwrap_or(""), words.next().unwrap_or(""), words.next());
    let is_sha = (7..=40).contains(&sha.len()) && sha.bytes().all(|b| b.is_ascii_hexdigit());
    if word != "READY" || !is_sha {
        return result.to_string(); // a word or a path is no sha
    }
    let real = w.commit_of(sha);
    if real == sha {
        return result.to_string();
    }
    if real.is_empty() {
        return format!("FAILED {label} · the READY sha {sha} is not a commit");
    }
    w.say(&format!("  {label} session: the READY sha {sha} is not a commit, its folder's HEAD {real} starts the same: used"));
    [Some(word), Some(real.as_str()), rest].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// The session's name by its job, so the dev board's Sessions card and /resume say what each one is (the maintainer,
/// 2026-10-15: "I want normal, descriptive names/suffixes", over pr-watch-ef and pr-watch-e0): the label picks it, then the lane
pub fn session_name(lane: &str, label: &str) -> String {
    match (label, lane) {
        ("doctor" | "triage", _) => format!("pr-watch-{label}"),
        ("docsweep", _) => "pr-watch-docs".to_string(),
        (_, "tools") => "pr-watch-tools".to_string(),
        (_, "bugs") => "pr-watch-bugfix".to_string(),
        (_, "testfix" | "refactor") => format!("pr-watch-{lane}"),
        _ => "pr-watch-build".to_string(),
    }
}

/// claude's arguments: the prompt, the session to go on in, its name, the lane's model and effort, no wakeups, the screen
/// guard's settings, the MCP servers
pub fn claude_args(prompt: &str, sid: &str, s: &Settings, guard: &str, name: &str, mcp: &str) -> Vec<String> {
    let pair = |flag: &str, value: &str| if value.is_empty() { vec![] } else { vec![flag.to_string(), value.to_string()] };
    let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    [
        words(&["-p", prompt]),
        pair("--resume", sid),
        pair("--name", name),
        pair("--model", &s.model),
        words(&["--permission-mode", "auto"]),
        pair("--effort", &s.effort),
        words(&["--output-format", "stream-json", "--verbose", "--disallowedTools", NO_WAKEUPS, "--settings", guard, "--strict-mcp-config", "--mcp-config", mcp]),
    ]
    .concat()
}

/// The MCP servers a runner session starts: the user's own (`servers`: ~/.claude.json's), never the SonarQube one (it pulls a
/// docker image per session and makes macOS ask "node would like to access data from other apps"; the maintainer, 2026-10-24)
pub fn mcp_without(servers: Option<&Value>) -> String {
    let kept: serde_json::Map<String, Value> =
        servers.and_then(Value::as_object).into_iter().flatten().filter(|(name, _)| !name.to_lowercase().contains("sonar")).map(|(name, server)| (name.clone(), server.clone())).collect();
    serde_json::json!({ "mcpServers": kept }).to_string()
}

/// The lane's settings as the settings tool says them: "default" is Claude Code's own, so not passed
pub fn settings_of(said: &str) -> Settings {
    let mut words = said.split_whitespace();
    let mut own = || words.next().filter(|word| *word != "default").unwrap_or("").to_string();
    let (model, effort) = (own(), own());
    Settings { model, effort, flows: words.collect::<Vec<_>>().join(" ") }
}

#[derive(Serialize)]
struct Source<'a> {
    source: &'a str,
    model: &'a str,
    effort: &'a str,
    out_till: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<Review<'a>>,
}

/// The review after a build: its model and effort
#[derive(Serialize)]
struct Review<'a> {
    model: &'a str,
    effort: &'a str,
}

/// Where a run goes and on which model, for the dev board's runner row (<answer>.source, JSON): Antigravity with its model
/// and effort, or Claude with the lane's (empty for "default": the board reads what live saw), and when Antigravity is out
/// till when a Claude run follows a refusal (seconds since 1970, 0 for none); `review`: the settings of the review after this build
/// (an M, L or XL build), none for a session with no review after it
pub fn source_of(on_agy: bool, s: &Settings, pool: Pool, out_till: i64, review: Option<&Settings>) -> String {
    let review = review.map(|r| Review { model: &r.model, effort: &r.effort });
    let name = agy_name(s, pool);
    let source = if on_agy {
        Source { source: "antigravity", model: &name, effort: agy_effort(s), out_till: 0, review }
    } else {
        Source { source: "claude", model: &s.model, effort: &s.effort, out_till, review }
    };
    serde_json::to_string(&source).unwrap_or_default()
}

/// Why a session with no result line goes on in the same session: its queue.log words, what it is told, the seconds before
/// it goes on
struct GoesOn {
    said: &'static str,
    prompt: String,
    wait: u64,
}

/// Which of those (claude -p's own words before a guess from the network's), none when it ended for another reason
fn goes_on(w: &mut dyn World, text: &str, err: &str, on_agy: bool) -> Option<GoesOn> {
    if w.paused() {
        return Some(GoesOn { said: "cut off (paused by you)", prompt: cut_off_prompt(true), wait: 0 });
    }
    if !on_agy && background_stopped(err) {
        return Some(GoesOn { said: "ended while its background task ran (claude -p stopped it)", prompt: BACKGROUND_PROMPT.to_string(), wait: 0 });
    }
    offline(text, err).then(|| GoesOn { said: "cut off (the network or the API)", prompt: cut_off_prompt(false), wait: AFTER_DROP })
}

/// A pool with under TOO_LOW % left rests (the next look finds it resting)
fn low_pool(w: &mut dyn World, pool: Pool) -> bool {
    match w.agy_quota(pool) {
        Some(q) if q.percent < TOO_LOW => {
            w.agy_skipped(pool, &q);
            true
        }
        _ => false,
    }
}

/// What Claude Code's `fable` alias must mean (it needs Claude Code 2.1.321 or later; before that it is 5.1)
pub const FABLE_ID: &str = "claude-fable-5-2";

/// The effort a session had on Opus before its model went to Fable: a review or a groom high, a plan of an XL item max, any other xhigh
fn before_fable(label: &str, size: &str) -> &'static str {
    match (label, size) {
        ("review" | "groom", _) => "high",
        (_, "XL") => "max",
        _ => "xhigh",
    }
}

/// Whether an item of that size gets a review after its build: an M, L or XL item (an S item's tests, written first, are its
/// check; the maintainer, 2026-10-13: "yes I want fast development")
pub fn reviewed(size: &str) -> bool {
    matches!(size, "M" | "L" | "XL")
}

/// "default" for a setting that is not said
fn or_default(value: &str) -> &str {
    if value.is_empty() { "default" } else { value }
}

/// One session of `task` named `label` (plan, build, fix, rebase, doctor, triage, groom), until it answers or stops for good
pub fn session(w: &mut dyn World, task: &str, label: &str, mut opts: Opts) -> End {
    let stage = if opts.retry { "retry" } else { stage_of(label) };
    let s = match (opts.retry, opts.settings.take()) {
        (true, _) => retry(),
        (false, Some(own)) => own,
        (false, None) => w.settings(stage, &opts.size),
    };
    let ran_of = |model: &str, effort: &str| format!("{} · {} · workflows {}", or_default(model), or_default(effort), if s.flows.is_empty() { "off" } else { s.flows.as_str() });
    let ran = ran_of(&s.model, &s.effort);
    let review = (label == "build" && reviewed(&opts.size)).then(|| w.settings("review", &opts.size)); // what the review after this build runs on, for the board's row
    let listed = w.agy_catalog(); // Antigravity's models and efforts
    let mut cs = if not_claudes(&s.model, &listed) { Settings { model: String::new(), ..s.clone() } } else { s.clone() }; // the subscription has no Gemini and no GPT-OSS: its own default model
    let how = format!("{stage} · {ran}"); // the .how file; queue.log's line has the stage when label is not it
    let costs = if opts.plans.is_empty() && opts.before.is_empty() { String::new() } else { format!("{}\n{}\n", opts.plans.join(" "), opts.before.join(" ")) }; // the dev board adds these sessions to this one's cost
    let mut parts = vec![w.charter().trim().to_string(), task.to_string(), SCREEN_RULE.to_string()];
    if s.flows == "on" && label == "build" {
        parts.push(WORKFLOWS_NOTE.to_string());
    }
    if label == "build" || label == "fix" {
        parts.push(model_note(&s));
    }
    let base = parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n");
    let mut never = || false;
    let over: &mut dyn FnMut() -> bool = match opts.over.take() {
        Some(over) => over,
        None => &mut never,
    };
    let (lane, pauses, held) = (w.lane(), w.pauses(), w.held());
    let mut prompt = base.clone();
    let mut sid = String::new(); // the session (Claude) or conversation (agy) to go on in
    let mut sid_agy = false; // whether that is agy's
    let mut sids: Vec<String> = vec![]; // every Claude session id of this one (a cut one goes on as another)
    let mut answer = String::new();
    let mut result;
    let mut on_credit = true; // the one go on after the API credit ran out
    let mut cuts = 0;
    let mut on_agy;
    let mut out_till = 0; // when Antigravity's refusal ends, once it has refused here
    let pools = if is_fable(&s.model) { vec![] } else { pools_of(label, Some(&s)) }; // the Antigravity pools to try in turn, then the subscription; it has no Fable
    let mut at = 0; // the pool tried now
    let mut pool;
    loop {
        if !waits::ready(w, &opts.ends, &held, true, &mut *over) {
            // a stop while paused: what the item left stays
            let why = if over() { "not started, its item ended while it waited" } else { "not started again, the runner's STOP came while it waited" };
            w.say(&format!("  {label} session: {why}"));
            return End { result: String::new(), answer, limited: false, fable_limit: false, offline: false, login: false, credit: false, limit_wait: no_reset(), model: String::new(), stopped: true };
        }
        while at < pools.len() && (w.source(pools[at], stage) != "antigravity" || low_pool(w, pools[at])) {
            at += 1; // a pool resting, off or nearly spent is passed over
        }
        pool = pools.get(at.min(pools.len().saturating_sub(1))).copied().unwrap_or(Pool::Claude);
        on_agy = at < pools.len();
        if !sid.is_empty() && sid_agy != on_agy {
            sid.clear(); // the other source cannot go on in that one: the task again
            prompt = format!("{AGY_GOES_ON}\n\n{base}");
        }
        answer = w.answer_file(label);
        w.write(&format!("{answer}.how"), &format!("{how}\n{}\n{pauses}\n{costs}", if lane.is_empty() { "runner" } else { lane.as_str() })); // the dev board's Watch names it; a runner's own Pause finds its sessions by the third line
        w.started(&answer);
        w.write(&format!("{answer}.source"), &source_of(on_agy, if on_agy { &s } else { &cs }, pool, out_till, review.as_ref())); // where it runs, for the board's row
        if on_agy {
            let told = if sid.is_empty() { format!("{prompt}\n\n{}", w.agy_note()) } else { prompt.clone() };
            w.claude(&answer, label, &agy_args(&told, &sid, &s, pool, &listed), "agy");
        } else {
            let (guard, mcp) = (w.guard(), w.mcp());
            w.claude(&answer, label, &claude_args(&prompt, &sid, &cs, &guard, &session_name(&lane, label), &mcp), "claude");
        }
        let sid_text = w.read(&format!("{answer}.sid"));
        let own = sid_text.split('\n').next().unwrap_or("").to_string();
        if !own.is_empty() && !on_agy && !sids.contains(&own) {
            sids.push(own.clone());
        }
        let (text, err) = (w.read(&answer), w.read(&format!("{answer}.err")));
        result = sure_of(w, &result_of(&text), label);
        if !result.is_empty() {
            if on_agy {
                w.agy_ok(pool);
            }
            break;
        }
        if !on_agy && on_credit && credit_gone(&text, &err) {
            on_credit = false; // on the subscription from now: the same session goes on at once (a new one when none started), no cut
            w.credit_used_up(label);
            w.say(&format!("  {label} session: the API credit ran out: it goes on at once on the subscription"));
            if !sid_text.is_empty() {
                prompt = cut_off_prompt(false);
                sid = own;
            }
            sid_agy = false;
            continue;
        }
        if !on_agy && is_fable(&cs.model) && fable_limited(&text, &err) {
            // Fable's own limit: the session starts again at once on Opus at the effort the size had before (no wait, no holding)
            cs = Settings { model: "opus".into(), effort: before_fable(label, &opts.size).into(), flows: cs.flows.clone() };
            w.say(&format!("  {label} session: Fable's limit ({FABLE_ID}) is reached: it starts again at once on Opus at {}", cs.effort));
            (prompt, sid, sid_agy) = (base.clone(), String::new(), false);
            continue;
        }
        if !on_agy && login_end(&text, &err) {
            waits::login_failed(w); // the login is gone: the lanes wait for it, nothing is resumed
            break;
        }
        if let Some(on) = goes_on(w, &text, &err, on_agy).filter(|_| cuts < MOST_CUTS && !sid_text.is_empty()) {
            (sid, sid_agy) = (own, on_agy);
            cuts += 1;
            w.say(&format!("  {label} session {}: it goes on in the same session when it is green", on.said));
            prompt = on.prompt;
            if on.wait > 0 {
                w.sleep(on.wait); // the API dropped with the network up: not at once
            }
            continue;
        }
        if !on_agy {
            break;
        }
        // Antigravity ended with no result: Claude takes the task at once
        if refused(&err) || w.agy_missed(pool) >= 2 {
            let line = Some(refusal_line(&err)).filter(|line| !line.is_empty()).unwrap_or_else(|| "two sessions in a row ended with no result".to_string());
            out_till = refusal_until(&line, w.now()); // a refusal, or two ends in a row with none: it rests
            let left = w.agy_quota(pool).map(|q| q.percent);
            w.agy_refused(&line, out_till, pool, left);
        }
        at += 1; // the next pool, else Claude Code: this pool's rest holds only itself
        let mut next = at; // what runs next, as the top of the loop will pick it
        while next < pools.len() && w.source(pools[next], stage) != "antigravity" {
            next += 1;
        }
        let goes = pools.get(next).map_or("as a Claude Code session".to_string(), |pool| format!("on {}", pool_name(*pool)));
        w.say(&format!("  {label} session: Antigravity stopped partway: it goes on at once {goes}"));
        prompt = format!("{AGY_GOES_ON}\n\n{base}");
        sid.clear();
        sid_agy = false;
        cuts = 0; // Claude's cut-offs are counted from none
    }
    let used = if on_agy { tokens_line(w.read(&format!("{answer}.tokens")).trim().parse().unwrap_or(0)) } else { w.usage(&sids) };
    let shown = match (on_agy, pool) {
        (true, Pool::Claude) => ran.clone(),
        (true, _) => ran.replacen(or_default(&s.model), &agy_name(&s, pool), 1), // the log names the model that ran
        (false, _) => ran_of(&cs.model, &cs.effort),
    };
    let said = if result.is_empty() { format!("no result line (see {answer})") } else { result.clone() };
    w.say(&format!("  {label} session: {said} · {used} · {}", if stage == label { shown } else { format!("{stage} · {shown}") }));
    let (text, err) = (w.read(&answer), w.read(&format!("{answer}.err")));
    let model = if cs.model.is_empty() { w.read(&format!("{answer}.model")).trim().to_string() } else { cs.model.clone() };
    End {
        limited: limited(&text, &err),
        fable_limit: fable_limited(&text, &err),
        offline: offline(&text, &err),
        login: result.is_empty() && login_end(&text, &err),
        credit: credit_gone(&text, &err),
        limit_wait: limit_wait(&limit_line(&text, &err), w.now()),
        result,
        answer,
        model,
        stopped: false,
    }
}
