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
mod files;
pub mod flags;
pub mod goeson;
pub mod holdwake;
pub mod keychain;
pub mod limitwait;
pub mod masters;
pub mod opts;
mod outside;
pub mod pool;
pub mod probe;
mod prompt;
pub mod quota;
pub mod rampeak;
pub mod redact;
pub mod reset;
mod run;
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

use crate::reader::agy::{AgyCatalog, Keys};
use crate::reader::quota::Quota;
use crate::reader::settings::{Source, JOBS, JOB_SETTINGS};
use crate::reader::sources::{Pool, Step};
use crate::reader::when::When;
use crate::standing::{self, WaitWhy};
use agy::{Agy, MOST_DEAF_RETRIES};
use chain::{Chain, ChainSources};
use clock::Clock;
use config::SessionConfig;
use ends::{ClassifyCtx, EndCtx, Ended, Ends};
use files::{BeforeCtx, FinishCtx, SessionFiles};
use goeson::GoesOn;
use jiff::tz::TimeZone;
use limitwait::LimitWait;
use pool::KeyRest;
use prompt::Prompt;
use prw_core::cli::headless::Headless;
use prw_core::cli::Cli;
use quota::PoolQuota;
use run::{Run, RunOutcome, StartCtx};
use serde_json::Value;
use sessions::Sessions;
use sourcepick::{Decision, OnGate, Pick, SourcePick, SourceState};
use sources::SessionSources;
use span::SessionSpan;
use state::SessionState;
use waits::{Ready, Wait, Waits};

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
    last_wait: Option<(sourcepick::WaitWhy, Option<i64>)>,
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
            last_wait: None,
        }
    }

    fn fresh_walk(&mut self) {
        self.why.clear();
        self.gated = Gated::No;
        self.sub_passed_for_week = false;
        self.last_wait = None;
    }
}

struct WalkChain {
    order: Vec<Step>,
    cells: Vec<(Step, Settings)>,
    rev_cells: Vec<(Step, Settings)>,
    size: String,
    listed: AgyCatalog,
    base_set: Settings,
    base_review: Option<Settings>,
    keys: Keys,
    masters: masters::Masters,
    steps: Vec<Step>,
    walk: Walk,
    tried: Vec<bool>,
    quota: QuotaPick,
    told: Option<tracing::Span>,
    skip_told: bool,
    start_at: usize,
    picked: Option<usize>,
    agy_retried: bool,
    deaf_tries: u32,
    unread: Option<String>,
}

impl WalkChain {
    fn src(&self) -> ChainSources<'_> {
        ChainSources {
            order: &self.order,
            pinned: self.walk.pinned,
            cat: &self.listed,
            cells: &self.cells,
            keys: self.keys,
        }
    }

    fn rev_src(&self) -> ChainSources<'_> {
        ChainSources {
            order: &self.order,
            pinned: self.walk.pinned,
            cat: &self.listed,
            cells: &self.rev_cells,
            keys: self.keys,
        }
    }
}

struct StepMeta {
    step: Step,
    step_s: Settings,
    on_agy: bool,
    agy_model: String,
    skip_why: String,
    step_review: Option<Settings>,
}

struct StepTurn<'a> {
    prompt_tpl: &'a Prompt,
    label: &'a str,
    at: usize,
    step: Step,
    outcome: &'a RunOutcome,
    answer: &'a str,
    text: &'a str,
    err: &'a str,
}

struct WalkEnv<'a> {
    prompt_tpl: &'a Prompt,
    label: &'a str,
    stage: &'a str,
    folder: &'a str,
    lane: &'a str,
    pauses: &'a str,
    costs: &'a str,
    base_flows: &'a str,
    item: String,
}

struct TurnOutput<'a> {
    text: &'a str,
    err: &'a str,
}

