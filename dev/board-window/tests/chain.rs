use prw_dev::reader::agy::{self, AgyCatalog, Keys};
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{Orders, Pool, Step, Way};
use prw_dev::session::chain::{Chain, ChainSources};
use prw_dev::session::company::Company;
use prw_dev::session::masters::Masters;
use prw_dev::session::Settings;
use std::collections::BTreeMap;

const ON: Masters = Masters {
    api: true,
    agy: true,
};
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

#[allow(clippy::too_many_arguments)]
fn chain_with(
    order: &[Step],
    pick: Source,
    masters: Masters,
    model: &str,
    label: &str,
    cat: &AgyCatalog,
    excluded: &BTreeMap<String, Vec<String>>,
    keys: Keys,
) -> Vec<Step> {
    let src = ChainSources {
        order,
        cat,
        excluded,
        cells: &[],
        company: false,
        keys,
    };
    Chain::of(&src, pick, masters, &row_at(model, ""), label)
}

fn chain_of(
    order: &[Step],
    pick: Source,
    masters: Masters,
    model: &str,
    label: &str,
    cat: &AgyCatalog,
    excluded: &BTreeMap<String, Vec<String>>,
) -> Vec<Step> {
    chain_with(order, pick, masters, model, label, cat, excluded, Keys::ALL)
}

fn skipped_of(
    order: &[Step],
    pick: Source,
    masters: Masters,
    model: &str,
    label: &str,
    cat: &AgyCatalog,
    excluded: &BTreeMap<String, Vec<String>>,
) -> Vec<Step> {
    let src = ChainSources {
        order,
        cat,
        excluded,
        cells: &[],
        company: false,
        keys: Keys::ALL,
    };
    Chain::skipped_excluded(&src, pick, masters, &row_at(model, ""), label)
}

#[test]
fn the_default_orders_give_the_six_steps_with_the_claude_api_dropped() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    assert_eq!(
        chain_of(
            &o.plan,
            Source::Order,
            ON,
            "opus",
            "plan",
            &cat,
            &o.excluded
        ),
        [CSUB, GSUB, SUB, API, GAPI]
    );
    assert_eq!(
        chain_of(
            &o.build,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &o.excluded
        ),
        [CSUB, GSUB, SUB, API, GAPI]
    );
}

#[test]
fn a_changed_table_changes_the_chain() {
    let cat = AgyCatalog::fallback("test");
    let none = BTreeMap::new();
    let moved = [GSUB, API, SUB];
    assert_eq!(
        chain_of(&moved, Source::Order, ON, "sonnet", "build", &cat, &none),
        [GSUB, API, SUB]
    );
    let removed = [API, SUB];
    assert_eq!(
        chain_of(&removed, Source::Order, ON, "sonnet", "build", &cat, &none),
        [API, SUB]
    );
    let early = [SUB, API];
    assert_eq!(
        chain_of(&early, Source::Order, ON, "sonnet", "build", &cat, &none),
        [SUB, API]
    );
    let asked = [GSUB, CSUB, SUB, API];
    assert_eq!(
        chain_of(&asked, Source::Order, ON, "sonnet", "build", &cat, &none),
        [GSUB, CSUB, SUB, API]
    );
    let no_credit = Masters {
        api: false,
        agy: true,
    };
    assert_eq!(
        chain_of(
            &asked,
            Source::Order,
            no_credit,
            "sonnet",
            "build",
            &cat,
            &none
        ),
        [GSUB, CSUB, SUB]
    );
    assert_eq!(
        chain_of(&[API], Source::Order, ON, "sonnet", "build", &cat, &none),
        [API, SUB]
    );
}

