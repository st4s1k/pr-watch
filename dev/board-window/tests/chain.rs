use prw_dev::reader::agy::{self, AgyCatalog, Keys};
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{Orders, Pool, Step, Way};
use prw_dev::session::chain::{Chain, ChainSources};
use prw_dev::session::masters::Masters;
use prw_dev::session::sourcepick::{OnGate, Pick, SourcePick, SourceState, WaitWhy};
use prw_dev::session::Settings;

const ON: Masters = Masters::two(true, true);
const NEON: &str = "gemini-4-neon";
const FLASH: &str = "gemini-3.8-flash";
const CSUB: Step = Step::Agy(Pool::Claude, Way::Subscription);
const GSUB: Step = Step::Agy(Pool::Gemini, Way::Subscription);
const CAPI: Step = Step::Agy(Pool::Claude, Way::Api);
const GAPI: Step = Step::Agy(Pool::Gemini, Way::Api);
const API: Step = Step::Api;
const SUB: Step = Step::Subscription;

fn row_at(model: &str, effort: &str) -> Settings {
    Settings {
        model: model.into(),
        effort: effort.into(),
        flows: "off".into(),
    }
}

fn default_cells(claude: &str, gemini: &str) -> Vec<(Step, Settings)> {
    vec![
        (CSUB, row_at(claude, "medium")),
        (GSUB, row_at(gemini, "medium")),
        (SUB, row_at(claude, "medium")),
        (API, row_at(claude, "medium")),
        (CAPI, row_at(claude, "medium")),
        (GAPI, row_at(gemini, "medium")),
    ]
}

fn chain_with(src: &ChainSources<'_>, pick: Source, masters: Masters, model: &str) -> Vec<Step> {
    Chain::of(src, pick, masters, &row_at(model, ""))
}

fn chain_of(
    order: &[Step],
    pick: Source,
    masters: Masters,
    model: &str,
    cat: &AgyCatalog,
) -> Vec<Step> {
    let cells = default_cells(model, NEON);
    let src = ChainSources {
        order,
        pinned: None,
        cat,
        cells: &cells,
        keys: Keys::ALL,
    };
    chain_with(&src, pick, masters, model)
}

#[test]
fn the_default_orders_give_the_six_steps_with_the_claude_api_dropped() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    assert_eq!(
        chain_of(&o.plan, Source::Order, ON, "opus", &cat),
        [CSUB, GSUB, SUB, API, GAPI]
    );
    assert_eq!(
        chain_of(&o.build, Source::Order, ON, "sonnet", &cat),
        [CSUB, GSUB, SUB, API, GAPI]
    );
}

#[test]
fn a_changed_table_changes_the_chain() {
    let cat = AgyCatalog::fallback("test");
    let moved = [GSUB, API, SUB];
    assert_eq!(
        chain_of(&moved, Source::Order, ON, "sonnet", &cat),
        [GSUB, API, SUB]
    );
    let removed = [API, SUB];
    assert_eq!(
        chain_of(&removed, Source::Order, ON, "sonnet", &cat),
        [API, SUB]
    );
    let early = [SUB, API];
    assert_eq!(
        chain_of(&early, Source::Order, ON, "sonnet", &cat),
        [SUB, API]
    );
    let asked = [GSUB, CSUB, SUB, API];
    assert_eq!(
        chain_of(&asked, Source::Order, ON, "sonnet", &cat),
        [GSUB, CSUB, SUB, API]
    );
    let no_credit = Masters::two(false, true);
    assert_eq!(
        chain_of(&asked, Source::Order, no_credit, "sonnet", &cat),
        [GSUB, CSUB, SUB]
    );
    assert_eq!(
        chain_of(&[API], Source::Order, ON, "sonnet", &cat),
        [API, SUB]
    );
}

