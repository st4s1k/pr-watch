use prw_dev::reader::agy::{self, AgyCatalog};
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{EqualRow, EqualSide, Orders, Step};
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
const ARGON: &str = "gemini-4-argon";

fn agy(model: &str) -> Step {
    Step::Agy(model.into())
}

fn row_at(model: &str, effort: &str) -> Settings {
    Settings {
        model: model.into(),
        effort: effort.into(),
        flows: "off".into(),
    }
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
    let equal = Orders::default_equal();
    let src = ChainSources {
        order,
        cat,
        excluded,
        equal: &equal,
        company: false,
        keyed: true,
    };
    Chain::of(&src, pick, masters, &row_at(model, ""), label)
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
    let equal = Orders::default_equal();
    let src = ChainSources {
        order,
        cat,
        excluded,
        equal: &equal,
        company: false,
        keyed: true,
    };
    Chain::skipped_excluded(&src, pick, masters, &row_at(model, ""), label)
}

#[test]
fn the_default_orders_give_todays_chains() {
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
        [Step::Api, Step::Subscription]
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
        [Step::Api, agy(NEON), Step::Subscription]
    );
}

#[test]
fn a_changed_table_changes_the_chain() {
    let cat = AgyCatalog::fallback("test");
    let none = BTreeMap::new();
    let moved = [agy(NEON), Step::Api, Step::Subscription];
    assert_eq!(
        chain_of(&moved, Source::Order, ON, "sonnet", "build", &cat, &none),
        [agy(NEON), Step::Api, Step::Subscription]
    );
    let removed = [Step::Api, Step::Subscription];
    assert_eq!(
        chain_of(&removed, Source::Order, ON, "sonnet", "build", &cat, &none),
        [Step::Api, Step::Subscription]
    );
    let new = [Step::Api, agy("gemini-3.8-flash"), Step::Subscription];
    assert_eq!(
        chain_of(&new, Source::Order, ON, "sonnet", "build", &cat, &none),
        [Step::Api, agy("gemini-3.8-flash"), Step::Subscription]
    );
    let early = [Step::Subscription, Step::Api];
    assert_eq!(
        chain_of(&early, Source::Order, ON, "sonnet", "build", &cat, &none),
        [Step::Subscription, Step::Api]
    );
    let asked = [agy(NEON), agy(ARGON), Step::Subscription, Step::Api];
    assert_eq!(
        chain_of(&asked, Source::Order, ON, "sonnet", "build", &cat, &none),
        [agy(NEON), agy(ARGON), Step::Subscription, Step::Api]
    );
    assert_eq!(
        chain_of(
            &asked,
            Source::Order,
            Masters {
                api: false,
                agy: true
            },
            "sonnet",
            "build",
            &cat,
            &none
        ),
        [agy(NEON), agy(ARGON), Step::Subscription]
    );
    assert_eq!(
        chain_of(
            &[Step::Api],
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &none
        ),
        [Step::Api, Step::Subscription]
    );
}

#[test]
fn a_pick_holds_the_row() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let pick = |pick: Source| chain_of(&o.build, pick, ON, "sonnet", "build", &cat, &o.excluded);
    assert_eq!(
        pick(Source::Order),
        [Step::Api, agy(NEON), Step::Subscription]
    );
    assert_eq!(pick(Source::Subscription), [Step::Subscription]);
    assert_eq!(pick(Source::Api), [Step::Api, Step::Subscription]);
    assert_eq!(pick(Source::Antigravity), [agy(NEON), Step::Subscription]);
    let bare = [Step::Subscription];
    assert_eq!(
        chain_of(&bare, Source::Api, ON, "sonnet", "build", &cat, &o.excluded),
        [Step::Api, Step::Subscription]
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
        [Step::Subscription]
    );
    assert_eq!(
        chain_of(
            &o.plan,
            Source::Antigravity,
            ON,
            "opus",
            "plan",
            &cat,
            &o.excluded
        ),
        [Step::Subscription]
    );
}

#[test]
fn a_switch_off_drops_its_steps() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let chain = |masters: Masters, pick: Source, model: &str| {
        chain_of(&o.build, pick, masters, model, "build", &cat, &o.excluded)
    };
    assert_eq!(
        chain(
            Masters {
                api: false,
                agy: true
            },
            Source::Order,
            "sonnet"
        ),
        [agy(NEON), Step::Subscription]
    );
    assert_eq!(
        chain(
            Masters {
                api: true,
                agy: false
            },
            Source::Order,
            "sonnet"
        ),
        [Step::Api, Step::Subscription]
    );
    assert_eq!(
        chain(
            Masters {
                api: false,
                agy: false
            },
            Source::Order,
            "sonnet"
        ),
        [Step::Subscription]
    );
    assert_eq!(
        chain(
            Masters {
                api: false,
                agy: true
            },
            Source::Api,
            "sonnet"
        ),
        [Step::Subscription]
    );
    assert_eq!(
        chain(ON, Source::Order, "fable"),
        [Step::Api, agy(NEON), Step::Subscription]
    );
    assert_eq!(
        chain(ON, Source::Antigravity, "fable"),
        [agy(NEON), Step::Subscription]
    );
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
    let o = Orders::defaults();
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
    assert_eq!(of("docsweep"), [Step::Api, agy(NEON), Step::Subscription]);
    for key in ["groom", "doctor", "triage"] {
        assert_eq!(of(key), [Step::Api, Step::Subscription], "{key}");
    }
}

