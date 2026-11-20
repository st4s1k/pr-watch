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
//   source     subscription, api or antigravity (--source prints it alone): the runner's pick while that source's master
//              switch is on and resting no more (state/api-key.on and no used-up hour; state/antigravity.on and no refusal wait ahead), else the subscription (the
//              maintainer, 2026-10-25: "global is a master gate")
//
// A value that is missing or cannot be read is its default: plan opus by-size (fable at high for an L or XL plan), build sonnet by-size, workflows off, source api.
use super::masters::Masters;
use crate::cmds::switches::Switches;
use super::pool::Pool;
use crate::reader::record;
use crate::reader::settings::{by_size, job, lane, BySize, Source, BY_SIZE_BUILD, BY_SIZE_PLAN, BY_SIZE_REVIEW, JOBS, LANES};
use serde_json::{Map, Value};
use std::path::Path;

const STAGES: [&str; 3] = ["plan", "build", "review"];
const SIZES: [&str; 4] = ["S", "M", "L", "XL"];

/// The settings tool's line for a runner's or a job's sessions
pub struct SettingsLine;

impl SettingsLine {
    /// The value after `flag` in the command line when it is one of `allowed`, else `fallback`
    fn option<'a>(args: &'a [String], flag: &str, allowed: &[&str], fallback: &'a str) -> &'a str {
        let got = args.iter().position(|a| a == flag).and_then(|at| args.get(at + 1));
        got.map(String::as_str).filter(|value| allowed.contains(value)).unwrap_or(fallback)
    }

    /// The effort By size gives that size in that stage's row, M's when no size is said
    fn by_size_effort(sizes: &BySize, stage: &str, size: &str) -> String {
        let size = if SIZES.contains(&size) { size } else { "M" };
        let defaults = if stage == "plan" { BY_SIZE_PLAN } else { BY_SIZE_BUILD };
        let default = defaults.iter().find(|(s, _)| *s == size).map_or("medium", |(_, effort)| effort);
        sizes.row(stage).get(size).and_then(|cell| cell.clone().ok()).unwrap_or_else(|| default.to_string())
    }

    /// The review row's model and effort for that size (M's when the size is not one that has a review), "<model> <effort>"
    fn review_pick(sizes: &BySize, size: &str) -> String {
        let size = if BY_SIZE_REVIEW.iter().any(|(s, ..)| *s == size) { size } else { "M" };
        let (_, model, effort) = BY_SIZE_REVIEW.iter().find(|(s, ..)| *s == size).copied().unwrap_or(BY_SIZE_REVIEW[0]);
        let saved = sizes.review.get(size);
        let own = |cell: Option<&Result<String, String>>, default: &str| cell.and_then(|k| k.clone().ok()).unwrap_or_else(|| default.to_string());
        format!("{} {}", own(saved.map(|s| &s.model), model), own(saved.map(|s| &s.effort), effort))
    }

    /// claude takes no "default" effort from a loop started before 2026-10-07: its old default, unless the caller says it passes none
    fn said(model: &str, effort: String, flows: &str, args: &[String]) -> String {
        let effort = if effort == "default" && !args.iter().any(|a| a == "--says-default") { "xhigh".to_string() } else { effort };
        format!("{model} {effort} {flows}")
    }

    /// A lane's pick of source; one that cannot be read is the API credit, or the subscription for an old `cloud: true`
    fn source_of(got: &Map<String, Value>, id: &str) -> Source {
        let unread = if got.get("cloud") == Some(&Value::Bool(true)) { Source::Subscription } else { Source::Api };
        lane(got, id).source.unwrap_or(unread)
    }

    /// A job's line or source: its own key, else the feature runner's line for the stage it borrowed
    fn job_line(args: &[String], all: &Map<String, Value>, key: &str, masters: Masters) -> String {
        let own = job(all, key);
        let mut without = all.clone();
        without.remove(key);
        let base = job(&without, key); // what it falls back to
        if args.iter().any(|a| a == "--source") {
            let picked = match record(all.get(key)).get("source").and_then(Value::as_str) {
                Some("subscription") => Source::Subscription,
                Some("api") => Source::Api,
                Some("antigravity") => Source::Antigravity,
                _ => Self::source_of(&record(all.get("app").or_else(|| all.get(""))), "app"),
            };
            return masters.in_effect(picked).to_string();
        }
        let model = own.model.or(base.model).unwrap_or_else(|_| "opus".to_string());
        let effort = own.effort.or(base.effort).unwrap_or_else(|_| "high".to_string());
        Self::said(&model, effort, "off", args)
    }

    /// What the tool prints for `args`; `json`: the file's (none: no file, or no JSON)
    pub fn line(args: &[String], json: Option<&Value>, masters: Masters) -> String {
        let all = record(json);
        let job_keys: Vec<&str> = JOBS.iter().map(|(key, ..)| *key).collect();
        let key = Self::option(args, "--job", &job_keys, "");
        if !key.is_empty() {
            return Self::job_line(args, &all, key, masters);
        }
        let (name, id) = args.iter().find_map(|a| LANES.iter().find(|(name, _)| a == name)).copied().unwrap_or(LANES[0]);
        let got = record(all.get(id).or_else(|| all.get(name))); // the id key, or the old name from before the move
        let s = lane(&got, id);
        if args.iter().any(|a| a == "--source") {
            return masters.in_effect(Self::source_of(&got, id)).to_string();
        }
        let stage = Self::option(args, "--stage", &STAGES, "build");
        if stage == "review" {
            return format!("{} off", Self::review_pick(&by_size(&all), Self::option(args, "--size", &SIZES, "")));
        }
        let (part, model) = if stage == "plan" { (&s.plan, "opus") } else { (&s.build, "sonnet") };
        let size = Self::option(args, "--size", &SIZES, "");
        let (effort, by_size_pick) = match part.effort.as_deref() {
            Ok(effort) if effort != "by-size" => (effort.to_string(), false),
            _ => (Self::by_size_effort(&by_size(&all), stage, size), true),
        };
        let model = part.model.as_deref().unwrap_or(model);
        let model = if stage == "plan" && by_size_pick && model == "opus" && (size == "L" || size == "XL") { "fable" } else { model }; // the big plans
        Self::said(model, effort, if s.workflows { "on" } else { "off" }, args)
    }

    /// `settings [lane] [--stage plan|build] [--size S|M|L|XL] | --job <key> | [lane|--job <key>] --source`: one line
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        println!("{}", Self::at(tools, args, Pool::Claude));
        0
    }

    /// What the tool prints for `args` in that tools folder; `pool`: the Antigravity pool whose refusal wait counts
    pub fn at(tools: &Path, args: &[String], pool: Pool) -> String {
        let state = tools.join("state");
        let json: Option<Value> = std::fs::read_to_string(state.join("sessions.json")).ok().and_then(|text| serde_json::from_str(&text).ok());
        let now = jiff::Timestamp::now();
        let masters = Masters { api: state.join("api-key.on").exists() && !Switches::credit_rests(&state, now), agy: pool.ready(&state, now) };
        Self::line(args, json.as_ref(), masters)
    }
}