#[test]
fn a_pick_holds_the_row() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let pick = |pick: Source| chain_of(&o.build, pick, ON, "sonnet", &cat);
    assert_eq!(pick(Source::Order), [CSUB, GSUB, SUB, API, GAPI]);
    assert_eq!(pick(Source::Subscription), [SUB]);
    assert_eq!(
        chain_of(
            &o.build,
            Source::Subscription,
            ON.with(SUB, false),
            "sonnet",
            &cat
        ),
        Vec::<Step>::new()
    );
    assert_eq!(pick(Source::Api), [API]);
    assert_eq!(pick(Source::Antigravity), [CSUB, GSUB, GAPI]);
    let bare = [SUB];
    assert_eq!(chain_of(&bare, Source::Api, ON, "sonnet", &cat), [API]);
    assert_eq!(
        chain_of(&bare, Source::Antigravity, ON, "sonnet", &cat),
        Vec::<Step>::new()
    );
}

#[test]
fn a_switch_off_drops_its_steps() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let chain = |masters: Masters, pick: Source, model: &str| {
        chain_of(&o.build, pick, masters, model, &cat)
    };
    let no_api = Masters::two(false, true);
    let no_agy = Masters::two(true, false);
    let none = Masters::two(false, false);
    assert_eq!(
        chain(no_api, Source::Order, "sonnet"),
        [CSUB, GSUB, SUB, GAPI]
    );
    assert_eq!(chain(no_agy, Source::Order, "sonnet"), [SUB, API]);
    assert_eq!(chain(none, Source::Order, "sonnet"), [SUB]);
    assert_eq!(chain(no_api, Source::Api, "sonnet"), Vec::<Step>::new());
    assert_eq!(
        chain(ON, Source::Order, "fable"),
        [GSUB, SUB, API, GAPI],
        "agy lists no Fable"
    );
    assert_eq!(chain(ON, Source::Antigravity, "fable"), [GSUB, GAPI]);
}

#[test]
fn a_job_on_order_follows_its_stage() {
    assert_eq!(
        [
            "docsweep",
            "groom",
            "doctor",
            "triage",
            "finder",
            "optimizer",
            "retry",
            "queue-add"
        ]
        .map(Chain::stage),
        ["build", "plan", "plan", "plan", "plan", "plan", "build", "plan"]
    );
    assert_eq!(
        ["plan", "review", "build", "fix", "rebase", "retry"].map(Chain::stage),
        ["plan", "plan", "build", "build", "build", "build"]
    );
    let mut o = Orders::defaults();
    o.plan = vec![API, SUB];
    o.mirror = false;
    let cat = AgyCatalog::fallback("test");
    let of = |key: &str| chain_of(o.of(Chain::stage(key)), Source::Order, ON, "sonnet", &cat);
    assert_eq!(of("docsweep"), [CSUB, GSUB, SUB, API, GAPI]);
    for key in ["groom", "doctor", "triage", "queue-add"] {
        assert_eq!(of(key), [API, SUB], "{key}");
    }
}

#[test]
fn a_step_whose_pool_agy_does_not_list_is_skipped_when_the_list_was_read() {
    let list = r#"{"at":1,"err":"","models":[{"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":[]}]}"#;
    let cat = agy::cached(Some(list));
    let o = Orders::defaults();
    assert_eq!(
        chain_of(&o.build, Source::Order, ON, "sonnet", &cat),
        [SUB, API],
        "neither a Claude model nor Neon is listed"
    );
    let flash_cells = default_cells("sonnet", FLASH);
    assert_eq!(
        chain_with(
            &ChainSources {
                order: &o.build,
                pinned: None,
                cat: &cat,
                cells: &flash_cells,
                keys: Keys::ALL,
            },
            Source::Order,
            ON,
            "sonnet",
        ),
        [GSUB, SUB, API, GAPI],
        "no Claude model is listed, Flash is"
    );
    let unread = AgyCatalog::fallback("no list");
    let nova_cells = default_cells("sonnet", "gemini-9-nova");
    assert_eq!(
        chain_with(
            &ChainSources {
                order: &o.build,
                pinned: None,
                cat: &unread,
                cells: &nova_cells,
                keys: Keys::ALL,
            },
            Source::Order,
            ON,
            "sonnet",
        ),
        [CSUB, GSUB, SUB, API, GAPI],
        "an unread list lists every model"
    );
    let orch_cells = default_cells("sonnet", "gemini-pro-orchestrator-g1-pro");
    let orchestrator = chain_with(
        &ChainSources {
            order: &o.build,
            pinned: None,
            cat: &unread,
            cells: &orch_cells,
            keys: Keys::ALL,
        },
        Source::Order,
        ON,
        "sonnet",
    );
    assert!(
        !orchestrator.contains(&GSUB) && !orchestrator.contains(&GAPI),
        "an unoffered orchestrator is dropped: {orchestrator:?}"
    );
}

