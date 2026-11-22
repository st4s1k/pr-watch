// The chain of steps one session tries (src/session/chain.rs): from the stage's order, the row's pick, the switches and the
// model. Pure, no world.
use prw_dev::reader::agy::{self, AgyCatalog};
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{EqualRow, EqualSide, Orders, Step};
use prw_dev::session::chain::{Chain, ChainSources};
use prw_dev::session::masters::Masters;
use prw_dev::session::Settings;
use std::collections::BTreeMap;

const ON: Masters = Masters { api: true, agy: true };
const NEON: &str = "gemini-4-neon";
const ARGON: &str = "gemini-4-argon";

fn agy(model: &str) -> Step {
    Step::Agy(model.into())
}

fn row_at(model: &str, effort: &str) -> Settings {
    Settings { model: model.into(), effort: effort.into(), flows: "off".into() }
}

fn chain_of(order: &[Step], pick: Source, masters: Masters, model: &str, label: &str, cat: &AgyCatalog, excluded: &BTreeMap<String, Vec<String>>) -> Vec<Step> {
    let equal = Orders::default_equal();
    let src = ChainSources { order, cat, excluded, equal: &equal };
    Chain::of(&src, pick, masters, &row_at(model, ""), label)
}

fn skipped_of(order: &[Step], pick: Source, masters: Masters, model: &str, label: &str, cat: &AgyCatalog, excluded: &BTreeMap<String, Vec<String>>) -> Vec<Step> {
    let equal = Orders::default_equal();
    let src = ChainSources { order, cat, excluded, equal: &equal };
    Chain::skipped_excluded(&src, pick, masters, &row_at(model, ""), label)
}

#[test]
fn the_default_orders_give_todays_chains() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    assert_eq!(chain_of(&o.plan, Source::Order, ON, "opus", "plan", &cat, &o.excluded), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(chain_of(&o.build, Source::Order, ON, "sonnet", "build", &cat, &o.excluded), [Step::Api, Step::claude(), agy(NEON), agy(ARGON), Step::Subscription]);
}

#[test]
fn a_changed_table_changes_the_chain() {
    let cat = AgyCatalog::fallback("test");
    let none = BTreeMap::new();
    let moved = [Step::claude(), Step::Api, Step::Subscription];
    assert_eq!(chain_of(&moved, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::claude(), Step::Api, Step::Subscription]);
    let removed = [Step::Api, Step::Subscription];
    assert_eq!(chain_of(&removed, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Api, Step::Subscription]);
    let new = [Step::Api, agy("gemini-3.8-flash"), Step::Subscription];
    assert_eq!(chain_of(&new, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Api, agy("gemini-3.8-flash"), Step::Subscription]);
    // the order is kept as written: steps after the subscription stay, and a missing subscription is added last
    let early = [Step::Subscription, Step::Api];
    assert_eq!(chain_of(&early, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Subscription, Step::Api]);
    let asked = [agy(NEON), agy(ARGON), Step::Subscription, Step::Api];
    assert_eq!(chain_of(&asked, Source::Order, ON, "sonnet", "build", &cat, &none), [agy(NEON), agy(ARGON), Step::Subscription, Step::Api]);
    assert_eq!(chain_of(&asked, Source::Order, Masters { api: false, agy: true }, "sonnet", "build", &cat, &none), [agy(NEON), agy(ARGON), Step::Subscription]);
    assert_eq!(chain_of(&[Step::Api], Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Api, Step::Subscription]);
}

#[test]
fn a_pick_holds_the_row() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let pick = |pick: Source| chain_of(&o.build, pick, ON, "sonnet", "build", &cat, &o.excluded);
    assert_eq!(pick(Source::Order), [Step::Api, Step::claude(), agy(NEON), agy(ARGON), Step::Subscription]);
    assert_eq!(pick(Source::Subscription), [Step::Subscription]);
    assert_eq!(pick(Source::Api), [Step::Api, Step::Subscription]);
    assert_eq!(pick(Source::Antigravity), [Step::claude(), agy(NEON), agy(ARGON), Step::Subscription]);
    // a table with no such step: the pick still has its one
    let bare = [Step::Subscription];
    assert_eq!(chain_of(&bare, Source::Api, ON, "sonnet", "build", &cat, &o.excluded), [Step::Api, Step::Subscription]);
    assert_eq!(chain_of(&bare, Source::Antigravity, ON, "sonnet", "build", &cat, &o.excluded), [Step::claude(), Step::Subscription]);
}