#[test]
fn a_pick_holds_the_row() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let pick = |pick: Source| chain_of(&o.build, pick, ON, "sonnet", "build", &cat, &o.excluded);
    assert_eq!(pick(Source::Order), [CSUB, GSUB, SUB, API, GAPI]);
    assert_eq!(pick(Source::Subscription), [SUB]);
    assert_eq!(pick(Source::Api), [API, SUB]);
    assert_eq!(pick(Source::Antigravity), [CSUB, GSUB, GAPI, SUB]);
    let bare = [SUB];
    assert_eq!(
        chain_of(&bare, Source::Api, ON, "sonnet", "build", &cat, &o.excluded),
        [API, SUB]
    );
    assert_eq!(
        chain_of(
            &bare,
            Source::Antigravity,
            ON,
            "sonnet",
            "build",
            &cat,
            &o.excluded
        ),
        [SUB]
    );
}

#[test]
fn a_switch_off_drops_its_steps() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let chain = |masters: Masters, pick: Source, model: &str| {
        chain_of(&o.build, pick, masters, model, "build", &cat, &o.excluded)
    };
    let no_api = Masters {
        api: false,
        agy: true,
    };
    let no_agy = Masters {
        api: true,
        agy: false,
    };
    let none = Masters {
        api: false,
        agy: false,
    };
    assert_eq!(
        chain(no_api, Source::Order, "sonnet"),
        [CSUB, GSUB, SUB, GAPI]
    );
    assert_eq!(chain(no_agy, Source::Order, "sonnet"), [SUB, API]);
    assert_eq!(chain(none, Source::Order, "sonnet"), [SUB]);
    assert_eq!(chain(no_api, Source::Api, "sonnet"), [SUB]);
    assert_eq!(
        chain(ON, Source::Order, "fable"),
        [GSUB, SUB, API, GAPI],
        "agy lists no Fable"
    );
    assert_eq!(chain(ON, Source::Antigravity, "fable"), [GSUB, GAPI, SUB]);
}

#[test]
fn a_job_on_order_follows_its_stage() {
    assert_eq!(
        ["docsweep", "groom", "doctor", "triage", "finder"].map(Chain::stage),
        ["build", "plan", "plan", "plan", "plan"]
    );
    assert_eq!(
        ["plan", "review", "build", "fix", "rebase", "retry"].map(Chain::stage),
        ["plan", "plan", "build", "build", "build", "build"]
    );
    assert_eq!(
        [
            Chain::claude_model("plan"),
            Chain::claude_model("docsweep"),
            Chain::claude_model("triage")
        ],
        ["opus", "sonnet", "opus"]
    );
    let mut o = Orders::defaults();
    o.plan = vec![API, SUB];
    let cat = AgyCatalog::fallback("test");
    let of = |key: &str| {
        chain_of(
            o.of(Chain::stage(key)),
            Source::Order,
            ON,
            "sonnet",
            key,
            &cat,
            &o.excluded,
        )
    };
    assert_eq!(of("docsweep"), [CSUB, GSUB, SUB, API, GAPI]);
    for key in ["groom", "doctor", "triage"] {
        assert_eq!(of(key), [API, SUB], "{key}");
    }
}

#[test]
fn a_gemini_job_starts_on_its_own_step_and_goes_on_with_the_chain() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let on = |pick: Source, label: &str| {
        chain_of(
            o.of(Chain::stage(label)),
            pick,
            ON,
            FLASH,
            label,
            &cat,
            &o.excluded,
        )
    };
    assert_eq!(on(Source::Antigravity, "docsweep"), [GSUB, CSUB, GAPI, SUB]);
    assert_eq!(on(Source::Order, "triage"), [GSUB, CSUB, SUB, API, GAPI]);
    assert_eq!(on(Source::Order, "groom"), [CSUB, GSUB, SUB, API, GAPI]);
    assert_eq!(on(Source::Subscription, "docsweep"), [SUB]);
    assert_eq!(Chain::first(&[API, GSUB, SUB], |step| *step == GSUB), GSUB);
    assert_eq!(Chain::first(&[API, GSUB, SUB], |_| false), SUB);
}