#[test]
fn a_gemini_job_starts_on_its_model_and_goes_on_with_the_chain() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let flash = "gemini-3.8-flash";
    let on = |pick: Source, label: &str| {
        chain_of(
            o.of(Chain::stage(label)),
            pick,
            ON,
            flash,
            label,
            &cat,
            &o.excluded,
        )
    };
    assert_eq!(
        on(Source::Antigravity, "docsweep"),
        [agy(flash), agy(NEON), Step::Subscription]
    );
    assert_eq!(
        on(Source::Order, "triage"),
        [agy(flash), Step::Api, Step::Subscription]
    );
    assert_eq!(on(Source::Order, "groom"), [Step::Api, Step::Subscription]);
    assert_eq!(on(Source::Subscription, "docsweep"), [Step::Subscription]);
    assert_eq!(
        Chain::first(&[Step::Api, agy(NEON), Step::Subscription], |step| *step
            == agy(NEON)),
        agy(NEON)
    );
    assert_eq!(
        Chain::first(&[Step::Api, agy(NEON), Step::Subscription], |_| false),
        Step::Subscription
    );
}

#[test]
fn an_unlisted_agy_model_is_skipped_when_the_list_was_read() {
    let list = r#"{"at":1,"err":"","models":[{"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":[]}]}"#;
    let cat = agy::cached(Some(list), true);
    let none = BTreeMap::new();
    let order = [
        Step::Api,
        agy("gemini-9-nova"),
        agy("gemini-3.8-flash"),
        agy("claude"),
        Step::Subscription,
    ];
    assert_eq!(
        chain_of(&order, Source::Order, ON, "sonnet", "build", &cat, &none),
        [Step::Api, agy("gemini-3.8-flash"), Step::Subscription]
    );
    assert_eq!(
        chain_of(
            &order,
            Source::Antigravity,
            ON,
            "sonnet",
            "build",
            &cat,
            &none
        ),
        [agy("gemini-3.8-flash"), Step::Subscription]
    );
    let unread = AgyCatalog::fallback("no list");
    assert_eq!(
        chain_of(&order, Source::Order, ON, "sonnet", "build", &unread, &none),
        [
            Step::Api,
            agy("gemini-9-nova"),
            agy("gemini-3.8-flash"),
            Step::Subscription
        ],
        "a Claude step is never listed"
    );
    let plain = [Step::Api, Step::Subscription];
    assert_eq!(
        chain_of(
            &plain,
            Source::Order,
            ON,
            "gemini-9-nova",
            "triage",
            &cat,
            &none
        ),
        [Step::Api, Step::Subscription]
    );
    assert_eq!(
        chain_of(
            &plain,
            Source::Antigravity,
            ON,
            "gemini-9-nova",
            "docsweep",
            &cat,
            &none
        ),
        [Step::Subscription]
    );
    assert_eq!(
        chain_of(
            &plain,
            Source::Order,
            ON,
            "gemini-3.8-flash",
            "triage",
            &cat,
            &none
        ),
        [agy("gemini-3.8-flash"), Step::Api, Step::Subscription]
    );
    assert_eq!(
        chain_of(
            &plain,
            Source::Antigravity,
            ON,
            "gemini-9-nova",
            "docsweep",
            &unread,
            &none
        ),
        [agy("gemini-9-nova"), Step::Subscription]
    );
    let orchestrator = [agy("gemini-pro-orchestrator-g1-pro"), Step::Subscription];
    assert_eq!(
        chain_of(
            &orchestrator,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &unread,
            &none
        ),
        [Step::Subscription]
    );
}

#[test]
fn a_claude_model_step_runs_on_the_sign_in_and_is_skipped_on_the_key() {
    let list = r#"{"at":1,"err":"","models":[{"value":"claude-sonnet-5-5","name":"Claude Sonnet 5.5","efforts":[]},{"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":[]}]}"#;
    let none = BTreeMap::new();
    let order = [
        Step::Api,
        agy("claude-sonnet-5-5"),
        agy("gemini-3.8-flash"),
        Step::Subscription,
    ];
    let on = |cat: &AgyCatalog| chain_of(&order, Source::Order, ON, "sonnet", "build", cat, &none);
    assert_eq!(on(&agy::cached(Some(list), false)), order);
    assert_eq!(
        on(&agy::cached(Some(list), true)),
        [Step::Api, agy("gemini-3.8-flash"), Step::Subscription]
    );
    assert_eq!(on(&AgyCatalog::fallback("no list")), order);
    assert_eq!(
        on(&AgyCatalog::fallback("no list").for_key(true)),
        [Step::Api, agy("gemini-3.8-flash"), Step::Subscription]
    );
}