#[test]
fn a_claude_model_the_list_names_is_the_claude_step_and_others_are_skipped() {
    let list = r#"{"at":1,"err":"","models":[{"value":"claude-sonnet-5-5","name":"Claude Sonnet 5.5","efforts":[]},{"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":[]}]}"#;
    let cat = agy::cached(Some(list));
    let order = [CSUB, GSUB, SUB];
    let on = |claude: &str, gemini: &str| {
        let cells = default_cells(claude, gemini);
        let src = ChainSources {
            order: &order,
            pinned: None,
            cat: &cat,
            cells: &cells,
            keys: Keys::ALL,
        };
        chain_with(&src, Source::Order, ON, claude)
    };
    assert_eq!(on("sonnet", NEON), [CSUB, SUB]);
    assert_eq!(on("opus", NEON), [SUB], "Opus is not listed");
    assert_eq!(on("sonnet", FLASH), [CSUB, GSUB, SUB]);
}

#[test]
fn a_step_rests_by_its_own_sources_file_and_an_old_file_holds_no_step_back() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("chain-key-rest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let now = jiff::Timestamp::now();
    let step = GSUB;
    let ready = || prw_dev::session::world::Real::source_state(&dir, now).step_ready(step);
    let holds = |name: &str, until: i64| {
        std::fs::write(dir.join(name), format!("{until}\n")).unwrap();
    };
    assert!(!ready(), "switch off");
    std::fs::write(dir.join("antigravity.on"), "x").unwrap();
    assert!(ready(), "switch on");
    for old in [
        "antigravity-until",
        "antigravity-gemini-until",
        "antigravity-argon-until",
        "antigravity-flash-until",
        "antigravity-key-until",
    ] {
        holds(old, now.as_second() + 3600);
        assert!(ready(), "{old} holds no step back");
    }
    holds(
        "antigravity-claude-subscription-until",
        now.as_second() + 3600,
    );
    holds("antigravity-gemini-api-until", now.as_second() + 3600);
    assert!(ready(), "another source rests, this one does not");
    holds(
        "antigravity-gemini-subscription-until",
        now.as_second() + 3600,
    );
    assert!(!ready(), "its own source rests");
    assert!(
        prw_dev::session::world::Real::source_state(&dir, now).step_ready(Step::Subscription),
        "the Claude subscription never rests by these files"
    );
    holds(
        "antigravity-gemini-subscription-until",
        now.as_second() - 60,
    );
    assert!(ready(), "the rest is over");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_step_takes_the_cell_of_its_own_source_without_converting_between_providers() {
    let cat = AgyCatalog::fallback("test");
    let cells = [
        (CSUB, row_at("claude-opus-5-5", "high")),
        (GSUB, row_at(NEON, "medium")),
        (SUB, row_at("sonnet", "low")),
        (CAPI, row_at("sonnet", "low")),
    ];
    let src = ChainSources {
        order: &[],
        pinned: None,
        cat: &cat,
        cells: &cells,
        keys: Keys::ALL,
    };
    let base = Settings {
        model: "opus".into(),
        effort: "max".into(),
        flows: "on".into(),
    };
    let at = |step: Step| {
        let got = Chain::step_level(&step, &base, &src);
        (got.model, got.effort, got.flows)
    };
    let expect = |model: &str, effort: &str| (model.to_string(), effort.to_string(), "on".into());
    assert_eq!(at(CSUB), expect("claude-opus-5-5", "high"));
    assert_eq!(at(GSUB), expect(NEON, "medium"));
    assert_eq!(at(SUB), expect("sonnet", "low"));
    assert_eq!(
        at(CAPI),
        expect("claude-sonnet-5-5", "low"),
        "an alias in a Claude agy cell is the listed id"
    );
    assert_eq!(
        at(API),
        expect("opus", "max"),
        "a step with no cell takes the base"
    );
    assert_eq!(
        at(GAPI),
        expect("opus", "max"),
        "no provider conversion from Claude to Neon"
    );
}

#[test]
fn no_key_drops_the_steps_that_need_them() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let cells = default_cells("sonnet", NEON);
    let chain = |keys: Keys, pick: Source, masters: Masters| {
        let src = ChainSources {
            order: &o.build,
            pinned: None,
            cat: &cat,
            cells: &cells,
            keys,
        };
        chain_with(&src, pick, masters, "sonnet")
    };
    assert_eq!(
        chain(Keys::ALL, Source::Order, ON),
        [CSUB, GSUB, SUB, API, GAPI]
    );
    assert_eq!(
        chain(
            Keys {
                gemini: false,
                claude: true
            },
            Source::Order,
            ON
        ),
        [CSUB, GSUB, SUB, API],
        "no Gemini key drops only the Gemini API step"
    );
    assert_eq!(
        chain(Keys::default(), Source::Antigravity, ON),
        [CSUB, GSUB]
    );
    assert_eq!(
        chain(Keys::ALL, Source::Order, Masters::two(true, false)),
        [SUB, API]
    );
    assert!(
        !chain(Keys::ALL, Source::Order, ON).contains(&CAPI),
        "the Claude API step is dropped while agy takes no Claude key"
    );
}