#[test]
fn a_step_whose_pool_agy_does_not_list_is_skipped_when_the_list_was_read() {
    let list = r#"{"at":1,"err":"","models":[{"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":[]}]}"#;
    let cat = agy::cached(Some(list));
    let none = BTreeMap::new();
    let o = Orders::defaults();
    assert_eq!(
        chain_of(&o.build, Source::Order, ON, "sonnet", "build", &cat, &none),
        [SUB, API],
        "neither a Claude model nor Neon is listed"
    );
    assert_eq!(
        chain_of(&o.build, Source::Order, ON, FLASH, "docsweep", &cat, &none),
        [GSUB, SUB, API, GAPI],
        "no Claude model is listed, Flash is"
    );
    let unread = AgyCatalog::fallback("no list");
    assert_eq!(
        chain_of(
            &o.build,
            Source::Order,
            ON,
            "gemini-9-nova",
            "docsweep",
            &unread,
            &none
        ),
        [GSUB, CSUB, SUB, API, GAPI],
        "an unread list lists every model"
    );
    let orchestrator = chain_of(
        &o.build,
        Source::Order,
        ON,
        "gemini-pro-orchestrator-g1-pro",
        "docsweep",
        &unread,
        &none,
    );
    assert!(
        !orchestrator.contains(&GSUB) && !orchestrator.contains(&GAPI),
        "an orchestrator is never offered: {orchestrator:?}"
    );
}

#[test]
fn a_claude_model_the_list_names_is_the_claude_step_and_others_are_skipped() {
    let list = r#"{"at":1,"err":"","models":[{"value":"claude-sonnet-5-5","name":"Claude Sonnet 5.5","efforts":[]},{"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":[]}]}"#;
    let cat = agy::cached(Some(list));
    let none = BTreeMap::new();
    let order = [CSUB, GSUB, SUB];
    let on =
        |model: &str, label: &str| chain_of(&order, Source::Order, ON, model, label, &cat, &none);
    assert_eq!(on("sonnet", "build"), [CSUB, SUB]);
    assert_eq!(on("opus", "plan"), [SUB], "Opus is not listed");
    assert_eq!(on(FLASH, "docsweep"), [GSUB, CSUB, SUB]);
}

#[test]
fn an_excluded_model_is_dropped_and_reported_by_skipped_excluded() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    assert_eq!(
        chain_of(
            &o.build,
            Source::Antigravity,
            ON,
            "gemini-4-hydrogen",
            "docsweep",
            &cat,
            &o.excluded
        ),
        [CSUB, SUB]
    );
    assert_eq!(
        skipped_of(
            &o.build,
            Source::Antigravity,
            ON,
            "gemini-4-hydrogen",
            "docsweep",
            &cat,
            &o.excluded
        ),
        [GSUB, GAPI]
    );
    assert_eq!(
        skipped_of(
            &o.build,
            Source::Order,
            Masters {
                api: true,
                agy: false
            },
            "gemini-4-hydrogen",
            "docsweep",
            &cat,
            &o.excluded
        ),
        []
    );
    let api_ex = BTreeMap::from([("api".to_string(), vec!["sonnet".to_string()])]);
    assert_eq!(
        chain_of(
            &o.build,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &api_ex
        ),
        [CSUB, GSUB, SUB, GAPI]
    );
    assert_eq!(
        skipped_of(
            &o.build,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &api_ex
        ),
        [API]
    );
    let neon_ex = BTreeMap::from([("antigravity".to_string(), vec![NEON.to_string()])]);
    assert_eq!(
        chain_of(
            &o.build,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &neon_ex
        ),
        [CSUB, SUB, API]
    );
    assert_eq!(
        skipped_of(
            &o.build,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &neon_ex
        ),
        [GSUB, GAPI]
    );
    let claude_ex = BTreeMap::from([(
        "antigravity".to_string(),
        vec!["claude-sonnet-5-5".to_string()],
    )]);
    assert_eq!(
        skipped_of(
            &o.build,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &claude_ex
        ),
        [CSUB]
    );
}

