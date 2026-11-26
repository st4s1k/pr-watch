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
pub mod agylog;
mod asked;
pub mod chain;
pub mod cmd;
pub mod company;
mod end;
pub mod ends;
pub mod flags;
mod goeson;
pub mod keychain;
pub mod limitwait;
pub mod masters;
mod opts;
pub mod pool;
pub mod quota;
pub mod redact;
pub mod reset;
mod settings;
pub mod settingsline;
mod sourcefile;
pub mod tell;
mod texts;
pub mod waits;
pub mod world;

pub use end::End;
pub use opts::Opts;
pub use settings::Settings;
pub use texts::{Texts, BACKGROUND_PROMPT, NO_WAKEUPS, SCREEN_RULE, WORKFLOWS_NOTE};

use crate::reader::agy::AgyCatalog;
use crate::reader::settings::Source;
use crate::reader::settings::JOBS;
use crate::reader::sources::{EqualRow, Orders, Step};
use crate::ship::macwait::Hold;
use agy::{Agy, AGY_GOES_ON, TOO_LOW};
use chain::{Chain, ChainSources};
use ends::Ends;
use goeson::GoesOn;
use jiff::Timestamp;
use limitwait::LimitWait;
use masters::Masters;
use pool::Pool;
use quota::Quota;
use serde_json::Value;
use sourcefile::SourceFile;
use std::collections::BTreeMap;
use waits::Waits;

pub const MOST_CUTS: u32 = 6; // a cut-off session goes on at most this many times
pub const AFTER_DROP: u64 = 60; // seconds before it goes on after the API dropped, the network up
const ROOM_LOOK: u64 = 60; // seconds between two looks while only the subscription is left and the Claude week has no room

/// What a session needs of the world: the waits (the holds, the health check, the login and its probe, the ticket sessions
/// that wait for the Mac), the lane's settings and source, the answer files, claude itself, Antigravity's files, git and the cost
pub trait World {
    /// The Stop's record (state/STOPPED), "" when none
    fn stopped(&mut self) -> String;
    /// The top Pause or the runner's own
    fn paused(&mut self) -> bool;
    /// Its stop came: a lane id, or STOPPED for the board's Stop ("": never)
    fn came(&mut self, stop: &str) -> bool;
    fn item_parked(&mut self, item: &str) -> bool {
        let _ = item;
        false
    }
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
    /// The order (the Sources table's Plan or Build) the stage or job key follows, read each run
    fn order(&mut self, stage: &str) -> Vec<Step>;
    /// Models excluded per source, from state/sources.json
    fn excluded(&mut self) -> BTreeMap<String, Vec<String>> {
        Orders::default_excluded()
    }
    /// Equal model and effort rows, from state/sources.json
    fn equal(&mut self) -> Vec<EqualRow> {
        Orders::default_equal()
    }
    /// What the lane or job of that stage picked: Order, or one source
    fn pick(&mut self, stage: &str) -> Source;
    /// The master switches: the API credit (no used-up hour ahead) and Antigravity (no refusal wait ahead)
    fn masters(&mut self) -> Masters;
    /// Whether a step can run now: the credit's hour, the pool's wait, its switch
    fn ready(&mut self, step: &Step) -> bool;
    /// The keychain holds the Gemini API key, read once for this session
    fn agy_key(&mut self) -> bool {
        true
    }
    fn agy_signed_in(&mut self, answer: &str) -> bool {
        let _ = answer;
        false
    }
    /// The text names company data: a ticket, a repo, the org or a host of the config
    fn company(&mut self, text: &str) -> bool {
        let _ = text;
        false
    }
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
    /// A pool with under TOO_LOW % left (0 %): it rests until its refill, said once
    fn agy_skipped(&mut self, pool: Pool, q: &Quota);
    /// When the pool's rest ends (seconds since 1970), none when it does not rest
    fn agy_until(&mut self, pool: Pool) -> Option<i64>;
    /// The usage gate has no room in the Claude week now: the subscription is not taken while it is so (the same gate the runners ask)
    fn no_room(&mut self) -> bool;
    /// The Claude week is used up (100 %), as the usage line says
    fn week_full(&mut self) -> bool {
        false
    }
    /// The session waits for room instead of taking the subscription; `back`: the earliest refill of its Antigravity pools (seconds
    /// since 1970), none when no pool names one. Said once per wait
    fn waits_for_room(&mut self, back: Option<i64>);
    /// A session on it ended with no result and no refusal: how many in a row
    fn agy_missed(&mut self, pool: Pool) -> u32;
    /// A session on it answered
    fn agy_ok(&mut self, pool: Pool);
    /// The API credit ran out: it rests an hour, said once
    fn credit_used_up(&mut self, next: &str);
    /// The full sha of that commit in the session's folder: itself when it is one, the folder's HEAD when only that starts
    /// with it, "" when it is no commit
    fn commit_of(&mut self, sha: &str) -> String;
    /// What they cost, these sessions alone
    fn usage(&mut self, sids: &[String]) -> String;
}