#[test]
fn an_excluded_model_is_dropped_and_reported_by_skipped_excluded() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let with_hydrogen = [Step::Api, agy("gemini-4-hydrogen"), Step::Subscription];
    assert_eq!(
        chain_of(
            &with_hydrogen,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &o.excluded
        ),
        [Step::Api, Step::Subscription]
    );
    assert_eq!(
        skipped_of(
            &with_hydrogen,
            Source::Order,
            ON,
            "sonnet",
            "build",
            &cat,
            &o.excluded
        ),
        [agy("gemini-4-hydrogen")]
    );
    assert_eq!(
        skipped_of(
            &with_hydrogen,
            Source::Order,
            Masters {
                api: true,
                agy: false
            },
            "sonnet",
            "build",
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
        [agy(NEON), Step::Subscription]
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
        [Step::Api]
    );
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
        [agy(NEON), Step::Subscription]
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
        [agy("gemini-4-hydrogen")]
    );
    assert_eq!(
        chain_of(
            &o.plan,
            Source::Order,
            ON,
            "gemini-4-hydrogen",
            "triage",
            &cat,
            &o.excluded
        ),
        [Step::Api, Step::Subscription]
    );
    assert_eq!(
        skipped_of(
            &o.plan,
            Source::Order,
            ON,
            "gemini-4-hydrogen",
            "triage",
            &cat,
            &o.excluded
        ),
        [agy("gemini-4-hydrogen")]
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
        [Step::Api, agy(NEON)]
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
        [Step::Subscription]
    );
    let sub_first = [Step::Subscription, Step::Api];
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
        [Step::Api]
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
        [Step::Subscription]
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
        [Step::Api, Step::Subscription]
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
        []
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
        [Step::Subscription]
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
        [Step::Subscription]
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
        [Step::Api]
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
        [agy(NEON)]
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
        [Step::Subscription]
    );
    assert_eq!(
        chain_of(
            &o.plan,
            Source::Antigravity,
            ON,
            "claude-sonnet-5-5",
            "doctor",
            &cat,
            &sub_ex
        ),
        [Step::Subscription]
    );
}

#[test]
fn the_key_rests_by_its_own_file_and_an_old_pool_file_holds_no_step_back() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("chain-key-rest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let now = jiff::Timestamp::now();
    let step = agy(NEON);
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
    ] {
        holds(old, now.as_second() + 3600);
        assert!(ready(), "{old} holds no step back");
    }
    holds("antigravity-key-until", now.as_second() + 3600);
    assert!(!ready(), "the key rests");
    holds("antigravity-key-until", now.as_second() - 60);
    assert!(ready(), "the rest is over");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn equal_levels_map_fallback_model_and_effort() {
    let equal = Orders::default_equal();
    let s = |model: &str, effort: &str| Settings {
        model: model.into(),
        effort: effort.into(),
        flows: "off".into(),
    };
    let mapped = |step: &Step, model: &str, effort: &str, stage: &str| {
        let got = Chain::step_level(step, &s(model, effort), stage, &equal);
        (got.model, got.effort)
    };
    assert_eq!(
        mapped(&agy(NEON), "sonnet", "high", "build"),
        (NEON.into(), "low".into())
    );
    assert_eq!(
        mapped(&agy(NEON), "opus", "xhigh", "build"),
        (NEON.into(), "high".into())
    );
    assert_eq!(
        mapped(&agy(NEON), "fable", "high", "build"),
        (NEON.into(), "xhigh".into())
    );
    assert_eq!(
        mapped(&agy(NEON), "claude-sonnet-5-5", "high", "build"),
        (NEON.into(), "low".into())
    );
    assert_eq!(
        mapped(&agy(NEON), "claude-opus-5-5", "xhigh", "build"),
        (NEON.into(), "high".into())
    );
    let full_id_row = [EqualRow {
        from: EqualSide::new("claude-sonnet-5-5", "high"),
        to: EqualSide::new(NEON, "low"),
    }];
    assert_eq!(
        Chain::step_level(&agy(NEON), &s("sonnet", "high"), "build", &full_id_row).effort,
        "low"
    );
    for step in [Step::Api, Step::Subscription] {
        assert_eq!(
            mapped(&step, "sonnet", "high", "build"),
            ("sonnet".into(), "high".into())
        );
    }
    for step in [Step::Api, Step::Subscription] {
        assert_eq!(
            mapped(&step, NEON, "high", "triage"),
            ("opus".into(), "xhigh".into())
        );
        assert_eq!(
            mapped(&step, NEON, "medium", "triage"),
            ("opus".into(), "medium".into())
        );
        assert_eq!(
            mapped(&step, NEON, "low", "docsweep"),
            ("sonnet".into(), "low".into())
        );
        assert_eq!(
            mapped(&step, NEON, "xhigh", "triage"),
            ("opus".into(), "xhigh".into())
        );
        assert_eq!(
            mapped(&step, NEON, "xhigh", "docsweep"),
            ("sonnet".into(), "xhigh".into())
        );
    }
    assert_eq!(
        mapped(&agy(NEON), "opus", "low", "build"),
        (NEON.into(), "low".into())
    );
    assert_eq!(
        mapped(&Step::Subscription, "gemini-3.8-flash", "high", "docsweep"),
        ("sonnet".into(), "high".into())
    );
    assert_eq!(
        mapped(&Step::Subscription, "gemini-3.8-flash", "high", "triage"),
        ("opus".into(), "high".into())
    );
}