#[test]
fn a_switch_off_drops_its_steps() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let chain = |masters: Masters, pick: Source, model: &str| chain_of(&o.build, pick, masters, model, "build", &cat, &o.excluded);
    assert_eq!(chain(Masters { api: false, agy: true }, Source::Order, "sonnet"), [Step::claude(), agy(NEON), agy(ARGON), Step::Subscription]);
    assert_eq!(chain(Masters { api: true, agy: false }, Source::Order, "sonnet"), [Step::Api, Step::Subscription]);
    assert_eq!(chain(Masters { api: false, agy: false }, Source::Order, "sonnet"), [Step::Subscription]);
    assert_eq!(chain(Masters { api: false, agy: true }, Source::Api, "sonnet"), [Step::Subscription]);
    // Fable drops only Antigravity's Claude step: Plan has no Gemini step, Build keeps Neon
    let plan = |pick: Source| chain_of(&o.plan, pick, ON, "fable", "plan", &cat, &o.excluded);
    assert_eq!(plan(Source::Order), [Step::Api, Step::Subscription]);
    assert_eq!(plan(Source::Antigravity), [Step::Subscription]);
    assert_eq!(chain(ON, Source::Order, "fable"), [Step::Api, agy(NEON), agy(ARGON), Step::Subscription]);
    assert_eq!(chain(ON, Source::Antigravity, "fable"), [agy(NEON), agy(ARGON), Step::Subscription]);
}

#[test]
fn a_job_on_order_follows_its_stage() {
    assert_eq!(["docsweep", "groom", "doctor", "triage", "finder"].map(Chain::stage), ["build", "plan", "plan", "plan", "plan"]);
    assert_eq!(["plan", "review", "build", "fix", "rebase", "retry"].map(Chain::stage), ["plan", "plan", "build", "build", "build", "build"]);
    assert_eq!([Chain::claude_model("plan"), Chain::claude_model("docsweep"), Chain::claude_model("triage")], ["opus", "sonnet", "opus"]);
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let of = |key: &str| chain_of(o.of(Chain::stage(key)), Source::Order, ON, "sonnet", key, &cat, &o.excluded);
    assert_eq!(of("docsweep").len(), 5); // Build: api, agy claude, neon, argon, subscription
    for key in ["groom", "doctor", "triage"] {
        assert_eq!(of(key), [Step::Api, Step::claude(), Step::Subscription], "{key}");
    }
}