#[test]
fn unlisted_claude_step_drops_and_reports_via_skipped_unlisted() {
    let order = [CSUB, SUB];
    let with_claude = AgyCatalog::from_models(
        "gemini-4-neon-high\tGemini 4 Neon (High)\nclaude-opus-5-5-high\tClaude Opus 5.5 (High)\n",
    )
    .unwrap();
    let src_with = ChainSources {
        order: &order,
        pinned: None,
        cat: &with_claude,
        cells: &[],
        keys: Keys::ALL,
    };
    let steps = Chain::of(&src_with, Source::Order, ON, &row_at("opus", "high"));
    assert_eq!(steps.first().copied(), Some(CSUB));
    assert_eq!(
        Chain::skipped_unlisted(&src_with, ON, &row_at("opus", "high")),
        []
    );
    let gemini_only =
        AgyCatalog::from_models("gemini-4-neon-high\tGemini 4 Neon (High)\n").unwrap();
    let src_without = ChainSources {
        cat: &gemini_only,
        ..src_with
    };
    let steps_without = Chain::of(&src_without, Source::Order, ON, &row_at("opus", "high"));
    assert!(!steps_without.contains(&CSUB));
    assert_eq!(
        Chain::skipped_unlisted(&src_without, ON, &row_at("opus", "high")),
        [(CSUB, "opus".to_string())]
    );
}

