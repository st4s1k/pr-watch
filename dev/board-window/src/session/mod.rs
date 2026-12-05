pub mod agy;
pub mod agylog;
mod asked;
pub mod chain;
pub mod cloud;
pub mod cloudstart;
pub mod cmd;
pub mod company;
pub mod end;
pub mod ends;
pub mod flags;
mod goeson;
pub mod keychain;
pub mod limitwait;
pub mod masters;
mod opts;
pub mod pool;
pub mod rampeak;
pub mod redact;
pub mod reset;
mod settings;
pub mod settingsline;
mod sourcefile;
mod texts;
pub mod waits;
pub mod world;

pub use end::End;
pub use opts::Opts;
pub use settings::Settings;
pub use texts::{Texts, BACKGROUND_PROMPT, NO_WAKEUPS, SCREEN_RULE, WORKFLOWS_NOTE};

use crate::reader::agy::{AgyCatalog, Keys};
use crate::reader::cloudcompare::Compare;
use crate::reader::settings::Source;
use crate::reader::settings::JOBS;
use crate::reader::sources::{Orders, Pool, Step};
use crate::ship::macwait::Hold;
use agy::{Agy, AGY_GOES_ON};
use chain::{Chain, ChainSources};
use cloud::{Cloud, CloudEnd, BLOCKER};
use cloudstart::CloudStart;
use ends::Ends;
use goeson::GoesOn;
use jiff::Timestamp;
use limitwait::LimitWait;
use masters::Masters;
use rampeak::RamPeak;
use serde_json::Value;
use sourcefile::SourceFile;
use std::collections::BTreeMap;
use waits::Waits;

pub const MOST_CUTS: u32 = 6;
pub const AFTER_DROP: u64 = 60;
const ROOM_LOOK: u64 = 60;
pub const ROOM_AGAIN: &str = "the wait for room ended, it starts";

pub trait World {
    fn stopped(&mut self) -> String;
    fn paused(&mut self) -> bool;
    fn came(&mut self, stop: &str) -> bool;
    fn item_parked(&mut self, item: &str) -> bool {
        let _ = item;
        false
    }
    fn item_session(&mut self, folder: &str, title: &str, answer: &str) {
        let _ = (folder, title, answer);
    }
    fn waiting(&mut self, why: &str);
    fn red(&mut self) -> Option<String>;
    fn login_read(&mut self) -> String;
    fn login_write(&mut self, text: &str);
    fn login_clear(&mut self);
    fn seconds(&mut self) -> i64;
    fn clock(&mut self) -> String;
    fn probe(&mut self) -> bool;
    fn mac_holds(&mut self, h: &mut Hold) -> bool;
    fn say(&mut self, line: &str);
    fn log(&mut self) -> Vec<String> {
        Vec::new()
    }
    fn sleep(&mut self, seconds: u64);
    fn charter(&mut self) -> String;
    fn lane(&mut self) -> String;
    fn pauses(&mut self) -> String;
    fn held(&mut self) -> String;
    fn guard(&mut self) -> String;
    fn mcp(&mut self) -> String;
    fn now(&mut self) -> Timestamp;
    fn settings(&mut self, stage: &str, size: &str) -> Settings;
    fn answer_file(&mut self, label: &str) -> String;
    fn started(&mut self, answer: &str);
    fn write(&mut self, path: &str, text: &str);
    fn read(&mut self, path: &str) -> String;
    fn claude(&mut self, answer: &str, label: &str, args: &[String], bin: &str);
    fn order(&mut self, stage: &str) -> Vec<Step>;
    fn excluded(&mut self) -> BTreeMap<String, Vec<String>> {
        Orders::default_excluded()
    }
    fn settings_of(&mut self, step: &Step, stage: &str, size: &str) -> Option<Settings> {
        let _ = (step, stage, size);
        None
    }
    fn pick(&mut self, stage: &str) -> Source;
    fn masters(&mut self) -> Masters;
    fn ready(&mut self, step: &Step) -> bool;
    fn agy_key(&mut self, step: &Step) -> bool {
        let _ = step;
        true
    }
    fn agy_signed_in(&mut self, answer: &str) -> bool {
        let _ = answer;
        false
    }
    fn company(&mut self, text: &str) -> bool {
        let _ = text;
        false
    }
    fn agy_note(&mut self) -> String;
    fn agy_guard_dir(&mut self, answer: &str) -> String;
    fn agy_guard_drop(&mut self, dir: &str);
    fn agy_catalog(&mut self) -> AgyCatalog {
        AgyCatalog::fallback("no list was read")
    }
    fn agy_refused(&mut self, step: &Step, words: &str, until: i64);
    fn agy_until(&mut self, steps: &[Step]) -> Option<i64>;
    fn no_room(&mut self) -> bool;
    fn week_full(&mut self) -> bool {
        false
    }
    fn urgent(&mut self, item: &str) -> bool {
        let _ = item;
        false
    }
    fn waits_for_room(&mut self, label: &str, back: Option<i64>, full: bool);
    fn agy_missed(&mut self, step: &Step) -> u32;
    fn agy_ok(&mut self, step: &Step);
    fn credit_used_up(&mut self, next: &str);
    fn commit_of(&mut self, sha: &str) -> String;
    fn cloud_start(&mut self, task: &str) -> CloudStart {
        let _ = task;
        CloudStart::said("")
    }
    fn cloud_tip(&mut self, branch: &str) -> Option<(String, String)> {
        let _ = branch;
        None
    }
    fn cloud_blocked(&mut self, why: &str) {
        let _ = why;
    }
    fn ram_used(&mut self) -> Option<u64> {
        None
    }
    fn usage(&mut self, sids: &[String]) -> String;
}