/// What Claude Code's `fable` alias must mean (it needs Claude Code 2.1.321 or later; before that it is 5.1)
pub const FABLE_ID: &str = "claude-fable-5-2";

/// One headless Claude session, its words and its arguments
pub struct Session;

impl Session {
    /// One session of `task` named `label` (plan, build, fix, rebase, doctor, triage, groom), until it answers or stops for good
    pub fn run(w: &mut dyn World, task: &str, label: &str, mut opts: Opts) -> End {
        let stage = if opts.retry {
            "retry"
        } else {
            Self::stage_of(label)
        };
        let s = match (opts.retry, opts.settings.take()) {
            (true, _) => Settings::retry(),
            (false, Some(own)) => own,
            (false, None) => w.settings(stage, &opts.size),
        };
        let ran_of = |model: &str, effort: &str| {
            format!(
                "{} · {} · workflows {}",
                Settings::shown(model),
                Settings::shown(effort),
                if s.flows.is_empty() {
                    "off"
                } else {
                    s.flows.as_str()
                }
            )
        };
        let review = (label == "build" && Self::reviewed(&opts.size))
            .then(|| w.settings("review", &opts.size)); // what the review after this build runs on, for the board's row
        let listed = w.agy_catalog(); // Antigravity's models and efforts
        let mut base_set = s.clone(); // the row's own settings (updated on a Fable limit retry); each step maps from this via equal
        let how = format!("{stage} · {}", ran_of(&s.model, &s.effort)); // the .how file; queue.log's line has the stage when label is not it
        let costs = if opts.plans.is_empty() && opts.before.is_empty() {
            String::new()
        } else {
            format!("{}\n{}\n", opts.plans.join(" "), opts.before.join(" "))
        }; // the dev board adds these sessions to this one's cost
        let mut parts = vec![
            w.charter().trim().to_string(),
            task.to_string(),
            SCREEN_RULE.to_string(),
        ];
        if s.flows == "on" && label == "build" {
            parts.push(WORKFLOWS_NOTE.to_string());
        }
        if label == "build" || label == "fix" {
            parts.push(s.model_note());
        }
        let base = parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        let mut never = || false;
        let over: &mut dyn FnMut() -> bool = match opts.over.take() {
            Some(over) => over,
            None => &mut never,
        };
        let (lane, pauses, held) = (w.lane(), w.pauses(), w.held());
        let folder = crate::read::folder(crate::ship::lane::Lane::state_of(&lane));
        let mut prompt = base.clone();
        let mut sid = String::new(); // the session (Claude) or conversation (agy) to go on in
        let mut sid_agy = false; // whether that is agy's
        let mut sids: Vec<String> = vec![]; // every Claude session id of this one (a cut one goes on as another)
        let mut answer = String::new();
        let mut result;
        let mut cuts = 0;
        let mut on_agy;
        let mut out_till = 0; // when Antigravity's refusal ends, once it has refused here
        let (order, pick, masters, excluded, equal) = (
            w.order(stage),
            w.pick(stage),
            w.masters(),
            w.excluded(),
            w.equal(),
        );
        let mut src = ChainSources {
            order: &order,
            cat: &listed,
            excluded: &excluded,
            equal: &equal,
            company: w.company(task),
            keyed: true,
        };
        if masters.agy
            && Chain::of(&src, pick, masters, &base_set, label)
                .iter()
                .any(|step| matches!(step, Step::Agy(_)))
            && !w.agy_key()
        {
            w.say(&format!("  {label} session: Antigravity is on but the keychain holds no {}, so it is skipped", keychain::Keychain::GEMINI_KEY));
            src.keyed = false;
        }
        for skipped in Chain::skipped_excluded(&src, pick, masters, &base_set, label) {
            let mapped = Chain::step_level(&skipped, &base_set, stage, &equal);
            let what = match &skipped {
                Step::Api => {
                    if mapped.model.is_empty() {
                        "API credit".to_string()
                    } else {
                        format!("API credit {}", mapped.model)
                    }
                }
                Step::Agy(m) => format!("Antigravity {m}"),
                Step::Subscription => {
                    if mapped.model.is_empty() {
                        "Subscription".to_string()
                    } else {
                        format!("Subscription {}", mapped.model)
                    }
                }
            };
            w.say(&format!(
                "  {label} session: skipped {what}, it is excluded"
            ));
        }
        let steps = Chain::of(&src, pick, masters, &base_set, label); // the steps to try in turn, the subscription last unless excluded
        if steps.is_empty() {
            w.say(&format!(
                "  {label} session: no step left to run, every step is excluded"
            ));
            return End {
                result: format!("FAILED {label} · no step left to run, every step is excluded"),
                limit_wait: LimitWait::none(),
                ..End::default()
            };
        }
        let mut at = 0; // the step tried now
        let mut tried = vec![false; steps.len()]; // the steps that ran and stopped partway: the walk from the top passes them over
        let mut told = false; // the wait for room said (once for each wait)
                              // the runners and the doctors keep the queue moving; the other jobs wait while the Claude week is at 100 % (the maintainer,
                              // 2026-11-22: "all other jobs should pause at usage 100%", automatically, and back when the usage resets)
        let job_waits = label != "doctor" && JOBS.iter().any(|(key, ..)| *key == label);
        let mut step;
        let mut step_s;
        let mut agy_model;
        let mut pool;
        loop {
            if !Waits::ready(w, &opts.ends, &held, &opts.item, true, &mut *over) {
                let why = if !opts.item.is_empty() && w.item_parked(&opts.item) {
                    "not started again, its item was parked"
                } else if over() {
                    "not started, its item ended while it waited"
                } else {
                    "not started again, the runner's STOP came while it waited"
                };
                w.say(&format!("  {label} session: {why}"));
                return End::stopped(answer);
            }
            if job_waits && w.week_full() {
                // a job the queue can do without spends nothing while the Claude week is used up: it waits here, and goes on after the reset
                if !told {
                    w.say(&format!(
                        "  {label} session: the Claude week is at 100 %: it waits for the reset"
                    ));
                    told = true;
                }
                w.sleep(ROOM_LOOK);
                continue;
            }
            let mut sub_passed = false;
            while at < steps.len() && !Self::can_take(w, &steps, &steps[at]) {
                sub_passed |= steps[at] == Step::Subscription;
                at += 1; // a step resting, off or nearly spent is passed over, the subscription when the Claude week has no room
            }
            if sub_passed && steps.get(at) == Some(&Step::Api) {
                w.say("  the Claude week has no room: the session goes on to the API credit");
            }
            if at >= steps.len() && Self::held_for_room(w, &steps) {
                if !held.is_empty() {
                    w.say(&format!(
                        "  {label} session: no source has room, the lock's holder waits for one"
                    ));
                    return End::waits_for_source();
                }
                // no step is ready and the Claude week has no room for the subscription: wait for the credit or a pool, then walk the chain again
                if !told {
                    let back = Self::refill(w, &steps);
                    w.waits_for_room(back);
                    told = true;
                }
                w.sleep(ROOM_LOOK);
                (at, tried) = (0, vec![false; steps.len()]);
                continue;
            }
            if at >= steps.len() {
                w.say(&format!("  {label} session: no step ready to run"));
                return End {
                    result: format!("FAILED {label} · no step ready to run"),
                    limit_wait: LimitWait::none(),
                    ..End::default()
                };
            }
            told = false;
            step = steps[at].clone();
            step_s = Chain::step_level(&step, &base_set, stage, &equal);
            pool = step.pool();
            on_agy = matches!(step, Step::Agy(_));
            agy_model = if let Step::Agy(model) = &step {
                model.clone()
            } else {
                String::new()
            };
            if !sid.is_empty() && sid_agy != on_agy {
                sid.clear(); // the other source cannot go on in that one: the task again
                prompt = format!("{AGY_GOES_ON}\n\n{base}");
            }
            answer = w.answer_file(label);
            w.write(
                &format!("{answer}.how"),
                &format!(
                    "{how}\n{}\n{pauses}\n{costs}",
                    if lane.is_empty() {
                        "runner"
                    } else {
                        lane.as_str()
                    }
                ),
            ); // the dev board's Watch names it; a runner's own Pause finds its sessions by the third line
            w.started(&answer);
            w.write(
                &format!("{answer}.source"),
                &SourceFile::of(
                    on_agy,
                    &step_s,
                    &agy_model,
                    out_till,
                    review.as_ref(),
                    &listed,
                ),
            ); // where it runs, for the board's row
            if !opts.item.is_empty() {
                w.write(
                    &format!("{answer}.item"),
                    &format!("{folder}\n{}\n", opts.item),
                );
            }
            if let Step::Agy(model) = &step {
                if w.agy_key() {
                    let told = if sid.is_empty() {
                        format!("{prompt}\n\n{}", w.agy_note())
                    } else {
                        prompt.clone()
                    };
                    w.claude(
                        &answer,
                        label,
                        &Agy::args(&told, &sid, model, &step_s, &listed),
                        "agy",
                    );
                } else {
                    w.say("  Antigravity: no Gemini key read from the keychain, agy not started");
                }
            } else {
                let (guard, mcp) = (w.guard(), w.mcp());
                w.claude(
                    &answer,
                    label,
                    &Self::claude_args(
                        &prompt,
                        &sid,
                        &step_s,
                        &guard,
                        &Self::name(&lane, label),
                        &mcp,
                    ),
                    if step == Step::Api { "api" } else { "claude" },
                );
            }
            let signed_in = on_agy && w.agy_signed_in(&answer);
            let sid_text = w.read(&format!("{answer}.sid"));
            let own = sid_text.split('\n').next().unwrap_or("").to_string();
            if !own.is_empty() && !on_agy && !sids.contains(&own) {
                sids.push(own.clone());
            }
            let (text, err) = (w.read(&answer), w.read(&format!("{answer}.err")));
            result = Self::sure_of(w, &Self::result_of(&text), label);
            if !result.is_empty() {
                if let Some(p) = pool {
                    w.agy_ok(p);
                }
                break;
            }
            if !opts.item.is_empty() && w.item_parked(&opts.item) {
                w.say(&format!("  {label} session: stopped, its item was parked"));
                return End::stopped(answer);
            }
            if step == Step::Api && Ends::credit_gone(&text, &err) {
                tried[at] = true; // the next step on the walk: the same session goes on at once (a new one when none started), no cut
                let next_at = Self::next_ready(w, &steps, &tried);
                if next_at.is_none() && Self::held_for_room(w, &steps) {
                    // no step can run and the Claude week has no room: the top of the loop waits for a source
                    w.credit_used_up("on a source once it opens");
                    w.say(&format!("  {label} session: the API credit ran out: it waits for a source with room"));
                    if !sid_text.is_empty() {
                        prompt = Texts::cut_off(false);
                        sid = own;
                    }
                    sid_agy = false;
                    at = steps.len();
                    continue;
                }
                let Some(next_at) = next_at else {
                    w.credit_used_up("nowhere (no step left)");
                    w.say(&format!(
                        "  {label} session: the API credit ran out: no step left to run"
                    ));
                    break;
                };
                at = next_at;
                let next = Self::where_next(&steps[next_at]); // the step that runs, a resting pool skipped
                w.credit_used_up(&next);
                w.say(&format!(
                    "  {label} session: the API credit ran out: it goes on at once {next}"
                ));
                if !sid_text.is_empty() {
                    prompt = Texts::cut_off(false);
                    sid = own;
                }
                sid_agy = false;
                continue;
            }
            if step == Step::Subscription
                && Ends::limited(&text, &err)
                && !Settings::is_fable(&step_s.model)
            {
                // the Claude week's limit: a later step that can run (the API credit) takes over at once, no wait
                tried[at] = true;
                if let Some(next_at) = Self::next_ready(w, &steps, &tried) {
                    at = next_at;
                    w.say(&format!("  {label} session: the Claude week's limit is reached: it goes on at once {}", Self::where_next(&steps[next_at])));
                    if !sid_text.is_empty() {
                        prompt = Texts::cut_off(false);
                        sid = own;
                    }
                    sid_agy = false;
                    continue;
                }
            }
            if !on_agy && Settings::is_fable(&step_s.model) && Ends::fable_limited(&text, &err) {
                // Fable's own limit: the session starts again at once on Opus at the effort the size had before (no wait, no holding)
                base_set = Settings {
                    model: "opus".into(),
                    effort: Self::before_fable(label, &opts.size).into(),
                    flows: base_set.flows.clone(),
                };
                w.say(&format!("  {label} session: Fable's limit ({FABLE_ID}) is reached: it starts again at once on Opus at {}", base_set.effort));
                (prompt, sid, sid_agy) = (base.clone(), String::new(), false);
                continue;
            }
            if !on_agy && Ends::login_end(&text, &err) {
                Waits::login_failed(w); // the login is gone: the lanes wait for it, nothing is resumed
                break;
            }
            if let Some(on) = GoesOn::of(w, &text, &err, on_agy)
                .filter(|_| cuts < MOST_CUTS && !sid_text.is_empty())
            {
                (sid, sid_agy) = (own, on_agy);
                cuts += 1;
                w.say(&format!(
                    "  {label} session {}: it goes on in the same session when it is green",
                    on.said
                ));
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
            if let Some(p) = pool.filter(|_| !signed_in) {
                if Agy::refused(&err) || w.agy_missed(p) >= 2 {
                    let line = Some(Agy::refusal_line(&err))
                        .filter(|line| !line.is_empty())
                        .unwrap_or_else(|| {
                            "two sessions in a row ended with no result".to_string()
                        });
                    out_till = Agy::refusal_until(&line, w.now()); // a refusal, or two ends in a row with none: it rests
                    let left = w.agy_quota(p).map(|q| q.percent);
                    w.agy_refused(&line, out_till, p, left);
                }
            }
            tried[at] = true; // the walk from the top: the first source that runs now, else Claude Code; this pool's rest holds only itself
            let Some(next_at) = Self::next_ready(w, &steps, &tried) else {
                if Self::held_for_room(w, &steps) {
                    prompt = format!("{AGY_GOES_ON}\n\n{base}");
                    sid.clear();
                    sid_agy = false;
                    cuts = 0;
                    at = steps.len();
                    continue;
                }
                w.say(&format!(
                    "  {label} session: Antigravity stopped partway: no step left to run"
                ));
                break;
            };
            at = next_at;
            w.say(&format!(
                "  {label} session: Antigravity stopped partway: it goes on at once {}",
                Self::goes(&steps[next_at])
            ));
            prompt = format!("{AGY_GOES_ON}\n\n{base}");
            sid.clear();
            sid_agy = false;
            cuts = 0; // Claude's cut-offs are counted from none
        }
        let used = if on_agy {
            Agy::tokens_line(
                w.read(&format!("{answer}.tokens"))
                    .trim()
                    .parse()
                    .unwrap_or(0),
            )
        } else {
            w.usage(&sids)
        };
        let shown = match &step {
            Step::Agy(_) => ran_of(&agy_model, &step_s.effort), // the log names the model and mapped effort that ran
            _ => ran_of(&step_s.model, &step_s.effort),
        };
        let said = if result.is_empty() {
            format!("no result line (see {answer})")
        } else {
            result.clone()
        };
        w.say(&format!(
            "  {label} session: {said} · {used} · {}",
            if stage == label {
                shown
            } else {
                format!("{stage} · {shown}")
            }
        ));
        let (text, err) = (w.read(&answer), w.read(&format!("{answer}.err")));
        let model = if step_s.model.is_empty() {
            w.read(&format!("{answer}.model")).trim().to_string()
        } else {
            step_s.model.clone()
        };
        End {
            limited: Ends::limited(&text, &err),
            fable_limit: Ends::fable_limited(&text, &err),
            offline: Ends::offline(&text, &err),
            login: result.is_empty() && Ends::login_end(&text, &err),
            credit: Ends::credit_gone(&text, &err),
            limit_wait: LimitWait::after(&Ends::limit_line(&text, &err), w.now()),
            result,
            answer,
            model,
            stopped: false,
        }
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
        let is_result = |l: &String| {
            ["READY ", "WAITING ", "FAILED ", "PARKED "]
                .iter()
                .any(|word| l.starts_with(word))
        };
        answer
            .split('\n')
            .map(bare)
            .rfind(is_result)
            .unwrap_or_default()
    }

    /// Its READY with the sha made sure of (2026-10-25: a build answered a sha with its first 9 characters right and the rest
    /// made up; the runner trusted it). A real commit: as it is. Only HEAD starts with it: HEAD, said in queue.log. Neither: a
    /// FAILED answer. Not a sha ("-", a word, a path) and the words after the sha stay
    pub fn sure_of(w: &mut dyn World, result: &str, label: &str) -> String {
        let mut words = result.splitn(3, ' ');
        let (word, sha, rest) = (
            words.next().unwrap_or(""),
            words.next().unwrap_or(""),
            words.next(),
        );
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
        [Some(word), Some(real.as_str()), rest]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The session's name by its job, so the dev board's Sessions card and /resume say what each one is (the maintainer,
    /// 2026-10-15: "I want normal, descriptive names/suffixes", over pr-watch-ef and pr-watch-e0): the label picks it, then the lane
    pub fn name(lane: &str, label: &str) -> String {
        match (label, lane) {
            ("doctor" | "triage" | "finder", _) => format!("pr-watch-{label}"),
            ("docsweep", _) => "pr-watch-docs".to_string(),
            (_, "tools") => "pr-watch-tools".to_string(),
            (_, "bugs") => "pr-watch-bugfix".to_string(),
            (_, "testfix" | "refactor") => format!("pr-watch-{lane}"),
            _ => "pr-watch-build".to_string(),
        }
    }

    /// claude's arguments: the prompt, the session to go on in, its name, the lane's model and effort, no wakeups, the screen
    /// guard's settings, the MCP servers
    pub fn claude_args(
        prompt: &str,
        sid: &str,
        s: &Settings,
        guard: &str,
        name: &str,
        mcp: &str,
    ) -> Vec<String> {
        let pair = |flag: &str, value: &str| {
            if value.is_empty() {
                vec![]
            } else {
                vec![flag.to_string(), value.to_string()]
            }
        };
        let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        [
            words(&["-p", prompt]),
            pair("--resume", sid),
            pair("--name", name),
            pair("--model", &s.model),
            words(&["--permission-mode", "auto"]),
            pair("--effort", &s.effort),
            words(&[
                "--output-format",
                "stream-json",
                "--verbose",
                "--disallowedTools",
                NO_WAKEUPS,
                "--settings",
                guard,
                "--strict-mcp-config",
                "--mcp-config",
                mcp,
            ]),
        ]
        .concat()
    }

    /// The MCP servers a runner session starts: the user's own (`servers`: ~/.claude.json's), never the SonarQube one (it pulls a
    /// docker image per session and makes macOS ask "node would like to access data from other apps"; the maintainer, 2026-10-24)
    pub fn mcp_without(servers: Option<&Value>) -> String {
        let kept: serde_json::Map<String, Value> = servers
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(name, _)| !name.to_lowercase().contains("sonar"))
            .map(|(name, server)| (name.clone(), server.clone()))
            .collect();
        serde_json::json!({ "mcpServers": kept }).to_string()
    }

    /// A step that can run now: the world says so and, for an Antigravity step, its pool has TOO_LOW % left or more
    fn ready(w: &mut dyn World, step: &Step) -> bool {
        w.ready(step) && !step.pool().is_some_and(|pool| Self::low_pool(w, pool))
    }

    /// Where a session that stopped partway goes on: the walk from the top of the chain, the first step not `tried` yet that runs by
    /// Self::can_take, so a source that opened meanwhile (the credit, a pool) is found whatever its place
    fn next_ready(w: &mut dyn World, steps: &[Step], tried: &[bool]) -> Option<usize> {
        (0..steps.len()).find(|at| !tried[*at] && Self::can_take(w, steps, &steps[*at]))
    }

    /// A step the session can start now: the subscription when the Claude week has room (or nothing in the chain waits for a refill),
    /// any other step when it is ready
    fn can_take(w: &mut dyn World, steps: &[Step], step: &Step) -> bool {
        // a used-up Claude week passes the subscription over when the API credit can follow: extra usage is never bought by a session
        if *step == Step::Subscription {
            !Self::held_for_room(w, steps) && !(steps.contains(&Step::Api) && w.week_full())
        } else {
            Self::ready(w, step)
        }
    }

    /// The chain has a step that waits for a refill (the credit or a pooled Antigravity step) and the usage gate has no room in the
    /// Claude week: the subscription is not taken (a chain with no such step never waits for a refill that cannot happen)
    fn held_for_room(w: &mut dyn World, steps: &[Step]) -> bool {
        steps
            .iter()
            .any(|step| *step == Step::Api || step.pool().is_some())
            && w.no_room()
    }

    /// The earliest refill among the chain's Antigravity pools that do not run now: a pool's rest or its low quota's refill, the later
    /// of the two; none when no pool names one
    fn refill(w: &mut dyn World, steps: &[Step]) -> Option<i64> {
        let mut pools: Vec<Pool> = steps.iter().filter_map(Step::pool).collect();
        pools.dedup();
        let back = |w: &mut dyn World, pool: Pool| {
            let low = w
                .agy_quota(pool)
                .filter(|q| q.percent < TOO_LOW)
                .map(|q| q.until);
            [w.agy_until(pool), low].into_iter().flatten().max()
        };
        pools.into_iter().filter_map(|pool| back(w, pool)).min()
    }

    /// Where a session goes on, in words for the log
    fn goes(step: &Step) -> String {
        match step {
            Step::Api => "on the API credit".to_string(),
            Step::Agy(model) => step.pool().map_or_else(
                || format!("on Antigravity {model}"),
                |pool| format!("on {}", pool.name()),
            ),
            Step::Subscription => "as a Claude Code session".to_string(),
        }
    }

    /// Where the next session runs, for the log and the dev chat
    fn where_next(step: &Step) -> String {
        if *step == Step::Subscription {
            "on the subscription".to_string()
        } else {
            Self::goes(step)
        }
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

    /// The effort a session had on Opus before its model went to Fable: a review or a groom high, a plan of an XL item max, any other xhigh
    fn before_fable(label: &str, size: &str) -> &'static str {
        match (label, size) {
            ("review" | "groom" | "finder", _) => "high",
            (_, "XL") => "max",
            _ => "xhigh",
        }
    }

    /// Whether an item of that size gets a review after its build: an M, L or XL item (an S item's tests, written first, are its
    /// check; the maintainer, 2026-10-13: "yes I want fast development")
    pub fn reviewed(size: &str) -> bool {
        matches!(size, "M" | "L" | "XL")
    }
}