#[test]
fn held_pick_has_no_fallback() {
    use prw_dev::session::sources::SessionSources;

    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    assert_eq!(
        chain_of(&o.plan, Source::Subscription, ON, "opus", &cat),
        [SUB]
    );
    assert_eq!(
        chain_of(&o.plan, Source::Antigravity, ON, "opus", &cat),
        [CSUB, GSUB, GAPI]
    );

    let cells = default_cells("opus", NEON);
    let src = ChainSources {
        order: &o.plan,
        pinned: None,
        cat: &cat,
        cells: &cells,
        keys: Keys::ALL,
    };
    let sub_steps = Chain::of(&src, Source::Subscription, ON, &row_at("opus", "high"));
    let state_of = |steps: &'static [Step], masters: Masters| SourceState {
        steps,
        pick: Source::Order,
        pinned: None,
        masters,
        key_rests: [None; 6],
        quota: None,
        credit_used_up_at: None,
        week_full: false,
        job_waits: false,
        gate_held: &[],
        on_gate: prw_dev::session::sourcepick::OnGate::Wait,
        urgent: false,
        now: jiff::Timestamp::now(),
    };
    let sub_steps: &'static [Step] = Box::leak(sub_steps.into_boxed_slice());
    assert_eq!(
        SourcePick::new(state_of(sub_steps, ON.with(SUB, false))).first_ready(),
        None,
        "when Claude subscription is off, a held pick has no fallback"
    );
    assert_eq!(
        SourcePick::new(state_of(sub_steps, ON)).first_ready(),
        Some(SUB),
        "returns to Claude subscription once ready"
    );
    let agy_steps = Chain::of(&src, Source::Antigravity, ON, &row_at("opus", "high"));
    let agy_steps: &'static [Step] = Box::leak(agy_steps.into_boxed_slice());
    assert_eq!(
        SourcePick::new(state_of(agy_steps, Masters::NONE)).first_ready(),
        None,
        "when Antigravity is out, a held pick has no fallback"
    );
    assert_eq!(
        SourcePick::new(state_of(agy_steps, ON)).first_ready(),
        Some(CSUB),
        "returns to Antigravity once ready"
    );
    let _ = std::any::type_name::<&dyn SessionSources>();
}

#[test]
fn retry_and_queue_add_obey_source_picks() {
    use prw_dev::cmds::setsetting::SetSetting;
    use prw_dev::reader::settings::Settings as BoardSettings;
    use prw_dev::session::flags::Flags;
    use prw_dev::session::sources::SessionSources;
    use prw_dev::session::world::Real;

    let top = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("chain-retry-qa-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let tools = top.join("dev");
    let state = tools.join("state");
    std::fs::create_dir_all(&state).unwrap();

    SetSetting::run(
        &tools,
        &["tools".into(), "source".into(), "antigravity".into()],
        false,
    )
    .unwrap();
    SetSetting::run(
        &tools,
        &["bugs".into(), "source".into(), "subscription".into()],
        false,
    )
    .unwrap();

    let tools_world = Real::at(
        &tools,
        &top,
        Flags {
            lane: Some("tools".into()),
            ..Flags::default()
        },
    );
    assert_eq!(tools_world.pick("retry"), Source::Antigravity);
    assert_eq!(tools_world.pick("queue-add"), Source::Antigravity);

    let bugs_world = Real::at(
        &tools,
        &top,
        Flags {
            lane: Some("bugs".into()),
            ..Flags::default()
        },
    );
    assert_eq!(bugs_world.pick("retry"), Source::Subscription);
    assert_eq!(bugs_world.pick("queue-add"), Source::Subscription);

    SetSetting::run(
        &tools,
        &["retry".into(), "source".into(), "api".into()],
        false,
    )
    .unwrap();
    SetSetting::run(
        &tools,
        &["queue-add".into(), "source".into(), "subscription".into()],
        false,
    )
    .unwrap();

    assert_eq!(tools_world.pick("retry"), Source::Api);
    assert_eq!(tools_world.pick("queue-add"), Source::Subscription);

    let all: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(state.join("sessions.json")).unwrap())
            .unwrap();
    let parsed = BoardSettings::default();
    let _ = parsed;
    assert_eq!(all["retry"]["source"], "api");
    assert_eq!(all["queue-add"]["source"], "subscription");
    let _ = std::fs::remove_dir_all(&top);
}