#[test]
fn an_excluded_subscription_model_is_dropped_and_does_not_truncate() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let sub_ex = BTreeMap::from([("subscription".to_string(), vec!["sonnet".to_string()])]);
    assert_eq!(
        chain_of(
            &o.build,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &sub_ex
        ),
        [CSUB, GSUB, API, GAPI]
    );
    assert_eq!(
        skipped_of(
            &o.build,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &sub_ex
        ),
        [SUB]
    );
    let sub_first = [SUB, API];
    assert_eq!(
        chain_of(
            &sub_first,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &sub_ex
        ),
        [API]
    );
    assert_eq!(
        skipped_of(
            &sub_first,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &sub_ex
        ),
        [SUB]
    );
    assert_eq!(
        chain_of(
            &o.build,
            Source::Subscription,
            ON,
            "sonnet",
            "build",
            &cat,
            &sub_ex
        ),
        []
    );
    assert_eq!(
        chain_of(&o.plan, Source::Order, ON, "opus", "plan", &cat, &sub_ex),
        [CSUB, GSUB, SUB, API, GAPI]
    );
}

#[test]
fn an_excluded_claude_alias_also_drops_full_claude_model_ids() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let sub_ex = BTreeMap::from([("subscription".to_string(), vec!["opus".to_string()])]);
    assert_eq!(
        chain_of(
            &o.plan,
            Source::Antigravity,
            ON,
            "claude-opus-5-5",
            "doctor",
            &cat,
            &sub_ex
        ),
        [CSUB, GSUB, GAPI]
    );
    assert_eq!(
        skipped_of(
            &o.plan,
            Source::Antigravity,
            ON,
            "claude-opus-5-5",
            "doctor",
            &cat,
            &sub_ex
        ),
        [SUB]
    );
    let api_ex = BTreeMap::from([("api".to_string(), vec!["opus".to_string()])]);
    assert_eq!(
        chain_of(
            &o.plan,
            Source::Order,
            ON,
            "claude-opus-5-5",
            "doctor",
            &cat,
            &api_ex
        ),
        [CSUB, GSUB, SUB, GAPI]
    );
    assert_eq!(
        skipped_of(
            &o.plan,
            Source::Order,
            ON,
            "claude-opus-5-5",
            "doctor",
            &cat,
            &api_ex
        ),
        [API]
    );
    let sonnet_ex = BTreeMap::from([("subscription".to_string(), vec!["sonnet".to_string()])]);
    assert_eq!(
        chain_of(
            &o.build,
            Source::Antigravity,
            ON,
            "claude-sonnet-5-5",
            "docsweep",
            &cat,
            &sonnet_ex
        ),
        [CSUB, GSUB, GAPI]
    );
    assert_eq!(
        skipped_of(
            &o.build,
            Source::Antigravity,
            ON,
            "claude-sonnet-5-5",
            "docsweep",
            &cat,
            &sonnet_ex
        ),
        [SUB]
    );
}

