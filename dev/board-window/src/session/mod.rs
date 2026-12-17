pub mod agy;
pub mod agylog;
mod asked;
pub mod chain;
pub mod clock;
pub mod cloud;
pub mod cloudstart;
pub mod cmd;
pub mod config;
pub mod end;
pub mod ends;
pub mod flags;
mod goeson;
pub mod keychain;
pub mod limitwait;
pub mod masters;
pub mod opts;
pub mod pool;
pub mod quota;
pub mod rampeak;
pub mod redact;
pub mod reset;
pub mod sessions;
pub mod settings;
pub mod settingsline;
mod sourcefile;
pub mod sourcepick;
pub mod sources;
mod span;
pub mod state;
pub mod texts;
pub mod waits;
pub mod world;

pub use end::End;
pub use opts::Opts;
pub use settings::Settings;
pub use texts::{
    tools_of, Texts, BACKGROUND_PROMPT, BASE_TOOLS, NO_WAKEUPS, READ_TOOLS, SCREEN_RULE,
    WAIT_TOOLS, WORKFLOWS_NOTE,
};

use crate::reader::agy::Keys;
use crate::reader::cloudcompare::Compare;
use crate::reader::quota::Quota;
use crate::reader::settings::{Source, JOBS, JOB_SETTINGS};
use crate::reader::sources::{Pool, Step};
use crate::reader::when::When;
use agy::{Agy, AGY_GOES_ON};
use chain::{Chain, ChainSources};
use clock::Clock;
use cloud::{Cloud, CloudEnd, BLOCKER};
use config::SessionConfig;
use ends::Ends;
use goeson::GoesOn;
use jiff::tz::TimeZone;
use limitwait::LimitWait;
use prw_core::cli::headless::Headless;
use prw_core::cli::Cli;
use quota::PoolQuota;
use rampeak::RamPeak;
use serde_json::Value;
use sessions::Sessions;
use sourcefile::SourceFile;
use sourcepick::{Decision, OnGate, Pick, SourcePick, SourceState};
use sources::SessionSources;
use span::SessionSpan;
use state::SessionState;
use waits::{Wait, Waits};

pub const MOST_CUTS: u32 = 6;
pub const AFTER_DROP: u64 = 60;
const ROOM_LOOK: u64 = 60;
pub const ROOM_AGAIN: &str = "the wait for room ended, it starts";

pub struct Session<'a> {
    clock: &'a dyn Clock,
    state: &'a dyn SessionState,
    config: &'a dyn SessionConfig,
    sources: &'a dyn SessionSources,
    sessions: &'a dyn Sessions,
}

#[derive(Clone, Copy)]
struct Walk {
    urgent: bool,
    job_waits: bool,
    pick: Source,
    pinned: Option<Step>,
}

impl Walk {
    fn held_pick(self) -> bool {
        matches!(self.pick, Source::Antigravity | Source::Api)
            || (self.pick == Source::Order && self.pinned.is_some())
    }