#[test]
fn an_order_chain_ends_on_the_subscription_only_while_it_is_on() {
    let cat = AgyCatalog::fallback("test");
    let order = [GSUB];
    let chain = |masters: Masters| chain_of(&order, Source::Order, masters, "sonnet", &cat);
    assert_eq!(chain(Masters::ALL).last(), Some(&SUB));
    assert!(!chain(Masters::ALL.with(SUB, false)).contains(&SUB));
    assert_eq!(chain(Masters::NONE), Vec::<Step>::new());
    assert_eq!(chain(Masters::ALL.with(GSUB, false)), [SUB]);
}

#[test]
fn walk_rule_waits_by_default_and_gates_when_fallback_on() {
    let steps = [CSUB, GSUB, SUB];
    assert_eq!(OnGate::default(), OnGate::Wait);
    let make = |on_gate| {
        SourcePick::new(SourceState {
            steps: &steps,
            pick: Source::Order,
            pinned: None,
            masters: ON,
            key_rests: [None; 6],
            quota: None,
            credit_used_up_at: None,
            week_full: false,
            job_waits: false,
            gate_held: &[],
            on_gate,
            urgent: false,
            now: jiff::Timestamp::now(),
        })
    };
    assert!(matches!(
        make(OnGate::Wait).decide(|_| None),
        Pick::Waits {
            why: WaitWhy::Gate,
            waiting_on: Some(CSUB),
            ..
        }
    ));
    assert_eq!(
        make(OnGate::Wait).decide(|_| Some(CSUB)),
        Pick::Picked {
            step: CSUB,
            has_fallback: true
        }
    );
    assert_eq!(
        make(OnGate::Fallback).decide(|_| Some(GSUB)),
        Pick::Picked {
            step: GSUB,
            has_fallback: true
        }
    );
}

