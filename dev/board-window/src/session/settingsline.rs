// `prw-dev run settings [lane] [--stage plan|build|review][--size S|M|L|XL] | --job <key> | [lane|--job <key>] --source` (it was
// runner/ts/settingsline.ts and tools/settings.mjs): the session settings the dev board set for a runner's or a job's sessions
// (state/sessions.json, written by the board's Settings table; the maintainer, 2026-10-06: "it's the model and effort for the
// spawned sessions for build test and so on"): "<model> <effort> <workflows>", read as each session starts (a session already
// running keeps its own). The lane: "" (the feature runner), bugs, testfix, tools or refactor. The job (--job): groom,
// docsweep, doctor or triage; each has its own model, effort and source, and falls back to the feature runner's line for the
// stage it borrowed (plan for groom, doctor and triage; build for docsweep).
//
// Each lane has two stages (the maintainer, 2026-10-15: "those lower models can be good with a good plan, and faster and
// cheaper"; specs/plan-build-split.md): "plan" and "build" (the build, fix and rebase sessions). No --stage: build. A third,
// "review", is the review row of By size: the model and effort of the review after an M, L or XL build, never Sonnet or Haiku.
//
//   model      Claude Code's own name for it ("default": Claude Code's default, no --model)
//   effort     default, low, medium, high, xhigh or max; by-size in the file is the effort the Settings card's By size table
//              gives the item's size, the Plan or Build row for the stage, M's when --size is not said
//   workflows  on or off: on, the build prompt allows one workflow, for its review step only
//   source     api, antigravity or subscription (--source prints it alone): the first ready step of the row's chain (session/chain.rs: the
//              row's pick, Order when no key says one, over the Sources table's order for the stage, state/sources.json). A switch that is
//              off drops its steps, a resting credit or pool is passed over, the subscription is last (the maintainer, 2026-10-25: "global is a master gate")
//
// A value that is missing or cannot be read is its default: plan opus by-size (fable at high for an L or XL plan), build sonnet by-size, workflows off, source Order.
use super::chain::{Chain, ChainSources};
use super::masters::Masters;
use super::Settings as SessionSettings;
use crate::cmds::devhome::DevHome;
use crate::reader::agy::{self, AgyCatalog};
use crate::reader::record;
use crate::reader::settings::{
    by_size, job, lane, BySize, Source, BY_SIZE_BUILD, BY_SIZE_PLAN, BY_SIZE_REVIEW, JOBS, LANES,
};
use crate::reader::sources::{Orders, Step};
use serde_json::{Map, Value};
use std::path::Path;

const STAGES: [&str; 3] = ["plan", "build", "review"];
const SIZES: [&str; 4] = ["S", "M", "L", "XL"];

/// The settings tool's line for a runner's or a job's sessions
pub struct SettingsLine;

impl SettingsLine {
    /// The value after `flag` in the command line when it is one of `allowed`, else `fallback`
    fn option<'a>(args: &'a [String], flag: &str, allowed: &[&str], fallback: &'a str) -> &'a str {
        let got = args
            .iter()
            .position(|a| a == flag)
            .and_then(|at| args.get(at + 1));
        got.map(String::as_str)
            .filter(|value| allowed.contains(value))
            .unwrap_or(fallback)
    }

    /// The effort By size gives that size in that stage's row, M's when no size is said
    fn by_size_effort(sizes: &BySize, stage: &str, size: &str) -> String {
        let size = if SIZES.contains(&size) { size } else { "M" };
        let defaults = if stage == "plan" {
            BY_SIZE_PLAN
        } else {
            BY_SIZE_BUILD
        };
        let default = defaults
            .iter()
            .find(|(s, _)| *s == size)
            .map_or("medium", |(_, effort)| effort);
        sizes
            .row(stage)
            .get(size)
            .and_then(|cell| cell.clone().ok())
            .unwrap_or_else(|| default.to_string())
    }

