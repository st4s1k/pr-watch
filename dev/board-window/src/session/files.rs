use super::agy::Agy;
use super::config::SessionConfig;
use super::rampeak::RamPeak;
use super::sessions::Sessions;
use super::sourcefile::SourceFile;
use super::span::SessionSpan;
use super::state::SessionState;
use super::{Opts, Settings};
use crate::reader::agy::AgyCatalog;
use crate::reader::cloudcompare::Compare;
use crate::reader::sources::Step;

pub struct BeforeCtx<'a> {
    pub state: &'a dyn SessionState,
    pub config: &'a dyn SessionConfig,
    pub stage: &'a str,
    pub folder: &'a str,
    pub lane: &'a str,
    pub pauses: &'a str,
    pub costs: &'a str,
    pub item: &'a str,
    pub answer: &'a str,
    pub step: Step,
    pub step_s: &'a Settings,
    pub agy_model: &'a str,
    pub out_till: i64,
    pub step_review: Option<&'a Settings>,
    pub listed: &'a AgyCatalog,
    pub skip_why: &'a str,
    pub base_flows: &'a str,
}

pub struct FinishCtx<'a> {
    pub state: &'a dyn SessionState,
    pub sessions: &'a dyn Sessions,
    pub label: &'a str,
    pub stage: &'a str,
    pub answer: &'a str,
    pub step: Step,
    pub step_s: &'a Settings,
    pub agy_model: &'a str,
    pub base_flows: &'a str,
    pub on_agy: bool,
    pub in_cloud: bool,
    pub ram: u64,
    pub sids: &'a [String],
    pub result: &'a str,
}

pub struct SessionFiles;

impl SessionFiles {
    pub fn costs_of(opts: &Opts) -> String {
        if opts.plans.is_empty() && opts.before.is_empty() {
            String::new()
        } else {
            format!("{}\n{}\n", opts.plans.join(" "), opts.before.join(" "))
        }
    }

    pub fn ran_of(model: &str, effort: &str, flows: &str, on_agy: bool) -> String {
        let mut parts = vec![
            Settings::shown(model).to_string(),
            Settings::shown(effort).to_string(),
        ];
        if !on_agy {
            parts.push(format!(
                "workflows {}",
                if flows.is_empty() { "off" } else { flows }
            ));
        }
        parts.join(" · ")
    }

    pub fn before(ctx: &BeforeCtx) {
        let on_agy = matches!(ctx.step, Step::Agy(..));
        let how = format!(
            "{} · {}",
            ctx.stage,
            Self::ran_of(
                &ctx.step_s.model,
                &ctx.step_s.effort,
                ctx.base_flows,
                on_agy
            )
        );
        ctx.state.write(
            &format!("{}.how", ctx.answer),
            &format!(
                "{how}\n{}\n{}\n{}",
                if ctx.lane.is_empty() {
                    "runner"
                } else {
                    ctx.lane
                },
                ctx.pauses,
                ctx.costs
            ),
        );
        ctx.config.started(ctx.answer);
        ctx.state.write(
            &format!("{}.source", ctx.answer),
            &SourceFile::of(
                ctx.step,
                ctx.step_s,
                ctx.agy_model,
                ctx.out_till,
                ctx.step_review,
                ctx.listed,
                ctx.skip_why,
            ),
        );
        if !ctx.item.is_empty() {
            ctx.state.write(
                &format!("{}.item", ctx.answer),
                &format!("{}\n{}\n", ctx.folder, ctx.item),
            );
            ctx.state
                .item_session(ctx.folder, ctx.item, ctx.answer, ctx.step);
        }
    }

    pub fn finish(ctx: &FinishCtx) {
        let used = if ctx.on_agy {
            Agy::tokens_line(
                ctx.state
                    .read(&format!("{}.tokens", ctx.answer))
                    .trim()
                    .parse()
                    .unwrap_or(0),
            )
        } else if ctx.in_cloud {
            Compare::about(Compare::estimate(
                &ctx.state.log(),
                &Self::ran_of(&ctx.step_s.model, &ctx.step_s.effort, ctx.base_flows, false),
            ))
        } else {
            ctx.sessions.usage(ctx.sids)
        };
        let shown = match &ctx.step {
            Step::Agy(..) => Self::ran_of(ctx.agy_model, &ctx.step_s.effort, ctx.base_flows, true),
            _ if ctx.in_cloud => format!(
                "Cloud · {}",
                Self::ran_of(&ctx.step_s.model, &ctx.step_s.effort, ctx.base_flows, false)
            ),
            _ => Self::ran_of(&ctx.step_s.model, &ctx.step_s.effort, ctx.base_flows, false),
        };
        let said = if ctx.result.is_empty() {
            format!("no result line (see {})", ctx.answer)
        } else {
            ctx.result.to_string()
        };
        SessionSpan::ran(
            ctx.answer,
            ctx.step,
            (
                if ctx.on_agy {
                    ctx.agy_model
                } else {
                    &ctx.step_s.model
                },
                &ctx.step_s.effort,
            ),
            ctx.ram,
        );
        let ram = RamPeak::words(ctx.ram);
        ctx.state.say(&format!(
            "  {} session: {said} · {used} · {}{ram}",
            ctx.label,
            if ctx.stage == ctx.label {
                shown
            } else {
                format!("{} · {shown}", ctx.stage)
            }
        ));
    }
}