#[test]
fn equal_mapped_claude_never_fable_and_exclusions_check_mapped_model() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let plan = ChainSources {
        order: &o.plan,
        cat: &cat,
        excluded: &o.excluded,
        equal: &o.equal,
        company: false,
        keyed: true,
    };
    let neon_xhigh = row_at(NEON, "xhigh");
    assert_eq!(
        Chain::of(&plan, Source::Order, ON, &neon_xhigh, "triage"),
        [agy(NEON), Step::Api, Step::Subscription]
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
            equal: &o.equal,
            company: false,
            keyed: true,
        };
        assert_eq!(
            Chain::of(&src, Source::Order, ON, &neon_high, "triage"),
            [agy(NEON), Step::Api]
        );
        assert_eq!(
            Chain::skipped_excluded(&src, Source::Order, ON, &neon_high, "triage"),
            [Step::Subscription]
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
        equal: &o.equal,
        company: false,
        keyed: true,
    };
    assert_eq!(
        Chain::of(&src_sonnet, Source::Order, ON, &neon_high, "triage"),
        [agy(NEON), Step::Api, Step::Subscription]
    );
    assert_eq!(
        Chain::skipped_excluded(&src_sonnet, Source::Order, ON, &neon_high, "triage"),
        []
    );
}

#[test]
fn no_key_or_a_company_prompt_drops_every_antigravity_step() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let chain =
        |company: bool, keyed: bool, pick: Source, masters: Masters, model: &str, label: &str| {
            let order = o.of(Chain::stage(label));
            let src = ChainSources {
                order,
                cat: &cat,
                excluded: &o.excluded,
                equal: &o.equal,
                company,
                keyed,
            };
            Chain::of(&src, pick, masters, &row_at(model, ""), label)
        };
    assert_eq!(
        chain(false, true, Source::Order, ON, "sonnet", "build"),
        [Step::Api, agy(NEON), Step::Subscription]
    );
    assert_eq!(
        chain(false, false, Source::Order, ON, "sonnet", "build"),
        [Step::Api, Step::Subscription],
        "no key"
    );
    assert_eq!(
        chain(true, true, Source::Order, ON, "sonnet", "build"),
        [Step::Api, Step::Subscription],
        "company data"
    );
    assert_eq!(
        chain(true, true, Source::Antigravity, ON, "sonnet", "build"),
        [Step::Subscription]
    );
    assert_eq!(
        chain(false, false, Source::Antigravity, ON, "sonnet", "build"),
        [Step::Subscription]
    );
    assert_eq!(
        chain(
            true,
            true,
            Source::Order,
            ON,
            "gemini-3.8-flash",
            "docsweep"
        ),
        [Step::Api, Step::Subscription],
        "a job on Gemini too"
    );
    assert_eq!(
        chain(
            false,
            false,
            Source::Order,
            ON,
            "gemini-3.8-flash",
            "triage"
        ),
        [Step::Api, Step::Subscription]
    );
    assert_eq!(
        chain(
            false,
            true,
            Source::Order,
            Masters {
                api: true,
                agy: false
            },
            "sonnet",
            "build"
        ),
        [Step::Api, Step::Subscription]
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
            equal: &o.equal,
            company: company.names(prompt),
            keyed: true,
        };
        Chain::of(
            &src,
            Source::Order,
            ON,
            &row_at("sonnet", "medium"),
            "build",
        )
    };
    assert_eq!(
        build("Fix KEY-1234, the list of orders."),
        [Step::Api, Step::Subscription]
    );
    assert_eq!(
        build("Make the board's row 22 px high."),
        [Step::Api, agy(NEON), Step::Subscription]
    );
}