#[test]
fn a_step_rests_by_its_own_sources_file_and_an_old_file_holds_no_step_back() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("chain-key-rest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let now = jiff::Timestamp::now();
    let step = GSUB;
    let ready = || Chain::ready(&step, &dir, now);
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
        Chain::ready(&Step::Subscription, &dir, now),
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
fn a_step_takes_the_cell_of_its_own_source() {
    let cat = AgyCatalog::fallback("test");
    let excluded = BTreeMap::new();
    let cells = [
        (CSUB, row_at("claude-opus-5-5", "high")),
        (GSUB, row_at(NEON, "medium")),
        (SUB, row_at("sonnet", "low")),
        (CAPI, row_at("sonnet", "low")),
    ];
    let src = ChainSources {
        order: &[],
        cat: &cat,
        excluded: &excluded,
        cells: &cells,
        company: false,
        keys: Keys::ALL,
    };
    let base = Settings {
        model: "opus".into(),
        effort: "max".into(),
        flows: "on".into(),
    };
    let at = |step: Step| {
        let got = Chain::step_level(&step, &base, "build", &src);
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
        expect(NEON, "max"),
        "a Claude base and no cell: Neon at the base effort"
    );
}

#[test]
fn a_gemini_base_gives_the_stage_claude_model_to_the_claude_steps() {
    let cat = AgyCatalog::fallback("test");
    let excluded = BTreeMap::new();
    let src = ChainSources {
        order: &[],
        cat: &cat,
        excluded: &excluded,
        cells: &[],
        company: false,
        keys: Keys::ALL,
    };
    let mapped = |step: &Step, model: &str, effort: &str, stage: &str| {
        let got = Chain::step_level(step, &row_at(model, effort), stage, &src);
        (got.model, got.effort)
    };
    for step in [API, SUB] {
        assert_eq!(
            mapped(&step, "sonnet", "high", "build"),
            ("sonnet".into(), "high".into())
        );
        assert_eq!(
            mapped(&step, NEON, "high", "triage"),
            ("opus".into(), "high".into())
        );
        assert_eq!(
            mapped(&step, NEON, "low", "docsweep"),
            ("sonnet".into(), "low".into())
        );
    }
    assert_eq!(
        mapped(&CSUB, FLASH, "low", "triage"),
        ("claude-opus-5-5".into(), "low".into()),
        "a Gemini row's Claude step is the stage's Claude model"
    );
    assert_eq!(
        mapped(&GSUB, FLASH, "low", "triage"),
        (FLASH.into(), "low".into()),
        "a Gemini row keeps its own model on a Gemini step"
    );
}

#[test]
fn a_gemini_base_never_maps_to_fable_and_exclusions_check_the_mapped_model() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let plan = ChainSources {
        order: &o.plan,
        cat: &cat,
        excluded: &o.excluded,
        cells: &[],
        company: false,
        keys: Keys::ALL,
    };
    let neon_xhigh = row_at(NEON, "xhigh");
    assert_eq!(
        Chain::of(&plan, Source::Order, ON, &neon_xhigh, "triage"),
        [GSUB, CSUB, SUB, API, GAPI]
    );
    assert_eq!(
        Chain::skipped_excluded(&plan, Source::Order, ON, &neon_xhigh, "triage"),
        []
    );

    let neon_high = row_at(NEON, "high");
    for excluded_name in ["opus", "claude-opus-5-5"] {
        let sub_ex =
            BTreeMap::from([("subscription".to_string(), vec![excluded_name.to_string()])]);
        let src = ChainSources {
            order: &o.plan,
            cat: &cat,
            excluded: &sub_ex,
            cells: &[],
            company: false,
            keys: Keys::ALL,
        };
        assert_eq!(
            Chain::of(&src, Source::Order, ON, &neon_high, "triage"),
            [GSUB, CSUB, API, GAPI]
        );
        assert_eq!(
            Chain::skipped_excluded(&src, Source::Order, ON, &neon_high, "triage"),
            [SUB]
        );
    }
    let sonnet_ex = BTreeMap::from([
        ("api".to_string(), vec!["sonnet".to_string()]),
        ("subscription".to_string(), vec!["sonnet".to_string()]),
    ]);
    let src_sonnet = ChainSources {
        order: &o.plan,
        cat: &cat,
        excluded: &sonnet_ex,
        cells: &[],
        company: false,
        keys: Keys::ALL,
    };
    assert_eq!(
        Chain::of(&src_sonnet, Source::Order, ON, &neon_high, "triage"),
        [GSUB, CSUB, SUB, API, GAPI]
    );
    assert_eq!(
        Chain::skipped_excluded(&src_sonnet, Source::Order, ON, &neon_high, "triage"),
        []
    );
}

