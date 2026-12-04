use super::agy::Agy;
use super::chain::{Chain, ChainSources};
use super::masters::Masters;
use super::Settings as SessionSettings;
use crate::cmds::devhome::DevHome;
use crate::reader::agy::{self, AgyCatalog};
use crate::reader::record;
use crate::reader::settings::{by_size, job, lane, Source, JOBS, LANES};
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
        let (model, effort) = match stage {
            "review" => by_size(&all).cell(stage, size),
            _ => s.resolved(&by_size(&all), stage, size),
        };
        if args.iter().any(|a| a == "--source") {
            let row = SessionSettings {
                model,
                effort,
                flows: String::new(),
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
            return format!("{model} {effort} off");
        }
        Self::said(&model, effort, if s.workflows { "on" } else { "off" }, args)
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
        let keyed = Agy::keyed(&state);
        let ready = |step: &Step| {
            Chain::ready(step, &state, now)
                && (!keyed || !matches!(step, Step::Agy(_)) || agy::key().is_some())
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
                    keyed,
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