    fn waits(self, masters: masters::Masters) -> bool {
        self.held_pick() || !masters.is_on(Step::Subscription)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gated {
    No,
    Other,
    Subscription,
}

impl Gated {
    fn any(self) -> bool {
        self != Self::No
    }
}

struct QuotaPick {
    last: Option<Quota>,
    checked: bool,
    rested: Vec<bool>,
    why: String,
    gated: Gated,
    sub_passed_for_week: bool,
}

impl QuotaPick {
    fn new(steps: usize) -> Self {
        Self {
            last: None,
            checked: false,
            rested: vec![false; steps],
            why: String::new(),
            gated: Gated::No,
            sub_passed_for_week: false,
        }
    }

    fn fresh_walk(&mut self) {
        self.why.clear();
        self.gated = Gated::No;
        self.sub_passed_for_week = false;
    }
}

impl<'a> Session<'a> {
    pub fn new(
        clock: &'a dyn Clock,
        state: &'a dyn SessionState,
        config: &'a dyn SessionConfig,
        sources: &'a dyn SessionSources,
        sessions: &'a dyn Sessions,
    ) -> Self {
        Self {
            clock,
            state,
            config,
            sources,
            sessions,
        }
    }

    pub fn run(&self, task: &str, label: &str, opts: Opts) -> End {
        let span = SessionSpan::open(label, &opts.item);
        let end = span.in_scope(|| self.walk(task, label, opts));
        SessionSpan::ended(&span, &end);
        end
    }

    fn walk(&self, task: &str, label: &str, mut opts: Opts) -> End {
        let stage = if opts.retry {
            "retry"
        } else {
            Self::stage_of(label)
        };
        let s = match opts.settings.take() {
            Some(own) => own,
            None => self.config.settings(stage, &opts.size),
        };
        let ran_of = |model: &str, effort: &str, on_agy: bool| {
            let mut parts = vec![
                Settings::shown(model).to_string(),
                Settings::shown(effort).to_string(),
            ];
            if !on_agy {
                parts.push(format!(
                    "workflows {}",
                    if s.flows.is_empty() {
                        "off"
                    } else {
                        s.flows.as_str()
                    }
                ));
            }
            parts.join(" · ")
        };
        let has_review = label == "build" && Self::reviewed(&opts.size, opts.multi_part);
        let base_review = has_review.then(|| self.config.settings("review", &opts.size));
        let listed = self.sessions.agy_catalog();
        let base_set = s.clone();
        let costs = if opts.plans.is_empty() && opts.before.is_empty() {
            String::new()
        } else {
            format!("{}\n{}\n", opts.plans.join(" "), opts.before.join(" "))
        };
        let base_task = if opts.fallback_task.is_empty() {
            task
        } else {
            opts.fallback_task.as_str()
        };
        let mut parts = vec![
            self.config.charter().trim().to_string(),
            base_task.to_string(),
            SCREEN_RULE.to_string(),
        ];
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
        let mut never_done = || false;
        let done: &mut dyn FnMut() -> bool = match opts.done.take() {
            Some(done) => done,
            None => &mut never_done,
        };
        let (lane, pauses, held) = (self.config.lane(), self.config.pauses(), self.config.held());
        let folder = crate::read::folder(crate::ship::lane::Lane::state_of(&lane));
        SessionSpan::stage(
            stage,
            (!lane.is_empty() || !opts.item.is_empty()).then_some(folder),
        );
        let (mut prompt, mut sid, mut sid_agy, mut sid_dir) = match opts.resume.as_ref() {
            Some(r) if !r.sid.is_empty() => {
                (task.to_string(), r.sid.clone(), r.agy, r.guard_dir.clone())
            }
            _ => (base.clone(), String::new(), false, String::new()),
        };
        let mut last_sid: Option<end::ResumeSid> = None;
        let mut sids: Vec<String> = vec![];
        let mut answer = String::new();
        let mut result;
        let mut cuts = 0;
        let mut on_agy;
        let mut in_cloud;
        let mut ram;
        let mut out_till = 0;
        let stage_order = self.sources.order(stage);
        let (order, pinned, pick, mut masters) = (
            stage_order.steps,
            stage_order.pinned,
            self.sources.pick(stage),
            self.sources.masters(),
        );
        let mut cell_steps = order.clone();
        if let Some(pin) = pinned {
            if !cell_steps.contains(&pin) {
                cell_steps.push(pin);
            }
        }
        let cells: Vec<(Step, Settings)> = cell_steps
            .iter()
            .filter_map(|step| Some((*step, self.sources.settings_of(step, stage, &opts.size)?)))
            .collect();
        let rev_cells: Vec<(Step, Settings)> = if has_review {
            cell_steps
                .iter()
                .filter_map(|step| {
                    Some((*step, self.sources.settings_of(step, "review", &opts.size)?))
                })
                .collect()
        } else {
            vec![]
        };
        let mut src = ChainSources {
            order: &order,
            pinned,
            cat: &listed,
            cells: &cells,
            keys: Keys::ALL,
        };
        if masters.any_agy() {
            for step in Chain::api_agy(&src, masters) {
                let held = self.sources.agy_key(&step);
                match step {
                    Step::Agy(Pool::Gemini, _) => src.keys.gemini = held,
                    _ => src.keys.claude = held,
                }
                if !src.keys.holds(&step) {
                    self.state.say(&format!(
                        "  {label} session: {} has no key in the keychain, so it is skipped",
                        step.label()
                    ));
                }
            }
            for (skipped, model) in Chain::skipped_unlisted(&src, masters, &base_set) {
                self.state.say(&format!(
                    "  {label} session: {} dropped, {model} is not in agy's model list",
                    skipped.label()
                ));
            }
        }
        let mut steps = Chain::of(&src, pick, masters, &base_set);
        let job_waits = label != "doctor" && JOBS.iter().any(|(key, ..)| *key == label);
        let mut walk = Walk {
            urgent: false,
            job_waits,
            pick,
            pinned,
        };
        if steps.is_empty() && !walk.waits(masters) {
            self.state
                .say(&format!("  {label} session: no step left to run"));
            return End {
                result: format!("FAILED {label} · no step left to run"),
                limit_wait: LimitWait::none(),
                ..End::default()
            };
        }
        let mut picked: Option<usize> = None;
        let mut tried = vec![false; steps.len()];
        let mut told = None;
        let mut skip_told = false;
        let mut quota = QuotaPick::new(steps.len());
        let mut step;
        let mut step_s;
        let mut agy_model;
        loop {
            if !Waits::ready(
                self.clock,
                self.state,
                self.config,
                &Wait {
                    file: &opts.ends,
                    held: &held,
                    item: &opts.item,
                    wait_only: true,
                },
                &mut *over,
            ) {
                let why = if !opts.item.is_empty() && self.state.item_parked(&opts.item) {
                    "not started again, its item was parked"
                } else if over() {
                    "not started, its item ended while it waited"
                } else {
                    "not started again, the runner's STOP came while it waited"
                };
                self.state.say(&format!("  {label} session: {why}"));
                return End::stopped(answer);
            }
            walk.urgent = self.config.urgent(&opts.item);
            let at = match picked.take() {
                Some(idx) => idx,
                None => match self.next_ready(&steps, &tried, walk, masters, &mut quota) {
                    Some(idx) => {
                        if quota.sub_passed_for_week && steps.get(idx) == Some(&Step::Api) {
                            self.state.say(
                                "  the Claude week is full: the session goes on to the API credit",
                            );
                        }
                        idx
                    }
                    None => steps.len(),
                },
            };
            if at >= steps.len() {
                let live = self.sources.masters();
                let live_pin = self.sources.order(stage).pinned;
                if live != masters || live_pin != walk.pinned {
                    masters = live;
                    walk.pinned = live_pin;
                    src.pinned = live_pin;
                    steps = self.rechain(&mut src, pick, masters, &base_set, &mut quota);
                    quota.fresh_walk();
                    picked = None;
                    tried = vec![false; steps.len()];
                    continue;
                }
            }
            if at >= steps.len() && self.no_source_yet(&steps, walk, masters, &quota) {
                let job_week_only = walk.job_waits
                    && self.sources.week_full()
                    && !steps
                        .iter()
                        .any(|s| *s != Step::Subscription && self.sources.ready(s));
                if !held.is_empty() || opts.no_source_wait {
                    if job_week_only && held.is_empty() {
                        self.state.say(&format!(
                            "  {label} session: the Claude week is at 100 %: no source wait"
                        ));
                    } else {
                        let why = if held.is_empty() {
                            "the caller does not wait"
                        } else {
                            "the lock's holder waits for one"
                        };
                        self.state
                            .say(&format!("  {label} session: no source has room, {why}"));
                    }
                    return End::waits_for_source();
                }
                if told.is_none() {
                    if walk.waits(masters) {
                        let line = self.held_wait_line(label, pick, walk.pinned, masters, &steps);
                        self.state.say(&line);
                    } else if job_week_only {
                        self.state.say(&format!(
                            "  {label} session: the Claude week is at 100 %: it waits for the reset"
                        ));
                    } else {
                        let back = self.refill(&steps);
                        let full = self.sources.week_full();
                        self.sources.waits_for_room(label, back, full, &quota.why);
                    }
                    told = Some(SessionSpan::room_wait(label));
                }
                self.clock.sleep(ROOM_LOOK);
                if walk.waits(masters) {
                    masters = self.sources.masters();
                    walk.pinned = self.sources.order(stage).pinned;
                    src.pinned = walk.pinned;
                    steps = self.rechain(&mut src, pick, masters, &base_set, &mut quota);
                }
                quota.fresh_walk();
                picked = None;
                tried = vec![false; steps.len()];
                continue;
            }
            if at >= steps.len() {
                self.state
                    .say(&format!("  {label} session: no step ready to run"));
                return End {
                    result: format!("FAILED {label} · no step ready to run"),
                    limit_wait: LimitWait::none(),
                    ..End::default()
                };
            }
            if told.take().is_some() {
                self.state.say(&format!("  {label} session: {ROOM_AGAIN}"));
            }
            step = steps[at];
            step_s = Chain::step_level(&step, &base_set, &src);
            on_agy = matches!(step, Step::Agy(..));
            agy_model = if on_agy {
                step_s.model.clone()
            } else {
                String::new()
            };
            let skip_why = self.gate_skip_why(label, step, &agy_model, &quota, &mut skip_told);
            if !sid.is_empty() && sid_agy != on_agy {
                sid.clear();
                sid_dir.clear();
                last_sid = None;
                prompt = format!("{AGY_GOES_ON}\n\n{base}");
            }
            answer = self.config.answer_file(label);
            let how = format!(
                "{stage} · {}",
                ran_of(&step_s.model, &step_s.effort, on_agy)
            );
            self.state.write(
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
            self.config.started(&answer);
            let rev_src = ChainSources {
                order: &order,
                pinned: walk.pinned,
                cat: &listed,
                cells: &rev_cells,
                keys: src.keys,
            };
            let step_review = base_review
                .as_ref()
                .map(|base| Chain::step_level(&step, base, &rev_src));
            self.state.write(
                &format!("{answer}.source"),
                &SourceFile::of(
                    step,
                    &step_s,
                    &agy_model,
                    out_till,
                    step_review.as_ref(),
                    &listed,
                    &skip_why,
                ),
            );
            if !opts.item.is_empty() {
                self.state.write(
                    &format!("{answer}.item"),
                    &format!("{folder}\n{}\n", opts.item),
                );
                self.state.item_session(folder, &opts.item, &answer, step);
            }
            ram = 0;
            in_cloud = if step == Step::Subscription && label == "build" {
                match self.in_the_cloud(&mut opts, &answer, &mut ram) {
                    Ok(ran) => ran,
                    Err(end) => return end,
                }
            } else {
                false
            };
            let mut guard_dir = String::new();
            if on_agy {
                if self.sources.agy_key(&step) {
                    let told = if sid.is_empty() {
                        format!("{prompt}\n\n{}", self.sessions.agy_note())
                    } else {
                        prompt.clone()
                    };
                    guard_dir = self.sessions.agy_guard_dir(&answer, &sid_dir);
                    ram = self.sessions.claude(
                        &answer,
                        label,
                        &Agy::args(&told, &sid, &agy_model, &step_s, &listed, &step, &guard_dir),
                        Agy::bin(&step),
                    );
                    self.sessions.agy_guard_drop(&guard_dir);
                } else {
                    self.state.say(&format!(
                        "  {}: no key read from the keychain, agy not started",
                        step.label()
                    ));
                }
            } else if !in_cloud {
                let (guard, mcp) = (self.config.guard(), self.config.mcp());
                let claude_prompt = if sid.is_empty() && s.flows == "on" && label == "build" {
                    format!("{prompt}\n\n{WORKFLOWS_NOTE}")
                } else {
                    prompt.clone()
                };
                ram = self.sessions.claude(
                    &answer,
                    label,
                    &Self::claude_args(
                        &claude_prompt,
                        &sid,
                        &step_s,
                        &guard,
                        &Self::name(&lane, label),
                        &mcp,
                        label,
                    ),
                    if step == Step::Api {
                        "api"
                    } else {
                        Cli::Claude.word()
                    },
                );
            }
            let signed_in = Agy::on_key(&step) && self.sessions.agy_signed_in(&answer, step);
            let sid_text = self.state.read(&format!("{answer}.sid"));
            let own = sid_text.split('\n').next().unwrap_or("").to_string();
            if !own.is_empty() && !in_cloud {
                last_sid = Some(end::ResumeSid {
                    sid: own.clone(),
                    agy: on_agy,
                    guard_dir: guard_dir.clone(),
                });
            }
            if !own.is_empty() && !on_agy && !sids.contains(&own) {
                sids.push(own.clone());
            }
            let (text, err) = (
                self.state.read(&answer),
                self.state.read(&format!("{answer}.err")),
            );
            result = self.sure_of(&Self::result_of(&text), label);
            if result.is_empty() && done() {
                result = format!("READY {label}");
            }
            if !result.is_empty() {
                if on_agy {
                    self.sources.agy_ok(&step);
                }
                break;
            }
            if !opts.item.is_empty() && self.state.item_parked(&opts.item) {
                self.state
                    .say(&format!("  {label} session: stopped, its item was parked"));
                return End::stopped(answer);
            }
            if step == Step::Api && Ends::credit_gone(&text, &err) {
                tried[at] = true;
                let next_at = self.next_ready(&steps, &tried, walk, masters, &mut quota);
                let live = self.sources.masters();
                if next_at.is_none()
                    && (walk.waits(live) || self.no_source_yet(&steps, walk, live, &quota))
                {
                    self.sessions.credit_used_up("on a source once it opens");
                    self.state.say(&format!("  {label} session: the API credit ran out: it waits for a source with room"));
                    if !sid_text.is_empty() {
                        prompt = Texts::cut_off(false);
                        sid = own;
                    }
                    sid_agy = false;
                    picked = Some(steps.len());
                    continue;
                }
                let Some(next_at) = next_at else {
                    self.sessions.credit_used_up("nowhere (no step left)");
                    self.state.say(&format!(
                        "  {label} session: the API credit ran out: no step left to run"
                    ));
                    break;
                };
                picked = Some(next_at);
                let next = Self::where_next(steps[next_at]);
                self.sessions.credit_used_up(&next);
                self.state.say(&format!(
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
                if let Some(next_at) = self.next_ready(&steps, &tried, walk, masters, &mut quota) {
                    picked = Some(next_at);
                    self.state.say(&format!("  {label} session: the Claude week's limit is reached: it goes on at once {}", Self::where_next(steps[next_at])));
                    if !sid_text.is_empty() {
                        prompt = Texts::cut_off(false);
                        sid = own;
                    }
                    sid_agy = false;
                    continue;
                }
            }
            if !on_agy && Settings::is_fable(&step_s.model) && Ends::fable_limited(&text, &err) {
                self.state.say(&format!(
                    "  {label} session: Fable's limit is reached; it runs again after the reset"
                ));
                break;
            }
            if !on_agy && Ends::login_end(&text, &err) {
                Waits::login_failed(self.clock, self.state);
                break;
            }
            if let Some(on) = GoesOn::of(self.state, &text, &err, on_agy)
                .filter(|_| cuts < MOST_CUTS && !sid_text.is_empty())
            {
                (sid, sid_agy, sid_dir) = (own, on_agy, guard_dir);
                cuts += 1;
                self.state.say(&format!(
                    "  {label} session {}: it goes on in the same session when it is green",
                    on.said
                ));
                prompt = on.prompt;
                if on.wait > 0 {
                    self.clock.sleep(on.wait);
                }
                picked = Some(at);
                continue;
            }
            if !on_agy {
                break;
            }
            if !signed_in && (Agy::refused(&err) || self.sources.agy_missed(&step) >= 2) {
                let line = Some(Agy::refusal_line(&err))
                    .filter(|line| !line.is_empty())
                    .unwrap_or_else(|| "two sessions in a row ended with no result".to_string());
                out_till = Agy::refusal_until(&line, self.clock.now());
                if step.is_agy_signin() {
                    quota.last = self.sources.read_quota(true);
                    quota.checked = true;
                    quota.rested[at] = true;
                }
                if let Some(until) = quota
                    .last
                    .as_ref()
                    .and_then(|q| PoolQuota::step_refill_at(q, step, self.clock.now()))
                {
                    out_till = out_till.max(until);
                    self.sources.agy_exhausted(&step, out_till);
                } else {
                    self.sources.agy_refused(&step, &line, out_till);
                }
            }
            tried[at] = true;
            let Some(next_at) = self.next_ready(&steps, &tried, walk, masters, &mut quota) else {
                if self.no_source_yet(&steps, walk, self.sources.masters(), &quota) {
                    prompt = format!("{AGY_GOES_ON}\n\n{base}");
                    sid.clear();
                    sid_dir.clear();
                    last_sid = None;
                    sid_agy = false;
                    cuts = 0;
                    picked = Some(steps.len());
                    continue;
                }
                self.state.say(&format!(
                    "  {label} session: Antigravity stopped partway: no step left to run"
                ));
                break;
            };
            picked = Some(next_at);
            self.state.say(&format!(
                "  {label} session: Antigravity stopped partway: it goes on at once {}",
                Self::goes(steps[next_at])
            ));
            prompt = format!("{AGY_GOES_ON}\n\n{base}");
            sid.clear();
            sid_dir.clear();
            last_sid = None;
            sid_agy = false;
            cuts = 0;
        }
        let used = if on_agy {
            Agy::tokens_line(
                self.state
                    .read(&format!("{answer}.tokens"))
                    .trim()
                    .parse()
                    .unwrap_or(0),
            )
        } else if in_cloud {
            Compare::about(Compare::estimate(
                &self.state.log(),
                &ran_of(&step_s.model, &step_s.effort, false),
            ))
        } else {
            self.sessions.usage(&sids)
        };
        let shown = match &step {
            Step::Agy(..) => ran_of(&agy_model, &step_s.effort, true),
            _ if in_cloud => format!("Cloud · {}", ran_of(&step_s.model, &step_s.effort, false)),
            _ => ran_of(&step_s.model, &step_s.effort, false),
        };
        let said = if result.is_empty() {
            format!("no result line (see {answer})")
        } else {
            result.clone()
        };
        SessionSpan::ran(
            &answer,
            step,
            (
                if on_agy { &agy_model } else { &step_s.model },
                &step_s.effort,
            ),
            ram,
        );
        let ram = RamPeak::words(ram);
        self.state.say(&format!(
            "  {label} session: {said} · {used} · {}{ram}",
            if stage == label {
                shown
            } else {
                format!("{stage} · {shown}")
            }
        ));
        let (text, err) = (
            self.state.read(&answer),
            self.state.read(&format!("{answer}.err")),
        );
        let model = if step_s.model.is_empty() {
            self.state
                .read(&format!("{answer}.model"))
                .trim()
                .to_string()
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
            limit_wait: LimitWait::after(&Ends::limit_line(&text, &err), self.clock.now()),
            result,
            answer,
            model,
            stopped: false,
            resume: if in_cloud {
                None
            } else {
                last_sid.map(Box::new)
            },
        }
    }

    fn in_the_cloud(&self, opts: &mut Opts, answer: &str, ram: &mut u64) -> Result<bool, End> {
        let Some(cloud) = opts.cloud.take() else {
            return Ok(false);
        };
        let item = opts.item.as_str();
        let (end, peak) = Cloud::run(
            self.clock,
            self.state,
            self.config,
            self.sessions,
            &cloud,
            (answer, &opts.ends, item),
        );
        *ram = peak;
        match end {
            CloudEnd::Built(sha) => self.state.write(answer, &format!("READY {sha} {item}\n")),
            CloudEnd::Failed(why) if Cloud::names_macos(&why) => {
                self.state.say(&format!(
                    "  build session: the cloud build needs macOS ({why}): it builds on this machine"
                ));
                return Ok(false);
            }
            CloudEnd::Failed(why) => self
                .state
                .write(answer, &format!("FAILED {item} · {why}\n")),
            CloudEnd::NeedsApp => {
                self.state.say(&format!(
                    "  build session: no cloud session started: {BLOCKER}"
                ));
                self.sessions.cloud_blocked(BLOCKER);
                return Ok(false);
            }
            CloudEnd::Blocked(why) => {
                self.state
                    .say(&format!("  build session: no cloud session started: {why}"));
                return Ok(false);
            }
            CloudEnd::Silent => return Ok(false),
            CloudEnd::Stopped => return Err(End::stopped(answer.to_string())),
        }
        Ok(true)
    }

    pub fn stage_of(label: &str) -> &str {
        match label {
            job if JOB_SETTINGS.iter().any(|(key, ..)| *key == job) => job,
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
            l == "ALONE"
                || ["READY ", "WAITING ", "FAILED ", "PARKED ", "FOLD "]
                    .iter()
                    .any(|word| l.starts_with(word))
        };
        answer
            .split('\n')
            .map(bare)
            .rfind(is_result)
            .unwrap_or_default()
    }

    pub fn sure_of(&self, result: &str, label: &str) -> String {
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
        let real = self.sessions.commit_of(sha);
        if real == sha {
            return result.to_string();
        }
        if real.is_empty() {
            return format!("FAILED {label} · the READY sha {sha} is not a commit");
        }
        self.state.say(&format!("  {label} session: the READY sha {sha} is not a commit, its folder's HEAD {real} starts the same: used"));
        [Some(word), Some(real.as_str()), rest]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn name(lane: &str, label: &str) -> String {
        match (label, lane) {
            ("doctor" | "triage" | "finder" | "optimizer", _) => format!("pr-watch-{label}"),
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
        label: &str,
    ) -> Vec<String> {
        let mut args =
            Cli::Claude
                .provider()
                .command(&prw_core::cli::runcommand::RunCommand::Headless(
                    &Headless {
                        prompt: prompt.to_string(),
                        conversation: sid.to_string(),
                        name: name.to_string(),
                        model: s.model.clone(),
                        effort: s.effort.clone(),
                        include_effort: true,
                        settings: guard.to_string(),
                        disallowed_tools: NO_WAKEUPS.to_string(),
                        mcp_config: mcp.to_string(),
                        ..Headless::default()
                    },
                ));
        if let Some(list) = tools_of(label) {
            args.extend([
                "--disable-slash-commands".to_string(),
                "--tools".to_string(),
                list.to_string(),
            ]);
        }
        args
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

    fn source_state<'b>(
        &self,
        steps: &'b [Step],
        walk: Walk,
        mut masters: masters::Masters,
        quota: Option<&'b Quota>,
        now: jiff::Timestamp,
    ) -> SourceState<'b> {
        let now_sec = now.as_second();
        let mut key_rests = [None; 6];
        let mut credit_used_up_at = None;
        for &step in steps {
            if !self.sources.ready(&step) {
                if step == Step::Api {
                    credit_used_up_at = Some(now_sec);
                } else if step.is_agy() {
                    key_rests[SourceState::step_index(step)] = Some(now_sec + 1);
                } else {
                    masters = masters.with(step, false);
                }
            }
        }
        SourceState {
            steps,
            pick: walk.pick,
            pinned: walk.pinned,
            masters,
            key_rests,
            quota,
            credit_used_up_at,
            week_full: self.sources.week_full(),
            job_waits: walk.job_waits,
            gate_held: &[],
            on_gate: OnGate::of(self.config.gate_fallback()),
            urgent: walk.urgent,
            now,
        }
    }

    fn next_ready(
        &self,
        steps: &[Step],
        tried: &[bool],
        walk: Walk,
        masters: masters::Masters,
        quota: &mut QuotaPick,
    ) -> Option<usize> {
        quota.fresh_walk();
        let state = self.source_state(steps, walk, masters, None, self.clock.now());
        let pick = SourcePick::new(state);
        let mut room_why = String::new();
        let decision = pick.decide_with(
            tried,
            |idx, step| {
                if step.is_agy_signin() {
                    self.pool_open(step, idx, quota)
                } else {
                    self.sources.ready(&step)
                }
            },
            |pools| {
                let room = self.sources.room_on(pools);
                room_why = room.why;
                room.step
            },
        );
        self.record_decision(steps, tried, &decision, room_why, quota)
    }

    fn record_decision(
        &self,
        steps: &[Step],
        tried: &[bool],
        decision: &Decision,
        room_why: String,
        quota: &mut QuotaPick,
    ) -> Option<usize> {
        if !room_why.is_empty() {
            quota.why = room_why;
        }
        quota.sub_passed_for_week = decision.sub_passed_for_week;
        if decision.gated_sub {
            quota.gated = Gated::Subscription;
        } else if decision.gated {
            quota.gated = Gated::Other;
        }
        match decision.pick {
            Pick::Picked { step, .. } => steps
                .iter()
                .enumerate()
                .position(|(i, s)| !tried.get(i).copied().unwrap_or(false) && *s == step),
            Pick::Waits { .. } => None,
        }
    }

    fn pool_open(&self, step: Step, idx: usize, quota: &mut QuotaPick) -> bool {
        if !self.sources.ready(&step) {
            quota.rested[idx] = true;
            return false;
        }
        if !quota.checked || quota.rested[idx] {
            quota.last = self.sources.read_quota(false);
            quota.checked = true;
            quota.rested[idx] = false;
        }
        if let Some(until) = quota
            .last
            .as_ref()
            .and_then(|q| PoolQuota::step_refill_at(q, step, self.clock.now()))
        {
            self.sources.agy_exhausted(&step, until);
            quota.rested[idx] = true;
            return false;
        }
        true
    }

    fn rechain(
        &self,
        src: &mut ChainSources,
        pick: Source,
        masters: masters::Masters,
        base_set: &Settings,
        quota: &mut QuotaPick,
    ) -> Vec<Step> {
        if masters.any_agy() {
            for step in Chain::api_agy(src, masters) {
                let has_key = self.sources.agy_key(&step);
                match step {
                    Step::Agy(Pool::Gemini, _) => src.keys.gemini = has_key,
                    _ => src.keys.claude = has_key,
                }
            }
        }
        let steps = Chain::of(src, pick, masters, base_set);
        quota.rested = vec![false; steps.len()];
        quota.checked = false;
        steps
    }

    fn no_source_yet(
        &self,
        steps: &[Step],
        walk: Walk,
        masters: masters::Masters,
        quota: &QuotaPick,
    ) -> bool {
        let state = self.source_state(steps, walk, masters, quota.last.as_ref(), self.clock.now());
        let pick = SourcePick::new(state);
        (walk.waits(masters) && !steps.iter().any(|s| pick.step_ready(*s)))
            || quota.gated.any()
            || pick.skips_subscription()
    }

    fn gate_skip_why(
        &self,
        label: &str,
        step: Step,
        agy_model: &str,
        quota: &QuotaPick,
        skip_told: &mut bool,
    ) -> String {
        if quota.gated != Gated::Subscription || step == Step::Subscription {
            return String::new();
        }
        let figs = crate::cmds::usage::gate::GateRun::figures(&quota.why);
        if !*skip_told {
            let taken = if matches!(step, Step::Agy(..)) && !agy_model.is_empty() {
                format!("{} {}", step.short_name(), Settings::shown(agy_model))
            } else {
                step.short_name().to_string()
            };
            let detail = if figs.is_empty() {
                String::new()
            } else {
                format!(" ({figs})")
            };
            self.state.say(&format!(
                "  {label} session: Claude subscription is skipped, the usage gate has no room{detail}, it runs on {taken}"
            ));
            *skip_told = true;
        }
        if figs.is_empty() {
            "Claude subscription skipped: usage gate".to_string()
        } else {
            format!("Claude subscription skipped: usage gate ({figs})")
        }
    }

    fn held_wait_line(
        &self,
        label: &str,
        pick: Source,
        pinned: Option<Step>,
        masters: masters::Masters,
        steps: &[Step],
    ) -> String {
        if pick == Source::Order {
            if let Some(pin) = pinned {
                if !masters.is_on(pin) {
                    return format!(
                        "  {label} session: {} is pinned and off: it waits until you turn it on",
                        pin.label()
                    );
                }
                return match self
                    .refill(steps)
                    .and_then(|until| When::back(until, self.clock.now(), &TimeZone::system(), ""))
                {
                    Some(when) => format!(
                        "  {label} session: {} is pinned and out of quota: it waits until {when}",
                        pin.label()
                    ),
                    None => format!(
                        "  {label} session: {} is pinned and not ready: it waits",
                        pin.label()
                    ),
                };
            }
        }
        match pick {
            _ if masters.none() => {
                format!("  {label} session: every source is off: it waits until you turn one on")
            }
            Source::Subscription if !masters.is_on(Step::Subscription) => {
                format!("  {label} session: Claude subscription is off for all: it waits until you turn it on")
            }
            Source::Order if !masters.is_on(Step::Subscription) => {
                format!("  {label} session: Claude subscription is off and no other source can run: it waits")
            }
            Source::Antigravity if !masters.any_agy() => {
                format!(
                    "  {label} session: Antigravity is off for all: it waits until you turn it on"
                )
            }
            Source::Antigravity => match self
                .refill(steps)
                .and_then(|until| When::back(until, self.clock.now(), &TimeZone::system(), ""))
            {
                Some(when) => {
                    format!("  {label} session: Antigravity is out of quota: it waits until {when}")
                }
                None => format!("  {label} session: Antigravity has no step ready: it waits"),
            },
            Source::Api if !masters.is_on(Step::Api) => {
                format!("  {label} session: Claude API credit is off for all: it waits until you turn it on")
            }
            _ => format!("  {label} session: Claude API credit is resting: it waits"),
        }
    }

    fn refill(&self, steps: &[Step]) -> Option<i64> {
        self.sources.agy_until(steps)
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

    pub fn reviewed(size: &str, multi_part: bool) -> bool {
        matches!(size, "L" | "XL") || (size == "M" && multi_part)
    }
}