    /// The review row's model and effort for that size (M's when the size is not one that has a review)
    fn review_cell(sizes: &BySize, size: &str) -> (String, String) {
        let size = if BY_SIZE_REVIEW.iter().any(|(s, ..)| *s == size) {
            size
        } else {
            "M"
        };
        let (_, model, effort) = BY_SIZE_REVIEW
            .iter()
            .find(|(s, ..)| *s == size)
            .copied()
            .unwrap_or(BY_SIZE_REVIEW[0]);
        let saved = sizes.review.get(size);
        let own = |cell: Option<&Result<String, String>>, default: &str| {
            cell.and_then(|k| k.clone().ok())
                .unwrap_or_else(|| default.to_string())
        };
        (
            own(saved.map(|s| &s.model), model),
            own(saved.map(|s| &s.effort), effort),
        )
    }

    /// claude takes no "default" effort from a loop started before 2026-10-07: its old default, unless the caller says it passes none
    fn said(model: &str, effort: String, flows: &str, args: &[String]) -> String {
        let effort = if effort == "default" && !args.iter().any(|a| a == "--says-default") {
            "xhigh".to_string()
        } else {
            effort
        };
        format!("{model} {effort} {flows}")
    }

    /// What `--source` prints: the first ready step of the chain of that pick, as a source word
    fn first_ready(
        chains: &Chains,
        pick: Source,
        stage: &str,
        row: &SessionSettings,
        label: &str,
    ) -> String {
        let src = ChainSources {
            order: chains.orders.of(stage),
            cat: chains.cat,
            excluded: &chains.orders.excluded,
            equal: &chains.orders.equal,
            company: false,
            keyed: chains.keyed,
        };
        let steps = Chain::of(&src, pick, chains.masters, row, label);
        match Chain::first_ready(&steps, chains.ready) {
            Some(Step::Api) => "api",
            Some(Step::Agy(_)) => "antigravity",
            _ => "subscription",
        }
        .to_string()
    }

    /// A job's line or source: its own key, else the feature runner's line for the stage it borrowed
    fn job_line(args: &[String], all: &Map<String, Value>, key: &str, chains: &Chains) -> String {
        let own = job(all, key);
        let mut without = all.clone();
        without.remove(key);
        let base = job(&without, key); // what it falls back to
        let model = own
            .model
            .or(base.model)
            .unwrap_or_else(|_| "opus".to_string());
        let effort = own
            .effort
            .or(base.effort)
            .unwrap_or_else(|_| "high".to_string());
        if args.iter().any(|a| a == "--source") {
            let row = SessionSettings {
                model,
                effort,
                flows: String::new(),
            };
            return Self::first_ready(
                chains,
                own.source.unwrap_or_default(),
                Chain::stage(key),
                &row,
                key,
            );
        }
        Self::said(&model, effort, "off", args)
    }

    /// What the tool prints for `args`; `json`: the file's (none: no file, or no JSON); the default orders, a step ready while its switch is on
    pub fn line(args: &[String], json: Option<&Value>, masters: Masters) -> String {
        let ready = |step: &Step| match step {
            Step::Api => masters.api,
            Step::Agy(_) => masters.agy,
            Step::Subscription => true,
        };
        Self::line_in(
            args,
            json,
            &Chains {
                masters,
                orders: &Orders::defaults(),
                ready: &ready,
                cat: &AgyCatalog::fallback("no list was read"),
                keyed: true,
            },
        )
    }

