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

pub struct SettingsLine;

impl SettingsLine {
    fn option<'a>(args: &'a [String], flag: &str, allowed: &[&str], fallback: &'a str) -> &'a str {
        let got = args
            .iter()
            .position(|a| a == flag)
            .and_then(|at| args.get(at + 1));
        got.map(String::as_str)
            .filter(|value| allowed.contains(value))
            .unwrap_or(fallback)
    }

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

    fn said(model: &str, effort: String, flows: &str, args: &[String]) -> String {
        let effort = if effort == "default" && !args.iter().any(|a| a == "--says-default") {
            "xhigh".to_string()
        } else {
            effort
        };
        format!("{model} {effort} {flows}")
    }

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

    fn job_line(args: &[String], all: &Map<String, Value>, key: &str, chains: &Chains) -> String {
        let own = job(all, key);
        let mut without = all.clone();
        without.remove(key);
        let base = job(&without, key);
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
        let got = record(all.get(id).or_else(|| all.get(name)));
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
        };
        Self::said(model, effort, if s.workflows { "on" } else { "off" }, args)
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        println!("{}", Self::at(tools, args));
        0
    }

    pub fn at(tools: &Path, args: &[String]) -> String {
        let state = DevHome::of(tools).join("state");
        let json: Option<Value> = std::fs::read_to_string(state.join("sessions.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let now = jiff::Timestamp::now();
        let masters = Masters::of(&state);
        let ready = |step: &Step| {
            Chain::ready(step, &state, now)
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

pub struct Chains<'a> {
    pub masters: Masters,
    pub orders: &'a Orders,
    pub ready: &'a dyn Fn(&Step) -> bool,
    pub cat: &'a AgyCatalog,
    pub keyed: bool,
}
