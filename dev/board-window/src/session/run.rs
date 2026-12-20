use super::agy::Agy;
use super::clock::Clock;
use super::cloud::{Cloud, CloudEnd, BLOCKER};
use super::config::SessionConfig;
use super::end::ResumeSid;
use super::goeson::GoesOn;
use super::prompt::{InitialPrompt, Prompt};
use super::sessions::Sessions;
use super::sources::SessionSources;
use super::state::SessionState;
use super::{End, Opts, Session, Settings};
use crate::reader::agy::AgyCatalog;
use crate::reader::sources::Step;
use prw_core::cli::Cli;

pub struct StartCtx<'a> {
    pub clock: &'a dyn Clock,
    pub state: &'a dyn SessionState,
    pub config: &'a dyn SessionConfig,
    pub sources: &'a dyn SessionSources,
    pub sessions: &'a dyn Sessions,
    pub prompt_tpl: &'a Prompt,
    pub listed: &'a AgyCatalog,
    pub label: &'a str,
    pub lane: &'a str,
    pub step: Step,
    pub step_s: &'a Settings,
    pub agy_model: &'a str,
    pub answer: &'a str,
}

pub struct RunOutcome {
    pub in_cloud: bool,
    pub ram: u64,
    pub signed_in: bool,
    pub task_given: bool,
    pub sid_text: String,
    pub own_sid: String,
    pub guard_dir: String,
    pub cloud_stopped: Option<End>,
}

pub struct Run {
    pub prompt: String,
    pub sid: String,
    pub sid_agy: bool,
    pub sid_dir: String,
    pub last_sid: Option<ResumeSid>,
    pub sids: Vec<String>,
    pub cuts: u32,
    pub out_till: i64,
}

impl Run {
    pub fn new(prompt_tpl: &Prompt) -> Self {
        let InitialPrompt {
            prompt,
            sid,
            sid_agy,
            sid_dir,
        } = prompt_tpl.initial();
        Self {
            prompt,
            sid,
            sid_agy,
            sid_dir,
            last_sid: None,
            sids: vec![],
            cuts: 0,
            out_till: 0,
        }
    }

    pub fn afresh(&mut self, prompt_tpl: &Prompt) {
        self.prompt = prompt_tpl.afresh();
        self.sid.clear();
        self.sid_dir.clear();
        self.last_sid = None;
        self.sid_agy = false;
        self.cuts = 0;
    }

    pub fn resume_after_cut(&mut self, sid_text: &str, own_sid: &str) {
        if !sid_text.is_empty() {
            self.prompt = Prompt::cut_off(false);
            self.sid = own_sid.to_string();
        }
        self.sid_agy = false;
    }

    pub fn continue_on(&mut self, on: GoesOn, own_sid: String, on_agy: bool, guard_dir: String) {
        self.sid = own_sid;
        self.sid_agy = on_agy;
        self.sid_dir = guard_dir;
        self.cuts += 1;
        self.prompt = on.prompt;
    }