    /// What the tool prints for `args` over the file `json` and `chains`
    pub fn line_in(args: &[String], json: Option<&Value>, chains: &Chains) -> String {
        let all = record(json);
        let job_keys: Vec<&str> = JOBS.iter().map(|(key, ..)| *key).collect();
        let key = Self::option(args, "--job", &job_keys, "");
        if !key.is_empty() {
            return Self::job_line(args, &all, key, chains);
        }
        let (name, id) = args
            .iter()
            .find_map(|a| LANES.iter().find(|(name, _)| a == name))
            .copied()
            .unwrap_or(LANES[0]);
        let got = record(all.get(id).or_else(|| all.get(name))); // the id key, or the old name from before the move
        let s = lane(&got, id);
        let stage = Self::option(args, "--stage", &STAGES, "build");
        let size = Self::option(args, "--size", &SIZES, "");
        if args.iter().any(|a| a == "--source") {
            let row = match stage {
                "plan" => SessionSettings {
                    model: s.plan.model.as_deref().unwrap_or_default().to_string(),
                    effort: s.plan.effort.as_deref().unwrap_or_default().to_string(),
                    flows: String::new(),
                },
                "review" => {
                    let (model, effort) = Self::review_cell(&by_size(&all), size);
                    SessionSettings {
                        model,
                        effort,
                        flows: String::new(),
                    }
                }
                _ => SessionSettings {
                    model: s.build.model.as_deref().unwrap_or_default().to_string(),
                    effort: s.build.effort.as_deref().unwrap_or_default().to_string(),
                    flows: String::new(),
                },
            };
            return Self::first_ready(
                chains,
                s.source.clone().unwrap_or_default(),
                Chain::stage(stage),
                &row,
                stage,
            );
        }
        if stage == "review" {
            let (model, effort) = Self::review_cell(&by_size(&all), size);
            return format!("{model} {effort} off");
        }
        let (part, model) = if stage == "plan" {
            (&s.plan, "opus")
        } else {
            (&s.build, "sonnet")
        };
        let (effort, by_size_pick) = match part.effort.as_deref() {
            Ok(effort) if effort != "by-size" => (effort.to_string(), false),
            _ => (Self::by_size_effort(&by_size(&all), stage, size), true),
        };
        let model = part.model.as_deref().unwrap_or(model);
        let model = if stage == "plan"
            && by_size_pick
            && model == "opus"
            && (size == "L" || size == "XL")
        {
            "fable"
        } else {
            model
        }; // the big plans
        Self::said(model, effort, if s.workflows { "on" } else { "off" }, args)
    }

    /// `settings [lane] [--stage plan|build] [--size S|M|L|XL] | --job <key> | [lane|--job <key>] --source`: one line
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        println!("{}", Self::at(tools, args));
        0
    }

    /// What the tool prints for `args` in that tools folder: the real orders, the real switches, waits and credit
    pub fn at(tools: &Path, args: &[String]) -> String {
        let state = DevHome::of(tools).join("state");
        let json: Option<Value> = std::fs::read_to_string(state.join("sessions.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let now = jiff::Timestamp::now();
        let masters = Masters::of(&state);
        let ready = |step: &Step| {
            Chain::ready(step, &state, now) // the session's own rule
                && (!matches!(step, Step::Agy(_)) || agy::key().is_some())
        };
        Self::line_in(
            args,
            json.as_ref(),
            &Chains {
                masters,
                orders: &Orders::read(&state).0,
                ready: &ready,
                cat: &agy::cached(
                    std::fs::read_to_string(state.join(agy::FILE))
                        .ok()
                        .as_deref(),
                ),
                keyed: true,
            },
        )
    }

    /// The lane's sessions all start off the subscription, on the API credit or an Antigravity pool: its plan, build and review stages
    /// (they follow different orders), so none spends the Claude week and the usage gate is not asked (the maintainer, 2026-11-22:
    /// "there should be auto check if agy is available to use it")
    pub fn lane_off_subscription(tools: &Path, lane: &str) -> bool {
        ["plan", "build", "review"].iter().all(|stage| {
            Self::at(
                tools,
                &[
                    lane.to_string(),
                    "--stage".to_string(),
                    stage.to_string(),
                    "--source".to_string(),
                ],
            ) != "subscription"
        })
    }
}

/// What `--source` reads besides the file: the orders and which step can run now
pub struct Chains<'a> {
    pub masters: Masters,
    pub orders: &'a Orders,
    pub ready: &'a dyn Fn(&Step) -> bool,
    pub cat: &'a AgyCatalog,
    pub keyed: bool,
}