#[test]
fn a_gemini_job_starts_on_its_model_and_goes_on_with_the_claude_chain() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let flash = "gemini-3.8-flash";
    let on = |pick: Source, label: &str| chain_of(o.of(Chain::stage(label)), pick, ON, flash, label, &cat, &o.excluded);
    assert_eq!(on(Source::Antigravity, "docsweep"), [agy(flash), Step::claude(), agy(NEON), agy(ARGON), Step::Subscription]);
    assert_eq!(on(Source::Order, "triage"), [agy(flash), Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(on(Source::Order, "groom"), [Step::Api, Step::claude(), Step::Subscription]); // only the docs sweep and the triage
    assert_eq!(on(Source::Subscription, "docsweep"), [Step::Subscription]);
    assert_eq!(Chain::first(&[Step::Api, Step::claude(), Step::Subscription], |step| *step == Step::claude()), Step::claude());
    assert_eq!(Chain::first(&[Step::Api, Step::claude(), Step::Subscription], |_| false), Step::Subscription); // the last always runs
}

#[test]
fn an_unlisted_agy_model_is_skipped_when_the_list_was_read() {
    let list = r#"{"at":1,"err":"","models":[{"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":[]}]}"#;
    let cat = agy::cached(Some(list));
    let none = BTreeMap::new();
    let order = [Step::Api, agy("gemini-9-nova"), agy("gemini-3.8-flash"), Step::claude(), Step::Subscription];
    assert_eq!(chain_of(&order, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Api, agy("gemini-3.8-flash"), Step::claude(), Step::Subscription]);
    assert_eq!(chain_of(&order, Source::Antigravity, ON, "sonnet", "build", &cat, &none), [agy("gemini-3.8-flash"), Step::claude(), Step::Subscription]);
    let unread = AgyCatalog::fallback("no list");
    assert_eq!(chain_of(&order, Source::Order, ON, "sonnet", "build", &unread, &none), [Step::Api, agy("gemini-9-nova"), agy("gemini-3.8-flash"), Step::claude(), Step::Subscription]);
    // docsweep and triage on an unlisted Gemini model skip that model when the list was read, and keep it on fallback
    let plain = [Step::Api, Step::claude(), Step::Subscription];
    assert_eq!(chain_of(&plain, Source::Order, ON, "gemini-9-nova", "triage", &cat, &none), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(chain_of(&plain, Source::Antigravity, ON, "gemini-9-nova", "docsweep", &cat, &none), [Step::claude(), Step::Subscription]);
    assert_eq!(chain_of(&plain, Source::Order, ON, "gemini-3.8-flash", "triage", &cat, &none), [agy("gemini-3.8-flash"), Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(chain_of(&plain, Source::Antigravity, ON, "gemini-9-nova", "docsweep", &unread, &none), [agy("gemini-9-nova"), Step::claude(), Step::Subscription]);
}

#[test]
fn an_excluded_model_is_dropped_and_reported_by_skipped_excluded() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let with_hydrogen = [Step::Api, Step::claude(), agy("gemini-4-hydrogen"), Step::Subscription];
    assert_eq!(chain_of(&with_hydrogen, Source::Order, ON, "sonnet", "build", &cat, &o.excluded), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(skipped_of(&with_hydrogen, Source::Order, ON, "sonnet", "build", &cat, &o.excluded), [agy("gemini-4-hydrogen")]);
    // switch off: already dropped by the switch, so skipped_excluded is empty
    assert!(skipped_of(&with_hydrogen, Source::Order, Masters { api: true, agy: false }, "sonnet", "build", &cat, &o.excluded).is_empty());
    // excluded API model drops Step::Api
    let api_ex = BTreeMap::from([("api".to_string(), vec!["sonnet".to_string()])]);
    assert_eq!(chain_of(&o.build, Source::Order, ON, "sonnet", "build", &cat, &api_ex), [Step::claude(), agy(NEON), agy(ARGON), Step::Subscription]);
    assert_eq!(skipped_of(&o.build, Source::Order, ON, "sonnet", "build", &cat, &api_ex), [Step::Api]);
    // docsweep and triage held to excluded gemini-4-hydrogen run the next step
    assert_eq!(chain_of(&o.build, Source::Antigravity, ON, "gemini-4-hydrogen", "docsweep", &cat, &o.excluded), [Step::claude(), agy(NEON), agy(ARGON), Step::Subscription]);
    assert_eq!(skipped_of(&o.build, Source::Antigravity, ON, "gemini-4-hydrogen", "docsweep", &cat, &o.excluded), [agy("gemini-4-hydrogen")]);
    assert_eq!(chain_of(&o.plan, Source::Order, ON, "gemini-4-hydrogen", "triage", &cat, &o.excluded), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(skipped_of(&o.plan, Source::Order, ON, "gemini-4-hydrogen", "triage", &cat, &o.excluded), [agy("gemini-4-hydrogen")]);
    // default ("") model runs claude-sonnet-5-5 on Antigravity, so excluding it drops Step::claude()
    let sonnet_agy = BTreeMap::from([("antigravity".to_string(), vec!["claude-sonnet-5-5".to_string()])]);
    assert_eq!(chain_of(&o.plan, Source::Order, ON, "", "build", &cat, &sonnet_agy), [Step::Api, Step::Subscription]);
    assert_eq!(skipped_of(&o.plan, Source::Order, ON, "", "build", &cat, &sonnet_agy), [Step::claude()]);
}

#[test]
fn an_excluded_subscription_model_is_dropped_and_does_not_truncate() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let sub_ex = BTreeMap::from([("subscription".to_string(), vec!["sonnet".to_string()])]);
    assert_eq!(chain_of(&o.build, Source::Order, ON, "sonnet", "build", &cat, &sub_ex), [Step::Api, Step::claude(), agy(NEON), agy(ARGON)]);
    assert_eq!(skipped_of(&o.build, Source::Order, ON, "sonnet", "build", &cat, &sub_ex), [Step::Subscription]);
    // an excluded Subscription does not hide steps listed after it
    let sub_first = [Step::Subscription, Step::Api];
    assert_eq!(chain_of(&sub_first, Source::Order, ON, "sonnet", "build", &cat, &sub_ex), [Step::Api]);
    assert_eq!(skipped_of(&sub_first, Source::Order, ON, "sonnet", "build", &cat, &sub_ex), [Step::Subscription]);
    // held to Subscription alone with its model excluded leaves no step
    assert!(chain_of(&o.build, Source::Subscription, ON, "sonnet", "build", &cat, &sub_ex).is_empty());
    // another model is untouched
    assert_eq!(chain_of(&o.plan, Source::Order, ON, "opus", "plan", &cat, &sub_ex), [Step::Api, Step::claude(), Step::Subscription]);
}

#[test]
fn an_excluded_claude_alias_also_drops_full_claude_model_ids() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let sub_ex = BTreeMap::from([("subscription".to_string(), vec!["opus".to_string()])]);
    assert_eq!(chain_of(&o.plan, Source::Antigravity, ON, "claude-opus-5-5", "doctor", &cat, &sub_ex), [Step::claude()]);
    assert_eq!(skipped_of(&o.plan, Source::Antigravity, ON, "claude-opus-5-5", "doctor", &cat, &sub_ex), [Step::Subscription]);
    let api_ex = BTreeMap::from([("api".to_string(), vec!["opus".to_string()])]);
    assert_eq!(chain_of(&o.plan, Source::Order, ON, "claude-opus-5-5", "doctor", &cat, &api_ex), [Step::claude(), Step::Subscription]);
    assert_eq!(skipped_of(&o.plan, Source::Order, ON, "claude-opus-5-5", "doctor", &cat, &api_ex), [Step::Api]);
    let sonnet_ex = BTreeMap::from([("subscription".to_string(), vec!["sonnet".to_string()])]);
    assert_eq!(chain_of(&o.build, Source::Antigravity, ON, "claude-sonnet-5-5", "docsweep", &cat, &sonnet_ex), [Step::claude(), agy(NEON), agy(ARGON)]);
    assert_eq!(skipped_of(&o.build, Source::Antigravity, ON, "claude-sonnet-5-5", "docsweep", &cat, &sonnet_ex), [Step::Subscription]);
    // another family is untouched
    assert_eq!(chain_of(&o.plan, Source::Antigravity, ON, "claude-sonnet-5-5", "doctor", &cat, &sub_ex), [Step::claude(), Step::Subscription]);
}

#[test]
fn a_poolless_antigravity_step_is_ready_when_switch_is_on() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("chain-poolless-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let now = jiff::Timestamp::now();
    for step in [agy("gemini-pro-orchestrator-g1-pro")] {
        assert!(!Chain::ready(&step, &dir, now), "switch off: {step:?}");
        assert!(!Chain::can_run(&step, &dir, now), "switch off: {step:?}");
    }
    std::fs::write(dir.join("antigravity.on"), "x").unwrap();
    for step in [agy("gemini-pro-orchestrator-g1-pro")] {
        assert!(Chain::ready(&step, &dir, now), "switch on: {step:?}");
        assert!(Chain::can_run(&step, &dir, now), "switch on: {step:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn equal_levels_map_fallback_model_and_effort() {
    let cat = AgyCatalog::fallback("test");
    let equal = Orders::default_equal();
    let s = |model: &str, effort: &str| Settings { model: model.into(), effort: effort.into(), flows: "off".into() };
    let mapped = |step: &Step, model: &str, effort: &str, stage: &str| {
        let got = Chain::step_level(step, &s(model, effort), stage, &cat, &equal);
        (got.model, got.effort)
    };
    // Claude to Neon mappings from seeds
    assert_eq!(mapped(&agy(NEON), "sonnet", "high", "build"), (NEON.into(), "low".into()));
    assert_eq!(mapped(&agy(NEON), "opus", "xhigh", "build"), (NEON.into(), "high".into()));
    assert_eq!(mapped(&agy(NEON), "fable", "high", "build"), (NEON.into(), "xhigh".into()));
    // full Claude ids normalize via claude_alias, and an EqualRow with a full Claude id matches an alias
    assert_eq!(mapped(&agy(NEON), "claude-sonnet-5-5", "high", "build"), (NEON.into(), "low".into()));
    assert_eq!(mapped(&agy(NEON), "claude-opus-5-5", "xhigh", "build"), (NEON.into(), "high".into()));
    let full_id_row = [EqualRow { from: EqualSide::new("claude-sonnet-5-5", "high"), to: EqualSide::new(NEON, "low") }];
    assert_eq!(Chain::step_level(&agy(NEON), &s("sonnet", "high"), "build", &cat, &full_id_row).effort, "low");
    // Claude steps on a Claude model keep the row's model and effort
    for step in [Step::Api, Step::claude(), Step::Subscription] {
        assert_eq!(mapped(&step, "sonnet", "high", "build"), ("sonnet".into(), "high".into()));
    }
    // a Gemini base falls back to the stage's own Claude model (Sonnet build, Opus plan), on the effort of the first row that pairs them
    for step in [Step::Api, Step::claude(), Step::Subscription] {
        assert_eq!(mapped(&step, NEON, "high", "triage"), ("opus".into(), "xhigh".into()));
        assert_eq!(mapped(&step, NEON, "medium", "triage"), ("opus".into(), "medium".into()));
        assert_eq!(mapped(&step, NEON, "low", "docsweep"), ("sonnet".into(), "low".into()));
        // never Fable, though a row pairs Neon xhigh with it
        assert_eq!(mapped(&step, NEON, "xhigh", "triage"), ("opus".into(), "xhigh".into()));
        assert_eq!(mapped(&step, NEON, "xhigh", "docsweep"), ("sonnet".into(), "xhigh".into()));
    }
    // unmapped pairs keep the row's effort (and stage's Claude model when falling from Gemini to Claude)
    assert_eq!(mapped(&agy(NEON), "opus", "low", "build"), (NEON.into(), "low".into()));
    assert_eq!(mapped(&Step::Subscription, "gemini-3.8-flash", "high", "docsweep"), ("sonnet".into(), "high".into()));
    assert_eq!(mapped(&Step::Subscription, "gemini-3.8-flash", "high", "triage"), ("opus".into(), "high".into()));
}

#[test]
fn equal_mapped_claude_never_fable_and_exclusions_check_mapped_model() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let plan = ChainSources { order: &o.plan, cat: &cat, excluded: &o.excluded, equal: &o.equal };
    let neon_xhigh = row_at(NEON, "xhigh");
    // Neon xhigh falls to the stage's own Claude model, never Fable: the Claude step stays
    assert_eq!(Chain::of(&plan, Source::Order, ON, &neon_xhigh, "triage"), [agy(NEON), Step::Api, Step::claude(), Step::Subscription]);
    assert!(Chain::skipped_excluded(&plan, Source::Order, ON, &neon_xhigh, "triage").is_empty());

    // triage on Neon high maps to Opus xhigh: excluding opus or claude-opus-5-5 drops the Claude step; excluding sonnet does not
    let neon_high = row_at(NEON, "high");
    for excluded_name in ["opus", "claude-opus-5-5"] {
        let sub_ex = BTreeMap::from([("subscription".to_string(), vec![excluded_name.to_string()])]);
        let src = ChainSources { order: &o.plan, cat: &cat, excluded: &sub_ex, equal: &o.equal };
        assert_eq!(Chain::of(&src, Source::Order, ON, &neon_high, "triage"), [agy(NEON), Step::Api, Step::claude()]);
        assert_eq!(Chain::skipped_excluded(&src, Source::Order, ON, &neon_high, "triage"), [Step::Subscription]);
    }
    let agy_ex = BTreeMap::from([("antigravity".to_string(), vec!["claude-opus-5-5".to_string()])]);
    let src_agy = ChainSources { order: &o.plan, cat: &cat, excluded: &agy_ex, equal: &o.equal };
    assert_eq!(Chain::of(&src_agy, Source::Order, ON, &neon_high, "triage"), [agy(NEON), Step::Api, Step::Subscription]);
    assert_eq!(Chain::skipped_excluded(&src_agy, Source::Order, ON, &neon_high, "triage"), [Step::claude()]);

    let sonnet_ex = BTreeMap::from([
        ("api".to_string(), vec!["sonnet".to_string()]),
        ("antigravity".to_string(), vec!["claude-sonnet-5-5".to_string()]),
        ("subscription".to_string(), vec!["sonnet".to_string()]),
    ]);
    let src_sonnet = ChainSources { order: &o.plan, cat: &cat, excluded: &sonnet_ex, equal: &o.equal };
    assert_eq!(Chain::of(&src_sonnet, Source::Order, ON, &neon_high, "triage"), [agy(NEON), Step::Api, Step::claude(), Step::Subscription]);
    assert!(Chain::skipped_excluded(&src_sonnet, Source::Order, ON, &neon_high, "triage").is_empty());
}

#[test]
fn a_docsweep_on_neon_drops_its_claude_step_when_sonnet_is_excluded() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let ex = BTreeMap::from([("antigravity".to_string(), vec!["claude-sonnet-5-5".to_string()])]);
    let src = ChainSources { order: &o.plan, cat: &cat, excluded: &ex, equal: &o.equal };
    assert_eq!(Chain::skipped_excluded(&src, Source::Order, ON, &row_at(NEON, "high"), "docsweep"), [Step::claude()]);
}