    pub fn start(&mut self, ctx: &StartCtx, opts: &mut Opts) -> RunOutcome {
        crate::standing::update_current(crate::standing::Standing::clear_wait);
        let on_agy = matches!(ctx.step, Step::Agy(..));
        let mut ram = 0;
        let in_cloud = if ctx.step == Step::Subscription && ctx.label == "build" {
            match Self::in_the_cloud(ctx, opts, &mut ram) {
                Ok(ran) => ran,
                Err(end) => {
                    return RunOutcome {
                        in_cloud: false,
                        ram,
                        signed_in: false,
                        task_given: true,
                        sid_text: String::new(),
                        own_sid: String::new(),
                        guard_dir: String::new(),
                        cloud_stopped: Some(end),
                    };
                }
            }
        } else {
            false
        };
        let mut guard_dir = String::new();
        let mut task_given = true;
        if on_agy {
            if ctx.sources.agy_key(&ctx.step) {
                let told = ctx.prompt_tpl.for_agy(&self.prompt, self.sid.is_empty());
                guard_dir = ctx.sessions.agy_guard_dir(ctx.answer, &self.sid_dir, &told);
                ram = ctx.sessions.claude(
                    ctx.answer,
                    ctx.label,
                    &Agy::args(
                        &self.sid,
                        ctx.agy_model,
                        ctx.step_s,
                        ctx.listed,
                        &ctx.step,
                        &guard_dir,
                    ),
                    Agy::bin(&ctx.step),
                );
                task_given = ctx.sessions.agy_task_given(&guard_dir);
                ctx.sessions.agy_guard_drop(&guard_dir);
            } else {
                ctx.state.say(&format!(
                    "  {}: no key read from the keychain, agy not started",
                    ctx.step.label()
                ));
            }
        } else if !in_cloud {
            let (guard, mcp) = (ctx.config.guard(), ctx.config.mcp());
            let claude_prompt = ctx.prompt_tpl.for_claude(&self.prompt, self.sid.is_empty());
            ram = ctx.sessions.claude(
                ctx.answer,
                ctx.label,
                &Session::claude_args(
                    &claude_prompt,
                    &self.sid,
                    ctx.step_s,
                    &guard,
                    &Session::name(ctx.lane, ctx.label),
                    &mcp,
                    ctx.label,
                ),
                if ctx.step == Step::Api {
                    "api"
                } else {
                    Cli::Claude.word()
                },
            );
        }
        let signed_in = Agy::on_key(&ctx.step) && ctx.sessions.agy_signed_in(ctx.answer, ctx.step);
        let sid_text = ctx.state.read(&format!("{}.sid", ctx.answer));
        let own_sid = sid_text.split('\n').next().unwrap_or("").to_string();
        if !own_sid.is_empty() && !in_cloud && (!on_agy || task_given) {
            self.last_sid = Some(ResumeSid {
                sid: own_sid.clone(),
                agy: on_agy,
                guard_dir: guard_dir.clone(),
            });
        }
        if !own_sid.is_empty() && !on_agy && !self.sids.contains(&own_sid) {
            self.sids.push(own_sid.clone());
        }
        RunOutcome {
            in_cloud,
            ram,
            signed_in,
            task_given,
            sid_text,
            own_sid,
            guard_dir,
            cloud_stopped: None,
        }
    }

    fn in_the_cloud(ctx: &StartCtx, opts: &mut Opts, ram: &mut u64) -> Result<bool, End> {
        let Some(cloud) = opts.cloud.take() else {
            return Ok(false);
        };
        let item = opts.item.as_str();
        let (end, peak) = Cloud::run(
            ctx.clock,
            ctx.state,
            ctx.config,
            ctx.sessions,
            &cloud,
            (ctx.answer, &opts.ends, item),
        );
        *ram = peak;
        match end {
            CloudEnd::Built(sha) => ctx
                .state
                .write(ctx.answer, &format!("READY {sha} {item}\n")),
            CloudEnd::Failed(why) if Cloud::names_macos(&why) => {
                ctx.state.say(&format!(
                    "  build session: the cloud build needs macOS ({why}): it builds on this machine"
                ));
                return Ok(false);
            }
            CloudEnd::Failed(why) => ctx
                .state
                .write(ctx.answer, &format!("FAILED {item} · {why}\n")),
            CloudEnd::NeedsApp => {
                ctx.state.say(&format!(
                    "  build session: no cloud session started: {BLOCKER}"
                ));
                ctx.sessions.cloud_blocked(BLOCKER);
                return Ok(false);
            }
            CloudEnd::Blocked(why) => {
                ctx.state
                    .say(&format!("  build session: no cloud session started: {why}"));
                return Ok(false);
            }
            CloudEnd::Silent => return Ok(false),
            CloudEnd::Stopped => return Err(End::stopped(ctx.answer.to_string())),
        }
        Ok(true)
    }
}
