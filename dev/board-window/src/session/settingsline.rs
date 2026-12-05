use super::agy::Agy;
use super::chain::{Chain, ChainSources};
use super::masters::Masters;
use super::Settings as SessionSettings;
use crate::cmds::devhome::DevHome;
use crate::reader::agy::{self, AgyCatalog, Keys};
use crate::reader::record;
use crate::reader::settings::{by_size, job, lane, Source, JOB_SETTINGS, LANES};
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
        cells: &[(Step, SessionSettings)],
        label: &str,
    ) -> String {
        let src = ChainSources {
            order: chains.orders.of(stage),
            cat: chains.cat,
            cells,
            keys: chains.keys,
        };
        let steps = Chain::of(&src, pick, chains.masters, row, label);
        match Chain::first_ready(&steps, chains.ready) {
            Some(Step::Api) => "api",
            Some(Step::Agy(..)) => "antigravity",
            _ => "subscription",
        }
        .to_string()
    }

    fn job_line(args: &[String], all: &Map<String, Value>, key: &str, chains: &Chains) -> String {
        let own = job(all, key);
        let mut without = all.clone();
        without.remove(key);
        let base = job(&without, key);
        let words: Vec<&str> = Step::ALL.iter().map(Step::word).collect();
        let table = Self::option(args, "--table", &words, Step::Subscription.word());
        let (own_m, own_e) = own.cell(table);
        let (base_m, base_e) = base.cell(table);
        let model = if own_m.is_empty() { base_m } else { own_m };
        let effort = if own_e.is_empty() { base_e } else { own_e };
        if args.iter().any(|a| a == "--source") {
            let cells = own.cells();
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
                &cells,
                key,
            );
        }
        Self::said(&model, effort, "off", args)
    }

    pub fn line(args: &[String], json: Option<&Value>, masters: Masters) -> String {
        let ready = |step: &Step| match step {
            Step::Api => masters.api,
            Step::Agy(..) => masters.agy,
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
                keys: Keys::ALL,
            },
        )
    }

    pub fn line_in(args: &[String], json: Option<&Value>, chains: &Chains) -> String {
        let all = record(json);
        let job_keys: Vec<&str> = JOB_SETTINGS.iter().map(|(key, ..)| *key).collect();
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
        let sizes = by_size(&all);
        let words: Vec<&str> = Step::ALL.iter().map(Step::word).collect();
        let table = Self::option(args, "--table", &words, Step::Subscription.word());
        let (model, effort) = s.resolved(&sizes, table, stage, size);
        if args.iter().any(|a| a == "--source") {
            let cells = s.cells(&sizes, stage, size);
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
                &cells,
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
        let ready = |step: &Step| {
            Chain::ready(step, &state, now) && (!Agy::on_key(step) || agy::key().is_some())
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
                keys: Keys::in_keychain(),
            },
        )
    }

    pub fn lane_off_subscription(tools: &Path, lane: &str) -> bool {
        Self::lane_off_subscription_for(tools, lane, "")
    }

    pub fn lane_off_subscription_for(tools: &Path, lane: &str, size: &str) -> bool {
        ["plan", "build", "review"].iter().all(|stage| {
            let mut args = vec![
                lane.to_string(),
                "--stage".to_string(),
                (*stage).to_string(),
                "--source".to_string(),
            ];
            if !size.is_empty() {
                args.extend(["--size".to_string(), size.to_string()]);
            }
            Self::at(tools, &args) != "subscription"
        })
    }
}

pub struct Chains<'a> {
    pub masters: Masters,
    pub orders: &'a Orders,
    pub ready: &'a dyn Fn(&Step) -> bool,
    pub cat: &'a AgyCatalog,
    pub keys: Keys,
}