#[test]
fn chain_ready_settings_and_session_walk_agree_without_and_with_pin() {
    use crate::sessionkit::{answered, run_session, world};
    use prw_dev::reader::settings::{self as board_settings, Settings as BoardSettings};
    use prw_dev::reader::Kept;
    use prw_dev::session::Opts;
    use prw_dev::sources::Sources;

    struct Case {
        name: &'static str,
        order: &'static [Step],
        pinned: Option<Step>,
        pick: Source,
        masters: Masters,
        rested: Option<Step>,
        want_ready: Option<Step>,
        want_in_use: Step,
    }

    let cases = [
        Case {
            name: "unpinned default takes first ready",
            order: &[CSUB, GSUB, SUB],
            pinned: None,
            pick: Source::Order,
            masters: ON,
            rested: None,
            want_ready: Some(CSUB),
            want_in_use: CSUB,
        },
        Case {
            name: "unpinned first resting falls back to second",
            order: &[CSUB, GSUB, SUB],
            pinned: None,
            pick: Source::Order,
            masters: ON,
            rested: Some(CSUB),
            want_ready: Some(GSUB),
            want_in_use: GSUB,
        },
        Case {
            name: "unpinned first off falls back to second",
            order: &[CSUB, GSUB, SUB],
            pinned: None,
            pick: Source::Order,
            masters: ON.with(CSUB, false),
            rested: None,
            want_ready: Some(GSUB),
            want_in_use: GSUB,
        },
        Case {
            name: "pinned ready runs only pinned even when not first in order",
            order: &[CSUB, GSUB, SUB],
            pinned: Some(SUB),
            pick: Source::Order,
            masters: ON,
            rested: None,
            want_ready: Some(SUB),
            want_in_use: SUB,
        },
        Case {
            name: "pinned step not in saved order still runs",
            order: &[CSUB, SUB],
            pinned: Some(GSUB),
            pick: Source::Order,
            masters: ON,
            rested: None,
            want_ready: Some(GSUB),
            want_in_use: GSUB,
        },
        Case {
            name: "pinned resting has no fallback and waits",
            order: &[CSUB, GSUB, SUB],
            pinned: Some(CSUB),
            pick: Source::Order,
            masters: ON,
            rested: Some(CSUB),
            want_ready: None,
            want_in_use: CSUB,
        },
        Case {
            name: "pinned off has no fallback and waits",
            order: &[CSUB, GSUB, SUB],
            pinned: Some(CSUB),
            pick: Source::Order,
            masters: ON.with(CSUB, false),
            rested: None,
            want_ready: None,
            want_in_use: CSUB,
        },
        Case {
            name: "non-Order pick ignores global pin",
            order: &[CSUB, GSUB, SUB],
            pinned: Some(GSUB),
            pick: Source::Api,
            masters: ON,
            rested: None,
            want_ready: Some(API),
            want_in_use: GSUB,
        },
    ];

    let now = jiff::Timestamp::now();
    let cat = AgyCatalog::fallback("test");
    for (idx, case) in cases.iter().enumerate() {
        let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("chain-table-{}-{idx}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let orders = Orders {
            plan: case.order.to_vec(),
            build: case.order.to_vec(),
            mirror: true,
            gate_fallback: false,
            pinned: case.pinned,
        };
        orders.write(&dir).unwrap();
        for step in Step::ALL {
            Masters::set(&dir, step, case.masters.is_on(step)).unwrap();
        }
        if let Some(rest) = case.rested {
            std::fs::write(
                dir.join(format!("{}-until", rest.word())),
                format!("{}\n", now.as_second() + 3600),
            )
            .unwrap();
        }

        let cells = default_cells("sonnet", NEON);
        let src = ChainSources {
            order: case.order,
            pinned: case.pinned,
            cat: &cat,
            cells: &cells,
            keys: Keys::ALL,
        };
        let steps = Chain::of(&src, case.pick, case.masters, &row_at("sonnet", "medium"));
        let from_chain = prw_dev::session::world::Real::source_state(&dir, now).first_ready(&steps);
        assert_eq!(from_chain, case.want_ready, "{}: chain", case.name);

        let mut bs: BoardSettings = board_settings::read(
            &mut Kept::default(),
            &dir,
            &dir.join("sessions"),
            &dir.join("home"),
        );
        bs.lanes.get_mut("").unwrap().source = Ok(case.pick);
        let from_settings = bs.ready_steps("", "build", "M", now).first().copied();
        assert_eq!(from_settings, case.want_ready, "{}: settings", case.name);
        assert_eq!(
            Sources::in_use(&bs),
            case.want_in_use,
            "{}: in_use",
            case.name
        );

        let mut w = world(&[answered("READY abcdef1 ok")]);
        w.order = Some(case.order.to_vec());
        w.pinned = case.pinned;
        w.pick = Some(case.pick);
        w.agy = case.masters.any_agy();
        w.api_ready = case.masters.is_on(Step::Api);
        w.on.push_back(case.masters);
        if let Some(rest) = case.rested {
            w.rested.push(rest);
        }
        let end = run_session(
            &mut w,
            "task",
            "build",
            Opts {
                no_source_wait: true,
                ..Opts::default()
            },
        );
        if let Some(want) = case.want_ready {
            assert_eq!(w.calls.len(), 1, "{}: walk ran", case.name);
            let want_bin = match want {
                Step::Api => "api",
                Step::Agy(..) => "agy",
                Step::Subscription => "claude",
            };
            assert_eq!(w.calls[0].bin, want_bin, "{}: walk bin", case.name);
        } else {
            assert!(w.calls.is_empty(), "{}: walk waited", case.name);
            assert!(
                end.result.contains("WAITS"),
                "{}: expected WAITS, got {}",
                case.name,
                end.result
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