pub struct Session;

#[derive(Clone, Copy)]
struct Walk {
    late: bool,
    urgent: bool,
}

impl Session {
    pub fn run(w: &mut dyn World, task: &str, label: &str, mut opts: Opts) -> End {
        let stage = if opts.retry {
            "retry"
        } else {
            Self::stage_of(label)
        };
        let own_settings = opts.settings.is_some();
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
            .then(|| w.settings("review", &opts.size));
        let listed = w.agy_catalog();
        let base_set = s.clone();
        let how = format!("{stage} · {}", ran_of(&s.model, &s.effort));
        let costs = if opts.plans.is_empty() && opts.before.is_empty() {
            String::new()
        } else {
            format!("{}\n{}\n", opts.plans.join(" "), opts.before.join(" "))
        };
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
        let mut sid = String::new();
        let mut sid_agy = false;
        let mut sids: Vec<String> = vec![];
        let mut answer = String::new();
        let mut result;
        let mut cuts = 0;
        let mut on_agy;
        let mut in_cloud;
        let mut out_till = 0;
        let (order, pick, masters, excluded) =
            (w.order(stage), w.pick(stage), w.masters(), w.excluded());
        let cells: Vec<(Step, Settings)> = if own_settings || opts.retry {
            vec![]
        } else {
            order
                .iter()
                .filter_map(|step| Some((*step, w.settings_of(step, stage, &opts.size)?)))
                .collect()
        };
        let mut src = ChainSources {
            order: &order,
            cat: &listed,
            excluded: &excluded,
            cells: &cells,
            company: w.company(task),
            keys: Keys::ALL,
        };
        if masters.agy && !src.company {
            for step in Chain::api_agy(&src, pick) {
                let held = w.agy_key(&step);
                match step {
                    Step::Agy(Pool::Gemini, _) => src.keys.gemini = held,
                    _ => src.keys.claude = held,
                }
                if !src.keys.holds(&step) {
                    w.say(&format!(
                        "  {label} session: {} has no key in the keychain, so it is skipped",
                        step.label()
                    ));
                }
            }
            for (skipped, model) in Chain::skipped_unlisted(&src, pick, masters, &base_set, label) {
                w.say(&format!(
                    "  {label} session: {} dropped, {model} is not in agy's model list",
                    skipped.label()
                ));
            }
        }
        for skipped in Chain::skipped_excluded(&src, pick, masters, &base_set, label) {
            let mapped = Chain::step_level(&skipped, &base_set, stage, &src);
            let what = if mapped.model.is_empty() {
                skipped.label().to_string()
            } else {
                format!("{} {}", skipped.label(), mapped.model)
            };
            w.say(&format!(
                "  {label} session: skipped {what}, it is excluded"
            ));
        }
        let steps = Chain::of(&src, pick, masters, &base_set, label);
        let mut walk = Walk {
            late: Chain::credit_after_subscription(&src, pick, masters, &base_set, label),
            urgent: false,
        };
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
        let mut at = 0;
        let mut tried = vec![false; steps.len()];
        let mut told = false;
        let job_waits = label != "doctor" && JOBS.iter().any(|(key, ..)| *key == label);
        let mut step;
        let mut step_s;
        let mut agy_model;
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
                if opts.no_source_wait {
                    w.say(&format!(
                        "  {label} session: the Claude week is at 100 %: no source wait"
                    ));
                    return End::waits_for_source();
                }
                if !told {
                    w.say(&format!(
                        "  {label} session: the Claude week is at 100 %: it waits for the reset"
                    ));
                    told = true;
                }
                w.sleep(ROOM_LOOK);
                continue;
            }
            walk.urgent = w.urgent(&opts.item);
            let mut sub_passed = false;
            while at < steps.len() && !Self::can_take(w, &steps, steps[at], walk) {
                sub_passed |= steps[at] == Step::Subscription;
                at += 1;
            }
            if sub_passed && steps.get(at) == Some(&Step::Api) {
                w.say("  the Claude week is full: the session goes on to the API credit");
            }
            if at >= steps.len() && Self::no_source_yet(w, &steps, walk) {
                if !held.is_empty() || opts.no_source_wait {
                    let why = if held.is_empty() {
                        "the caller does not wait"
                    } else {
                        "the lock's holder waits for one"
                    };
                    w.say(&format!("  {label} session: no source has room, {why}"));
                    return End::waits_for_source();
                }
                if !told {
                    let back = Self::refill(w, &steps);
                    let full = w.week_full();
                    w.waits_for_room(label, back, full);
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
            if told {
                w.say(&format!("  {label} session: {ROOM_AGAIN}"));
            }
            told = false;
            step = steps[at];
            step_s = Chain::step_level(&step, &base_set, stage, &src);
            on_agy = matches!(step, Step::Agy(..));
            agy_model = if on_agy {
                step_s.model.clone()
            } else {
                String::new()
            };
            if !sid.is_empty() && sid_agy != on_agy {
                sid.clear();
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
            );
            w.started(&answer);
            w.write(
                &format!("{answer}.source"),
                &SourceFile::of(
                    step,
                    &step_s,
                    &agy_model,
                    out_till,
                    review.as_ref(),
                    &listed,
                ),
            );
            if !opts.item.is_empty() {
                w.write(
                    &format!("{answer}.item"),
                    &format!("{folder}\n{}\n", opts.item),
                );
                w.item_session(folder, &opts.item, &answer);
            }
            in_cloud = if step == Step::Subscription && label == "build" {
                match Self::in_the_cloud(w, &mut opts, &answer) {
                    Ok(ran) => ran,
                    Err(end) => return end,
                }
            } else {
                false
            };
            if on_agy {
                if w.agy_key(&step) {
                    let told = if sid.is_empty() {
                        format!("{prompt}\n\n{}", w.agy_note())
                    } else {
                        prompt.clone()
                    };
                    let guard_dir = w.agy_guard_dir(&answer);
                    w.claude(
                        &answer,
                        label,
                        &Agy::args(&told, &sid, &agy_model, &step_s, &listed, &step, &guard_dir),
                        Agy::bin(&step),
                    );
                    w.agy_guard_drop(&guard_dir);
                } else {
                    w.say(&format!(
                        "  {}: no key read from the keychain, agy not started",
                        step.label()
                    ));
                }
            } else if !in_cloud {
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
            let signed_in = Agy::on_key(&step) && w.agy_signed_in(&answer);
            let sid_text = w.read(&format!("{answer}.sid"));
            let own = sid_text.split('\n').next().unwrap_or("").to_string();
            if !own.is_empty() && !on_agy && !sids.contains(&own) {
                sids.push(own.clone());
            }
            let (text, err) = (w.read(&answer), w.read(&format!("{answer}.err")));
            result = Self::sure_of(w, &Self::result_of(&text), label);
            if !result.is_empty() {
                if on_agy {
                    w.agy_ok(&step);
                }
                break;
            }
            if !opts.item.is_empty() && w.item_parked(&opts.item) {
                w.say(&format!("  {label} session: stopped, its item was parked"));
                return End::stopped(answer);
            }
            if step == Step::Api && Ends::credit_gone(&text, &err) {
                tried[at] = true;
                let next_at = Self::next_ready(w, &steps, &tried, walk);
                if next_at.is_none() && Self::no_source_yet(w, &steps, walk) {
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
                let next = Self::where_next(steps[next_at]);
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
                tried[at] = true;
                if let Some(next_at) = Self::next_ready(w, &steps, &tried, walk) {
                    at = next_at;
                    w.say(&format!("  {label} session: the Claude week's limit is reached: it goes on at once {}", Self::where_next(steps[next_at])));
                    if !sid_text.is_empty() {
                        prompt = Texts::cut_off(false);
                        sid = own;
                    }
                    sid_agy = false;
                    continue;
                }
            }
            if !on_agy && Settings::is_fable(&step_s.model) && Ends::fable_limited(&text, &err) {
                w.say(&format!(
                    "  {label} session: Fable's limit is reached; it runs again after the reset"
                ));
                break;
            }
            if !on_agy && Ends::login_end(&text, &err) {
                Waits::login_failed(w);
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
                    w.sleep(on.wait);
                }
                continue;
            }
            if !on_agy {
                break;
            }
            if !signed_in && (Agy::refused(&err) || w.agy_missed(&step) >= 2) {
                let line = Some(Agy::refusal_line(&err))
                    .filter(|line| !line.is_empty())
                    .unwrap_or_else(|| "two sessions in a row ended with no result".to_string());
                out_till = Agy::refusal_until(&line, w.now());
                w.agy_refused(&step, &line, out_till);
            }
            tried[at] = true;
            let Some(next_at) = Self::next_ready(w, &steps, &tried, walk) else {
                if Self::no_source_yet(w, &steps, walk) {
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
                Self::goes(steps[next_at])
            ));
            prompt = format!("{AGY_GOES_ON}\n\n{base}");
            sid.clear();
            sid_agy = false;
            cuts = 0;
        }
        let used = if on_agy {
            Agy::tokens_line(
                w.read(&format!("{answer}.tokens"))
                    .trim()
                    .parse()
                    .unwrap_or(0),
            )
        } else if in_cloud {
            Compare::about(Compare::estimate(
                &w.log(),
                &ran_of(&step_s.model, &step_s.effort),
            ))
        } else {
            w.usage(&sids)
        };
        let shown = match &step {
            Step::Agy(..) => ran_of(&agy_model, &step_s.effort),
            _ if in_cloud => format!("Cloud · {}", ran_of(&step_s.model, &step_s.effort)),
            _ => ran_of(&step_s.model, &step_s.effort),
        };
        let said = if result.is_empty() {
            format!("no result line (see {answer})")
        } else {
            result.clone()
        };
        let ram = RamPeak::words(&w.read(&format!("{answer}.ram")));
        w.say(&format!(
            "  {label} session: {said} · {used} · {}{ram}",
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
        let silent = result.is_empty();
        End {
            limited: silent && Ends::limited(&text, &err),
            offline: silent && Ends::offline(&text, &err),
            cutoff: end::Cutoff {
                fable_limit: silent && Ends::fable_limited(&text, &err),
                login: silent && Ends::login_end(&text, &err),
                credit: silent && Ends::credit_gone(&text, &err),
            },
            limit_wait: LimitWait::after(&Ends::limit_line(&text, &err), w.now()),
            result,
            answer,
            model,
            stopped: false,
        }
    }

    fn in_the_cloud(w: &mut dyn World, opts: &mut Opts, answer: &str) -> Result<bool, End> {
        let Some(cloud) = opts.cloud.take() else {
            return Ok(false);
        };
        if w.company(&cloud.task) {
            w.say("  build session: runs on this machine, the prompt names a company or the config is unread");
            return Ok(false);
        }
        let item = opts.item.as_str();
        match Cloud::run(w, &cloud, (answer, &opts.ends, item)) {
            CloudEnd::Built(sha) => w.write(answer, &format!("READY {sha} {item}\n")),
            CloudEnd::Failed(why) if Cloud::names_macos(&why) => {
                w.say(&format!(
                    "  build session: the cloud build needs macOS ({why}): it builds on this machine"
                ));
                return Ok(false);
            }
            CloudEnd::Failed(why) => w.write(answer, &format!("FAILED {item} · {why}\n")),
            CloudEnd::NeedsApp => {
                w.say(&format!(
                    "  build session: no cloud session started: {BLOCKER}"
                ));
                w.cloud_blocked(BLOCKER);
                return Ok(false);
            }
            CloudEnd::Blocked(why) => {
                w.say(&format!("  build session: no cloud session started: {why}"));
                return Ok(false);
            }
            CloudEnd::Silent => return Ok(false),
            CloudEnd::Stopped => return Err(End::stopped(answer.to_string())),
        }
        Ok(true)
    }

    pub fn stage_of(label: &str) -> &str {
        match label {
            job if JOBS.iter().any(|(key, ..)| *key == job) => job,
            "plan" => "plan",
            "review" => "review",
            _ => "build",
        }
    }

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

    pub fn sure_of(w: &mut dyn World, result: &str, label: &str) -> String {
        let mut words = result.splitn(3, ' ');
        let (word, sha, rest) = (
            words.next().unwrap_or(""),
            words.next().unwrap_or(""),
            words.next(),
        );
        let is_sha = (7..=40).contains(&sha.len()) && sha.bytes().all(|b| b.is_ascii_hexdigit());
        if word != "READY" || !is_sha {
            return result.to_string();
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

    pub fn name(lane: &str, label: &str) -> String {
        match (label, lane) {
            ("doctor" | "triage" | "finder", _) => format!("pr-watch-{label}"),
            ("docsweep" | "docsfull", _) => "pr-watch-docs".to_string(),
            (_, "tools") => "pr-watch-tools".to_string(),
            (_, "bugs") => "pr-watch-bugfix".to_string(),
            (_, "testfix" | "refactor") => format!("pr-watch-{lane}"),
            _ => "pr-watch-build".to_string(),
        }
    }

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
        let words = |list: &[&str]| {
            list.iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>()
        };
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

    fn next_ready(w: &mut dyn World, steps: &[Step], tried: &[bool], walk: Walk) -> Option<usize> {
        (0..steps.len()).find(|at| !tried[*at] && Self::can_take(w, steps, steps[*at], walk))
    }

    fn can_take(w: &mut dyn World, steps: &[Step], step: Step, walk: Walk) -> bool {
        match step {
            Step::Subscription => {
                !Self::held_for_room(w, steps, walk)
                    && (!steps.contains(&Step::Api) || !w.week_full())
            }
            Step::Api if walk.late && Self::held_for_room(w, steps, walk) && !w.week_full() => {
                false
            }
            _ => w.ready(&step),
        }
    }

    fn held_for_room(w: &mut dyn World, steps: &[Step], walk: Walk) -> bool {
        !walk.urgent && steps.iter().any(|step| *step != Step::Subscription) && w.no_room()
    }

    fn no_source_yet(w: &mut dyn World, steps: &[Step], walk: Walk) -> bool {
        Self::held_for_room(w, steps, walk) || (steps.contains(&Step::Api) && w.week_full())
    }

    fn refill(w: &mut dyn World, steps: &[Step]) -> Option<i64> {
        w.agy_until(steps)
    }

    fn goes(step: Step) -> String {
        match step {
            Step::Api => "on the API credit".to_string(),
            Step::Agy(..) => format!("on {}", step.label()),
            Step::Subscription => "as a Claude Code session".to_string(),
        }
    }

    fn where_next(step: Step) -> String {
        if step == Step::Subscription {
            "on the subscription".to_string()
        } else {
            Self::goes(step)
        }
    }

    pub fn reviewed(size: &str) -> bool {
        matches!(size, "M" | "L" | "XL")
    }
}