struct FinishedTurn {
    answer: String,
    result: String,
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
        let costs = SessionFiles::costs_of(&opts);
        let prompt_tpl = Prompt::new(
            &self.config.charter(),
            task,
            label,
            &s,
            &opts,
            self.sessions.agy_note(),
        );
        let (lane, pauses, held) = (self.config.lane(), self.config.pauses(), self.config.held());
        let folder = crate::snapshot::Snapshot::folder(crate::ship::lane::Lane::state_of(&lane));
        SessionSpan::stage(
            stage,
            (!lane.is_empty() || !opts.item.is_empty()).then_some(folder),
        );
        let mut run = Run::new(&prompt_tpl);
        let mut chain = match self.init_chain(label, stage, &opts, &s) {
            Ok(chain) => chain,
            Err(end) => return end,
        };
        let env = WalkEnv {
            prompt_tpl: &prompt_tpl,
            label,
            stage,
            folder,
            lane: &lane,
            pauses: &pauses,
            costs: &costs,
            base_flows: &s.flows,
            item: opts.item.clone(),
        };
        let mut never = || false;
        let over: &mut dyn FnMut() -> bool = opts.over.take().unwrap_or(&mut never);
        let mut never_done = || false;
        let done: &mut dyn FnMut() -> bool = opts.done.take().unwrap_or(&mut never_done);
        let mut answer = String::new();
        loop {
            let at = match self.pick_step(&mut chain, &env, &opts, &held, &answer, over) {
                Ok(idx) => idx,
                Err(end) => return end,
            };
            let meta = self.step_meta(&mut chain, label, at);
            if !run.sid.is_empty() && run.sid_agy != meta.on_agy {
                run.afresh(&prompt_tpl);
            }
            answer = self.config.answer_file(label);
            self.write_before(&chain, &run, &meta, &env, &answer);
            let outcome = self.run_start(&mut run, &chain, &meta, &env, &answer, &mut opts);
            if let Some(end) = outcome.cloud_stopped {
                return end;
            }
            let (text, err) = (
                self.state.read(&answer),
                self.state.read(&format!("{answer}.err")),
            );
            let output = TurnOutput {
                text: &text,
                err: &err,
            };
            let ended = self.classify_end(&meta, &run, &outcome, &env, &output, done);
            let turn = StepTurn {
                prompt_tpl: &prompt_tpl,
                label,
                at,
                step: meta.step,
                outcome: &outcome,
                answer: &answer,
                text: &text,
                err: &err,
            };
            match self.advance(ended, &mut chain, &mut run, &turn) {
                Ok(Some(result)) => {
                    return self.finish_end(
                        &meta,
                        &run,
                        &outcome,
                        &env,
                        FinishedTurn { answer, result },
                    );
                }
                Ok(None) => {}
                Err(end) => return end,
            }
        }
    }

    fn step_meta(&self, chain: &mut WalkChain, label: &str, at: usize) -> StepMeta {
        let step = chain.steps[at];
        let step_s = Chain::step_level(&step, &chain.base_set, &chain.src());
        let on_agy = matches!(step, Step::Agy(..));
        let agy_model = if on_agy {
            step_s.model.clone()
        } else {
            String::new()
        };
        let skip_why =
            self.gate_skip_why(label, step, &agy_model, &chain.quota, &mut chain.skip_told);
        let step_review = chain
            .base_review
            .as_ref()
            .map(|base| Chain::step_level(&step, base, &chain.rev_src()));
        StepMeta {
            step,
            step_s,
            on_agy,
            agy_model,
            skip_why,
            step_review,
        }
    }

    fn write_before(
        &self,
        chain: &WalkChain,
        run: &Run,
        meta: &StepMeta,
        env: &WalkEnv,
        answer: &str,
    ) {
        SessionFiles::before(&BeforeCtx {
            state: self.state,
            config: self.config,
            stage: env.stage,
            folder: env.folder,
            lane: env.lane,
            pauses: env.pauses,
            costs: env.costs,
            item: &env.item,
            answer,
            step: meta.step,
            step_s: &meta.step_s,
            agy_model: &meta.agy_model,
            out_till: run.out_till,
            step_review: meta.step_review.as_ref(),
            listed: &chain.listed,
            skip_why: &meta.skip_why,
            base_flows: env.base_flows,
        });
    }

    fn run_start(
        &self,
        run: &mut Run,
        chain: &WalkChain,
        meta: &StepMeta,
        env: &WalkEnv,
        answer: &str,
        opts: &mut Opts,
    ) -> RunOutcome {
        run.start(
            &StartCtx {
                clock: self.clock,
                state: self.state,
                config: self.config,
                sources: self.sources,
                sessions: self.sessions,
                prompt_tpl: env.prompt_tpl,
                listed: &chain.listed,
                label: env.label,
                lane: env.lane,
                step: meta.step,
                step_s: &meta.step_s,
                agy_model: &meta.agy_model,
                answer,
            },
            opts,
        )
    }

    fn classify_end(
        &self,
        meta: &StepMeta,
        run: &Run,
        outcome: &RunOutcome,
        env: &WalkEnv,
        output: &TurnOutput,
        done: &mut dyn FnMut() -> bool,
    ) -> Ended {
        Ended::classify(
            &ClassifyCtx {
                state: self.state,
                sessions: self.sessions,
                step: meta.step,
                step_s: &meta.step_s,
                label: env.label,
                item: &env.item,
                on_agy: meta.on_agy,
                task_given: outcome.task_given,
                signed_in: outcome.signed_in,
                cuts: run.cuts,
                sid_text: &outcome.sid_text,
                text: output.text,
                err: output.err,
            },
            done,
        )
    }

    fn finish_end(
        &self,
        meta: &StepMeta,
        run: &Run,
        outcome: &RunOutcome,
        env: &WalkEnv,
        finished: FinishedTurn,
    ) -> End {
        SessionFiles::finish(&FinishCtx {
            state: self.state,
            sessions: self.sessions,
            label: env.label,
            stage: env.stage,
            answer: &finished.answer,
            step: meta.step,
            step_s: &meta.step_s,
            agy_model: &meta.agy_model,
            base_flows: env.base_flows,
            on_agy: meta.on_agy,
            in_cloud: outcome.in_cloud,
            ram: outcome.ram,
            sids: &run.sids,
            result: &finished.result,
        });
        Ended::into_end(EndCtx {
            clock: self.clock,
            state: self.state,
            answer: finished.answer,
            step_model: &meta.step_s.model,
            result: finished.result,
            in_cloud: outcome.in_cloud,
            last_sid: run.last_sid.clone(),
        })
    }

    fn init_chain(
        &self,
        label: &str,
        stage: &str,
        opts: &Opts,
        base: &Settings,
    ) -> Result<WalkChain, End> {
        let has_review = label == "build" && Self::reviewed(&opts.size, opts.multi_part);
        let base_review = has_review.then(|| self.config.settings("review", &opts.size));
        let listed = self.sessions.agy_catalog();
        let stage_order = self.sources.order(stage);
        let (order, pinned, pick, masters) = (
            stage_order.steps,
            stage_order.pinned,
            self.sources.pick(stage),
            self.sources.masters(),
        );
        let mut chain = WalkChain {
            order,
            cells: vec![],
            rev_cells: vec![],
            size: opts.size.clone(),
            listed,
            base_set: base.clone(),
            base_review,
            keys: Keys::ALL,
            masters,
            steps: vec![],
            walk: Walk {
                urgent: false,
                job_waits: label != "doctor" && JOBS.iter().any(|(key, ..)| *key == label),
                pick,
                pinned,
            },
            tried: vec![],
            quota: QuotaPick::new(0),
            told: None,
            skip_told: false,
            start_at: 0,
            picked: None,
            agy_retried: false,
            deaf_tries: 0,
            unread: None,
        };
        self.say_unread(&mut chain, label, stage_order.unread);
        self.add_cells(&mut chain, stage);
        if masters.any_agy() {
            for step in Chain::api_agy(&chain.src(), masters) {
                let held = self.sources.agy_key(&step);
                match step {
                    Step::Agy(Pool::Gemini, _) => chain.keys.gemini = held,
                    _ => chain.keys.claude = held,
                }
                if !chain.keys.holds(&step) {
                    self.state.say(&format!(
                        "  {label} session: {} has no key in the keychain, so it is skipped",
                        step.label()
                    ));
                }
            }
            for (skipped, model) in Chain::skipped_unlisted(&chain.src(), masters, base) {
                self.state.say(&format!(
                    "  {label} session: {} dropped, {model} is not in agy's model list",
                    skipped.label()
                ));
            }
        }
        chain.steps = Chain::of(&chain.src(), pick, masters, base);
        if chain.steps.is_empty() && !chain.walk.waits(masters) {
            self.state
                .say(&format!("  {label} session: no step left to run"));
            return Err(End {
                result: format!("FAILED {label} · no step left to run"),
                limit_wait: LimitWait::none(),
                ..End::default()
            });
        }
        chain.tried = vec![false; chain.steps.len()];
        chain.quota = QuotaPick::new(chain.steps.len());
        Ok(chain)
    }

    fn pick_step(
        &self,
        chain: &mut WalkChain,
        env: &WalkEnv,
        opts: &Opts,
        held: &str,
        last_answer: &str,
        over: &mut dyn FnMut() -> bool,
    ) -> Result<usize, End> {
        let (label, stage) = (env.label, env.stage);
        loop {
            let ready = Waits::ready(
                self.clock,
                self.state,
                self.config,
                &Wait {
                    file: &opts.ends,
                    held,
                    item: &opts.item,
                    wait_only: true,
                },
                over,
            );
            if ready == Ready::HolderGoesOn {
                return Err(End::waits_for_source());
            }
            if ready == Ready::Ended {
                let why = if !opts.item.is_empty() && self.state.item_parked(&opts.item) {
                    "not started again, its item was parked"
                } else if over() {
                    "not started, its item ended while it waited"
                } else {
                    "not started again, the runner's STOP came while it waited"
                };
                self.state.say(&format!("  {label} session: {why}"));
                return Err(End::stopped(last_answer.to_string()));
            }
            chain.walk.urgent = self.config.urgent(&opts.item);
            let at = match chain.picked.take() {
                Some(idx) => idx,
                None => self
                    .next_ready_from(
                        chain.start_at,
                        &chain.steps,
                        &chain.tried,
                        chain.walk,
                        chain.masters,
                        &mut chain.quota,
                    )
                    .unwrap_or(chain.steps.len()),
            };
            if at < chain.steps.len() {
                standing::update_current(standing::Standing::clear_wait);
                if chain.quota.sub_passed_for_week && chain.steps.get(at) == Some(&Step::Api) {
                    self.state
                        .say("  the Claude week is full: the session goes on to the API credit");
                }
                if chain.told.take().is_some() {
                    self.state.say(&format!("  {label} session: {ROOM_AGAIN}"));
                }
                chain.start_at = at;
                return Ok(at);
            }
            if self.look_again(chain, label, stage) {
                chain.steps = self.rechain(chain);
                chain.quota.fresh_walk();
                chain.picked = None;
                chain.start_at = 0;
                chain.tried = vec![false; chain.steps.len()];
                continue;
            }
            if !self.no_source_yet(&chain.steps, chain.walk, chain.masters, &chain.quota) {
                self.state
                    .say(&format!("  {label} session: no step ready to run"));
                return Err(End {
                    result: format!("FAILED {label} · no step ready to run"),
                    limit_wait: LimitWait::none(),
                    ..End::default()
                });
            }
            if over() {
                self.state.say(&format!(
                    "  {label} session: not started: no model source has room"
                ));
                return Err(End::stopped(last_answer.to_string()));
            }
            self.wait_for_source(chain, label, stage, held, opts.no_source_wait)?;
        }
    }

    fn wait_for_source(
        &self,
        chain: &mut WalkChain,
        label: &str,
        stage: &str,
        held: &str,
        no_source_wait: bool,
    ) -> Result<(), End> {
        let job_week_only = chain.walk.job_waits
            && self.sources.week_full()
            && !chain
                .steps
                .iter()
                .any(|s| *s != Step::Subscription && self.sources.ready(s));
        if !held.is_empty() || no_source_wait {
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
            return Err(End::waits_for_source());
        }
        if chain.told.is_none() {
            if let Some(until) = self.subscription_rest(chain) {
                self.state
                    .say(&self.rest_wait_line(label, &chain.steps, until));
            } else if chain.walk.waits(chain.masters) {
                let line = self.held_wait_line(
                    label,
                    chain.walk.pick,
                    chain.walk.pinned,
                    chain.masters,
                    &chain.steps,
                );
                self.state.say(&line);
            } else if job_week_only {
                self.state.say(&format!(
                    "  {label} session: the Claude week is at 100 %: it waits for the reset"
                ));
            } else {
                let back = self.refill(&chain.steps);
                let full = self.sources.week_full();
                self.sources
                    .waits_for_room(label, back, full, &chain.quota.why);
            }
            chain.told = Some(SessionSpan::room_wait(label));
        }
        let (wait_why, wait_until) = if job_week_only {
            (WaitWhy::WeekFull, None)
        } else if let Some((why, until)) = chain.quota.last_wait {
            (WaitWhy::from_source_pick(why), until)
        } else {
            (WaitWhy::Room, None)
        };
        standing::update_current(|s, now| s.set_wait(wait_why, wait_until, now));
        self.clock.sleep(ROOM_LOOK);
        if chain.walk.waits(chain.masters) {
            self.look_again(chain, label, stage);
            chain.steps = self.rechain(chain);
        }
        chain.quota.fresh_walk();
        chain.picked = None;
        chain.start_at = 0;
        chain.tried = vec![false; chain.steps.len()];
        Ok(())
    }

    fn look_again(&self, chain: &mut WalkChain, label: &str, stage: &str) -> bool {
        let masters = self.sources.masters();
        let order = self.sources.order(stage);
        let pick = self.sources.pick(stage);
        self.say_unread(chain, label, order.unread);
        let changed = masters != chain.masters
            || order.pinned != chain.walk.pinned
            || order.steps != chain.order
            || pick != chain.walk.pick;
        chain.masters = masters;
        chain.walk.pinned = order.pinned;
        chain.order = order.steps;
        chain.walk.pick = pick;
        if changed {
            self.add_cells(chain, stage);
        }
        changed
    }

    fn say_unread(&self, chain: &mut WalkChain, label: &str, unread: Option<String>) {
        if unread == chain.unread {
            return;
        }
        if let Some(why) = &unread {
            self.state.say(&format!(
                "  {label} session: {why}: the default order is used"
            ));
        }
        chain.unread = unread;
    }

    fn add_cells(&self, chain: &mut WalkChain, stage: &str) {
        let steps: Vec<Step> = chain
            .order
            .iter()
            .copied()
            .chain(chain.walk.pinned)
            .collect();
        for step in steps {
            self.add_cell(&mut chain.cells, step, stage, &chain.size);
            if chain.base_review.is_some() {
                self.add_cell(&mut chain.rev_cells, step, "review", &chain.size);
            }
        }
    }

    fn add_cell(&self, cells: &mut Vec<(Step, Settings)>, step: Step, stage: &str, size: &str) {
        if cells.iter().all(|(own, _)| *own != step) {
            cells.extend(
                self.sources
                    .settings_of(&step, stage, size)
                    .map(|cell| (step, cell)),
            );
        }
    }

    fn advance(
        &self,
        ended: Ended,
        chain: &mut WalkChain,
        run: &mut Run,
        turn: &StepTurn,
    ) -> Result<Option<String>, End> {
        match ended {
            Ended::Result(result) => {
                if turn.step.is_agy() || !Self::result_of(turn.text).is_empty() {
                    self.sources.answered(&turn.step);
                }
                Ok(Some(result))
            }
            Ended::Parked => {
                self.state.say(&format!(
                    "  {} session: stopped, its item was parked",
                    turn.label
                ));
                Err(End::stopped(turn.answer.to_string()))
            }
            Ended::CreditGone => Ok(self.advance_credit(chain, run, turn)),
            Ended::SubLimited => {
                chain.tried[turn.at] = true;
                if let Some(next_at) = self.next_ready_from(
                    0,
                    &chain.steps,
                    &chain.tried,
                    chain.walk,
                    chain.masters,
                    &mut chain.quota,
                ) {
                    chain.picked = Some(next_at);
                    self.state.say(&format!(
                        "  {} session: the Claude week's limit is reached: it goes on at once {}",
                        turn.label,
                        Self::where_next(chain.steps[next_at])
                    ));
                    run.resume_after_cut(&turn.outcome.sid_text, &turn.outcome.own_sid);
                    return Ok(None);
                }
                if let Some(on) = GoesOn::of(self.state, turn.text, turn.err, false)
                    .filter(|_| run.cuts < MOST_CUTS && !turn.outcome.sid_text.is_empty())
                {
                    self.advance_goes_on(chain, run, on, turn.label, turn.at, turn.outcome);
                    return Ok(None);
                }
                Ok(Some(String::new()))
            }
            Ended::FableLimited => {
                self.state.say(&format!(
                    "  {} session: Fable's limit is reached; it runs again after the reset",
                    turn.label
                ));
                Ok(Some(String::new()))
            }
            Ended::ClaudeRefused if turn.step == Step::Subscription => {
                Ok(self.advance_claude_refused(chain, run, turn))
            }
            Ended::ClaudeRefused => {
                Waits::login_failed(self.clock, self.state);
                Ok(Some(String::new()))
            }
            Ended::GoesOn(on) => {
                self.advance_goes_on(chain, run, on, turn.label, turn.at, turn.outcome);
                Ok(None)
            }
            Ended::GoesOnSame(on) => {
                self.advance_goes_on_same(chain, run, &on, turn.label, turn.at);
                Ok(None)
            }
            Ended::AgyDeaf => Ok(self.advance_agy_deaf(chain, run, turn)),
            Ended::AgyPartway => Ok(self.advance_agy_partway(chain, run, turn)),
            Ended::Done => Ok(Some(String::new())),
        }
    }

    fn advance_credit(
        &self,
        chain: &mut WalkChain,
        run: &mut Run,
        turn: &StepTurn,
    ) -> Option<String> {
        chain.tried[turn.at] = true;
        let next_at = self.next_ready_from(
            0,
            &chain.steps,
            &chain.tried,
            chain.walk,
            chain.masters,
            &mut chain.quota,
        );
        let live = self.sources.masters();
        if next_at.is_none()
            && (chain.walk.waits(live)
                || self.no_source_yet(&chain.steps, chain.walk, live, &chain.quota))
        {
            self.sessions.credit_used_up("on a source once it opens");
            self.state.say(&format!(
                "  {} session: the API credit ran out: it waits for a source with room",
                turn.label
            ));
            run.resume_after_cut(&turn.outcome.sid_text, &turn.outcome.own_sid);
            chain.picked = Some(chain.steps.len());
            return None;
        }
        let Some(next_at) = next_at else {
            self.sessions.credit_used_up("nowhere (no step left)");
            self.state.say(&format!(
                "  {} session: the API credit ran out: no step left to run",
                turn.label
            ));
            return Some(String::new());
        };
        chain.picked = Some(next_at);
        let next = Self::where_next(chain.steps[next_at]);
        self.sessions.credit_used_up(&next);
        self.state.say(&format!(
            "  {} session: the API credit ran out: it goes on at once {next}",
            turn.label
        ));
        run.resume_after_cut(&turn.outcome.sid_text, &turn.outcome.own_sid);
        None
    }

    fn advance_claude_refused(
        &self,
        chain: &mut WalkChain,
        run: &mut Run,
        turn: &StepTurn,
    ) -> Option<String> {
        self.sources.refused(
            &turn.step,
            &Ends::refusal_line(turn.text, turn.err),
            self.clock.now().as_second() + KeyRest::CLAUDE_REST,
        );
        chain.tried[turn.at] = true;
        let next_at = self.next_ready_from(
            0,
            &chain.steps,
            &chain.tried,
            chain.walk,
            chain.masters,
            &mut chain.quota,
        );
        if let Some(next_at) = next_at {
            self.state.say(&format!(
                "  {} session: Claude refused it for the plan or the sign-in: it goes on at once {}",
                turn.label,
                Self::goes(chain.steps[next_at])
            ));
        } else if !self.no_source_yet(
            &chain.steps,
            chain.walk,
            self.sources.masters(),
            &chain.quota,
        ) {
            return Some(String::new());
        }
        chain.picked = Some(next_at.unwrap_or(chain.steps.len()));
        run.resume_after_cut(&turn.outcome.sid_text, &turn.outcome.own_sid);
        None
    }

    fn advance_goes_on(
        &self,
        chain: &mut WalkChain,
        run: &mut Run,
        on: GoesOn,
        label: &str,
        at: usize,
        outcome: &RunOutcome,
    ) {
        let said = on.said;
        let wait = on.wait;
        let on_agy = matches!(chain.steps[at], Step::Agy(..));
        run.continue_on(
            on,
            outcome.own_sid.clone(),
            on_agy,
            outcome.guard_dir.clone(),
        );
        self.state.say(&format!(
            "  {label} session {said}: it goes on in the same session when it is green"
        ));
        if wait > 0 {
            self.clock.sleep(wait);
        }
        chain.picked = None;
        chain.start_at = at;
    }

    fn advance_goes_on_same(
        &self,
        chain: &mut WalkChain,
        run: &mut Run,
        on: &GoesOn,
        label: &str,
        at: usize,
    ) {
        let said = on.said;
        let wait = on.wait;
        run.cuts += 1;
        self.state.say(&format!(
            "  {label} session {said}: it goes on in the same session when it is green"
        ));
        if wait > 0 {
            self.clock.sleep(wait);
        }
        chain.picked = None;
        chain.start_at = at;
    }

    fn advance_agy_deaf(
        &self,
        chain: &mut WalkChain,
        run: &mut Run,
        turn: &StepTurn,
    ) -> Option<String> {
        if chain.deaf_tries < MOST_DEAF_RETRIES {
            chain.deaf_tries += 1;
            self.state.say(&format!(
                "  {} session: its hooks were not loaded: it is started again ({} of {MOST_DEAF_RETRIES})",
                turn.label, chain.deaf_tries
            ));
            chain.picked = Some(turn.at);
            return None;
        }
        chain.deaf_tries = 0;
        run.out_till = Agy::deaf_until(self.clock.now());
        self.sources
            .refused(&turn.step, "its hooks were not loaded", run.out_till);
        chain.tried[turn.at] = true;
        let Some(next_at) = self.next_ready_from(
            0,
            &chain.steps,
            &chain.tried,
            chain.walk,
            chain.masters,
            &mut chain.quota,
        ) else {
            if self.no_source_yet(
                &chain.steps,
                chain.walk,
                self.sources.masters(),
                &chain.quota,
            ) {
                chain.picked = Some(chain.steps.len());
                return None;
            }
            self.state.say(&format!(
                "  {} session: its hooks were not loaded: no step left to run",
                turn.label
            ));
            return Some(String::new());
        };
        chain.picked = Some(next_at);
        self.state.say(&format!(
            "  {} session: its hooks were not loaded: it goes on at once {}",
            turn.label,
            Self::goes(chain.steps[next_at])
        ));
        None
    }

    fn advance_agy_partway(
        &self,
        chain: &mut WalkChain,
        run: &mut Run,
        turn: &StepTurn,
    ) -> Option<String> {
        if !turn.outcome.signed_in {
            let refused = Agy::refused(turn.err);
            let misses = if refused {
                0
            } else {
                self.sources.agy_missed(&turn.step)
            };
            if refused || misses >= 2 {
                let line = Some(Agy::refusal_line(turn.err))
                    .filter(|line| !line.is_empty())
                    .unwrap_or_else(|| "two sessions in a row ended with no result".to_string());
                run.out_till = Agy::refusal_until(&line, self.clock.now());
                if turn.step.is_agy_signin() {
                    chain.quota.last = self.sources.read_quota(true);
                    chain.quota.checked = true;
                    chain.quota.rested[turn.at] = true;
                }
                if let Some(until) = chain
                    .quota
                    .last
                    .as_ref()
                    .and_then(|q| PoolQuota::step_refill_at(q, turn.step, self.clock.now()))
                {
                    run.out_till = run.out_till.max(until);
                    self.sources.agy_exhausted(&turn.step, run.out_till);
                } else {
                    self.sources.refused(&turn.step, &line, run.out_till);
                }
            } else if !chain.agy_retried {
                if let Some(err) = Agy::server_error(turn.err) {
                    chain.agy_retried = true;
                    self.state.say(&err.log_line(turn.label));
                    run.afresh(turn.prompt_tpl);
                    chain.picked = Some(turn.at);
                    return None;
                }
            }
        }
        chain.tried[turn.at] = true;
        let Some(next_at) = self.next_ready_from(
            0,
            &chain.steps,
            &chain.tried,
            chain.walk,
            chain.masters,
            &mut chain.quota,
        ) else {
            if self.no_source_yet(
                &chain.steps,
                chain.walk,
                self.sources.masters(),
                &chain.quota,
            ) {
                run.afresh(turn.prompt_tpl);
                chain.picked = Some(chain.steps.len());
                return None;
            }
            self.state.say(&format!(
                "  {} session: Antigravity stopped partway: no step left to run",
                turn.label
            ));
            return Some(String::new());
        };
        chain.picked = Some(next_at);
        self.state.say(&format!(
            "  {} session: Antigravity stopped partway: it goes on at once {}",
            turn.label,
            Self::goes(chain.steps[next_at])
        ));
        run.afresh(turn.prompt_tpl);
        None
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

    pub(crate) fn sure_of_with(
        sessions: &dyn Sessions,
        state: &dyn SessionState,
        result: &str,
        label: &str,
    ) -> String {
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
        let real = sessions.commit_of(sha);
        if real == sha {
            return result.to_string();
        }
        if real.is_empty() {
            return format!("FAILED {label} · the READY sha {sha} is not a commit");
        }
        let is_prefix = real
            .get(..sha.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(sha));
        if !is_prefix {
            state.say(&format!(
                "  {label} session: the READY sha {sha} is not a commit, its folder's HEAD {real} starts the same: used"
            ));
        }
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
                let rest = &mut key_rests[SourceState::step_index(step)];
                match step {
                    Step::Api => credit_used_up_at = Some(now_sec),
                    Step::Agy(..) => *rest = Some(now_sec + 1),
                    Step::Subscription => {
                        *rest = self.sources.opens_at(&[step]);
                        if rest.is_none() {
                            masters = masters.with(step, false);
                        }
                    }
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

    fn next_ready_from(
        &self,
        start_at: usize,
        steps: &[Step],
        tried: &[bool],
        walk: Walk,
        masters: masters::Masters,
        quota: &mut QuotaPick,
    ) -> Option<usize> {
        quota.fresh_walk();
        let mut effective_tried = tried.to_vec();
        for slot in effective_tried.iter_mut().take(start_at) {
            *slot = true;
        }
        let state = self.source_state(steps, walk, masters, None, self.clock.now());
        let pick = SourcePick::new(state);
        let mut room_why = String::new();
        let decision = pick.decide_with(
            &effective_tried,
            |idx, step| {
                if step.is_agy_signin() {
                    self.pool_open(step, idx, quota)
                } else {
                    self.sources.ready(&step)
                }
            },
            |pools| {
                let span = SessionSpan::start_step("room");
                let room = span.in_scope(|| self.sources.room_on(pools));
                span.record("picked", room.step.map_or("none", |step| step.label()));
                room_why = room.why;
                room.step
            },
        );
        Self::record_decision(steps, &effective_tried, &decision, room_why, quota)
    }

    fn record_decision(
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
            Pick::Picked { step, .. } => {
                quota.last_wait = None;
                steps
                    .iter()
                    .enumerate()
                    .position(|(i, s)| !tried.get(i).copied().unwrap_or(false) && *s == step)
            }
            Pick::Waits { why, until, .. } => {
                quota.last_wait = Some((why, until));
                None
            }
        }
    }

    fn pool_open(&self, step: Step, idx: usize, quota: &mut QuotaPick) -> bool {
        if !self.sources.ready(&step) {
            quota.rested[idx] = true;
            return false;
        }
        if !quota.checked || quota.rested[idx] {
            quota.last =
                SessionSpan::start_step("quota").in_scope(|| self.sources.read_quota(false));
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

    fn rechain(&self, chain: &mut WalkChain) -> Vec<Step> {
        if chain.masters.any_agy() {
            for step in Chain::api_agy(&chain.src(), chain.masters) {
                let has_key = self.sources.agy_key(&step);
                match step {
                    Step::Agy(Pool::Gemini, _) => chain.keys.gemini = has_key,
                    _ => chain.keys.claude = has_key,
                }
            }
        }
        let steps = Chain::of(
            &chain.src(),
            chain.walk.pick,
            chain.masters,
            &chain.base_set,
        );
        chain.quota.rested = vec![false; steps.len()];
        chain.quota.checked = false;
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
        let one_opens = walk.waits(masters) || pick.subscription_rest().is_some();
        (one_opens && !steps.iter().any(|s| pick.step_ready(*s)))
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

    fn subscription_rest(&self, chain: &WalkChain) -> Option<i64> {
        let now = self.clock.now();
        let state = self.source_state(&chain.steps, chain.walk, chain.masters, None, now);
        SourcePick::new(state).subscription_rest()
    }

    fn rest_wait_line(&self, label: &str, steps: &[Step], until: i64) -> String {
        let when = When::back(until, self.clock.now(), &TimeZone::system(), "").unwrap_or_default();
        let others = if steps.iter().any(|step| *step != Step::Subscription) {
            " and no other source can run"
        } else {
            ""
        };
        format!("  {label} session: Claude subscription rests until {when}{others}: it waits")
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
        self.sources.opens_at(steps)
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