#[test]
fn no_key_or_a_company_prompt_drops_the_steps_that_need_them() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let chain =
        |company: bool, keys: Keys, pick: Source, masters: Masters, model: &str, label: &str| {
            let order = o.of(Chain::stage(label));
            let src = ChainSources {
                order,
                cat: &cat,
                excluded: &o.excluded,
                cells: &[],
                company,
                keys,
            };
            Chain::of(&src, pick, masters, &row_at(model, ""), label)
        };
    assert_eq!(
        chain(false, Keys::ALL, Source::Order, ON, "sonnet", "build"),
        [CSUB, GSUB, SUB, API, GAPI]
    );
    assert_eq!(
        chain(
            false,
            Keys {
                gemini: false,
                claude: true
            },
            Source::Order,
            ON,
            "sonnet",
            "build"
        ),
        [CSUB, GSUB, SUB, API],
        "no Gemini key drops only the Gemini API step"
    );
    assert_eq!(
        chain(true, Keys::ALL, Source::Order, ON, "sonnet", "build"),
        [SUB, API],
        "company data"
    );
    assert_eq!(
        chain(true, Keys::ALL, Source::Antigravity, ON, "sonnet", "build"),
        [SUB]
    );
    assert_eq!(
        chain(
            false,
            Keys::default(),
            Source::Antigravity,
            ON,
            "sonnet",
            "build"
        ),
        [CSUB, GSUB, SUB]
    );
    assert_eq!(
        chain(true, Keys::ALL, Source::Order, ON, FLASH, "docsweep"),
        [SUB, API],
        "a job on Gemini too"
    );
    assert_eq!(
        chain(
            false,
            Keys::ALL,
            Source::Order,
            Masters {
                api: true,
                agy: false
            },
            "sonnet",
            "build"
        ),
        [SUB, API]
    );
    assert!(
        !chain(false, Keys::ALL, Source::Order, ON, "sonnet", "build").contains(&CAPI),
        "the Claude API step is dropped while agy takes no Claude key"
    );
}

#[test]
fn a_prompt_with_a_company_ticket_gives_a_build_chain_with_no_antigravity_step_and_another_gives_one(
) {
    let home = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("chain-company-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".pr-watch")).unwrap();
    std::fs::write(home.join(".pr-watch/config.json"), r#"{"repos":[{"name":"orders","repo":"acme/acme-orders"}],"github_host":"git.acme.test","jira_site":"https://acme.atlassian.test","jira_team":"KEY-team","tickets_dir":"~/tickets"}"#).unwrap();
    let company = Company::read(&home);
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let build = |prompt: &str| {
        let src = ChainSources {
            order: &o.build,
            cat: &cat,
            excluded: &o.excluded,
            cells: &[],
            company: company.names(prompt),
            keys: Keys::ALL,
        };
        Chain::of(
            &src,
            Source::Order,
            ON,
            &row_at("sonnet", "medium"),
            "build",
        )
    };
    assert_eq!(build("Fix KEY-1234, the list of orders."), [SUB, API]);
    assert_eq!(
        build("Make the board's row 22 px high."),
        [CSUB, GSUB, SUB, API, GAPI]
    );
}

#[test]
fn unlisted_claude_step_drops_and_reports_via_skipped_unlisted() {
    let order = [CSUB, SUB];
    let excluded = BTreeMap::new();
    let with_claude = AgyCatalog::from_models(
        "gemini-4-neon-high\tGemini 4 Neon (High)\nclaude-opus-5-5-high\tClaude Opus 5.5 (High)\n",
    )
    .unwrap();
    let src_with = ChainSources {
        order: &order,
        cat: &with_claude,
        excluded: &excluded,
        cells: &[],
        company: false,
        keys: Keys::ALL,
    };
    let steps = Chain::of(
        &src_with,
        Source::Order,
        ON,
        &row_at("opus", "high"),
        "plan",
    );
    assert_eq!(steps.first().copied(), Some(CSUB));
    assert_eq!(
        Chain::skipped_unlisted(
            &src_with,
            Source::Order,
            ON,
            &row_at("opus", "high"),
            "plan"
        ),
        []
    );
    let gemini_only =
        AgyCatalog::from_models("gemini-4-neon-high\tGemini 4 Neon (High)\n").unwrap();
    let src_without = ChainSources {
        cat: &gemini_only,
        ..src_with
    };
    let steps_without = Chain::of(
        &src_without,
        Source::Order,
        ON,
        &row_at("opus", "high"),
        "plan",
    );
    assert!(!steps_without.contains(&CSUB));
    assert_eq!(
        Chain::skipped_unlisted(
            &src_without,
            Source::Order,
            ON,
            &row_at("opus", "high"),
            "plan",
        ),
        [(CSUB, "opus".to_string())]
    );
}
