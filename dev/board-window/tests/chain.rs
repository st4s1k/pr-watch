// The chain of steps one session tries (src/session/chain.rs): from the stage's order, the row's pick, the switches and the
// model. Pure, no world.
use prw_dev::reader::agy::{self, AgyCatalog};
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{Orders, Step};
use prw_dev::session::chain::Chain;
use prw_dev::session::masters::Masters;
use std::collections::BTreeMap;

const ON: Masters = Masters { api: true, agy: true };
const NEON: &str = "gemini-4-neon";

fn agy(model: &str) -> Step {
    Step::Agy(model.into())
}

#[test]
fn the_default_orders_give_todays_chains() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    assert_eq!(Chain::of(&o.plan, Source::Order, ON, "opus", "plan", &cat, &o.excluded), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&o.build, Source::Order, ON, "sonnet", "build", &cat, &o.excluded), [Step::Api, Step::claude(), agy(NEON), Step::Subscription]);
}

#[test]
fn a_changed_table_changes_the_chain() {
    let cat = AgyCatalog::fallback("test");
    let none = BTreeMap::new();
    let moved = [Step::claude(), Step::Api, Step::Subscription];
    assert_eq!(Chain::of(&moved, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::claude(), Step::Api, Step::Subscription]);
    let removed = [Step::Api, Step::Subscription];
    assert_eq!(Chain::of(&removed, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Api, Step::Subscription]);
    let new = [Step::Api, agy("gemini-3.8-flash"), Step::Subscription];
    assert_eq!(Chain::of(&new, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Api, agy("gemini-3.8-flash"), Step::Subscription]);
    // nothing comes after the subscription, and one is always last
    let early = [Step::Subscription, Step::Api];
    assert_eq!(Chain::of(&early, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Subscription]);
    assert_eq!(Chain::of(&[Step::Api], Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Api, Step::Subscription]);
}

#[test]
fn a_pick_holds_the_row() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let pick = |pick: Source| Chain::of(&o.build, pick, ON, "sonnet", "build", &cat, &o.excluded);
    assert_eq!(pick(Source::Order), [Step::Api, Step::claude(), agy(NEON), Step::Subscription]);
    assert_eq!(pick(Source::Subscription), [Step::Subscription]);
    assert_eq!(pick(Source::Api), [Step::Api, Step::Subscription]);
    assert_eq!(pick(Source::Antigravity), [Step::claude(), agy(NEON), Step::Subscription]);
    // a table with no such step: the pick still has its one
    let bare = [Step::Subscription];
    assert_eq!(Chain::of(&bare, Source::Api, ON, "sonnet", "build", &cat, &o.excluded), [Step::Api, Step::Subscription]);
    assert_eq!(Chain::of(&bare, Source::Antigravity, ON, "sonnet", "build", &cat, &o.excluded), [Step::claude(), Step::Subscription]);
}

#[test]
fn a_switch_off_drops_its_steps() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let chain = |masters: Masters, pick: Source, model: &str| Chain::of(&o.build, pick, masters, model, "build", &cat, &o.excluded);
    assert_eq!(chain(Masters { api: false, agy: true }, Source::Order, "sonnet"), [Step::claude(), agy(NEON), Step::Subscription]);
    assert_eq!(chain(Masters { api: true, agy: false }, Source::Order, "sonnet"), [Step::Api, Step::Subscription]);
    assert_eq!(chain(Masters { api: false, agy: false }, Source::Order, "sonnet"), [Step::Subscription]);
    assert_eq!(chain(Masters { api: false, agy: true }, Source::Api, "sonnet"), [Step::Subscription]);
    // Fable has no Antigravity
    assert_eq!(chain(ON, Source::Order, "fable"), [Step::Api, Step::Subscription]);
    assert_eq!(chain(ON, Source::Antigravity, "fable"), [Step::Subscription]);
}

#[test]
fn a_job_on_order_follows_its_stage() {
    assert_eq!(["docsweep", "groom", "doctor", "triage", "finder"].map(Chain::stage), ["build", "plan", "plan", "plan", "plan"]);
    assert_eq!(["plan", "review", "build", "fix", "rebase", "retry"].map(Chain::stage), ["plan", "plan", "build", "build", "build", "build"]);
    assert_eq!([Chain::claude_model("plan"), Chain::claude_model("docsweep"), Chain::claude_model("triage")], ["opus", "sonnet", "opus"]);
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let of = |key: &str| Chain::of(o.of(Chain::stage(key)), Source::Order, ON, "sonnet", key, &cat, &o.excluded);
    assert_eq!(of("docsweep").len(), 4); // Build: api, agy claude, neon, subscription
    for key in ["groom", "doctor", "triage"] {
        assert_eq!(of(key), [Step::Api, Step::claude(), Step::Subscription], "{key}");
    }
}

#[test]
fn a_gemini_job_starts_on_its_model_and_goes_on_with_the_claude_chain() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let flash = "gemini-3.8-flash";
    let on = |pick: Source, label: &str| Chain::of(o.of(Chain::stage(label)), pick, ON, flash, label, &cat, &o.excluded);
    assert_eq!(on(Source::Antigravity, "docsweep"), [agy(flash), Step::claude(), agy(NEON), Step::Subscription]);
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
    assert_eq!(Chain::of(&order, Source::Order, ON, "sonnet", "build", &cat, &none), [Step::Api, agy("gemini-3.8-flash"), Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&order, Source::Antigravity, ON, "sonnet", "build", &cat, &none), [agy("gemini-3.8-flash"), Step::claude(), Step::Subscription]);
    let unread = AgyCatalog::fallback("no list");
    assert_eq!(Chain::of(&order, Source::Order, ON, "sonnet", "build", &unread, &none), [Step::Api, agy("gemini-9-nova"), agy("gemini-3.8-flash"), Step::claude(), Step::Subscription]);
    // docsweep and triage on an unlisted Gemini model skip that model when the list was read, and keep it on fallback
    let plain = [Step::Api, Step::claude(), Step::Subscription];
    assert_eq!(Chain::of(&plain, Source::Order, ON, "gemini-9-nova", "triage", &cat, &none), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&plain, Source::Antigravity, ON, "gemini-9-nova", "docsweep", &cat, &none), [Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&plain, Source::Order, ON, "gemini-3.8-flash", "triage", &cat, &none), [agy("gemini-3.8-flash"), Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&plain, Source::Antigravity, ON, "gemini-9-nova", "docsweep", &unread, &none), [agy("gemini-9-nova"), Step::claude(), Step::Subscription]);
}

#[test]
fn an_excluded_model_is_dropped_and_reported_by_skipped_excluded() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let with_argon = [Step::Api, Step::claude(), agy("gemini-4-argon"), Step::Subscription];
    assert_eq!(Chain::of(&with_argon, Source::Order, ON, "sonnet", "build", &cat, &o.excluded), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(Chain::skipped_excluded(&with_argon, Source::Order, ON, "sonnet", "build", &cat, &o.excluded), [agy("gemini-4-argon")]);
    // switch off: already dropped by the switch, so skipped_excluded is empty
    assert!(Chain::skipped_excluded(&with_argon, Source::Order, Masters { api: true, agy: false }, "sonnet", "build", &cat, &o.excluded).is_empty());
    // excluded API model drops Step::Api
    let api_ex = BTreeMap::from([("api".to_string(), vec!["sonnet".to_string()])]);
    assert_eq!(Chain::of(&o.build, Source::Order, ON, "sonnet", "build", &cat, &api_ex), [Step::claude(), agy(NEON), Step::Subscription]);
    assert_eq!(Chain::skipped_excluded(&o.build, Source::Order, ON, "sonnet", "build", &cat, &api_ex), [Step::Api]);
    // docsweep and triage held to excluded gemini-4-hydrogen run the next step
    assert_eq!(Chain::of(&o.build, Source::Antigravity, ON, "gemini-4-hydrogen", "docsweep", &cat, &o.excluded), [Step::claude(), agy(NEON), Step::Subscription]);
    assert_eq!(Chain::skipped_excluded(&o.build, Source::Antigravity, ON, "gemini-4-hydrogen", "docsweep", &cat, &o.excluded), [agy("gemini-4-hydrogen")]);
    assert_eq!(Chain::of(&o.plan, Source::Order, ON, "gemini-4-hydrogen", "triage", &cat, &o.excluded), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(Chain::skipped_excluded(&o.plan, Source::Order, ON, "gemini-4-hydrogen", "triage", &cat, &o.excluded), [agy("gemini-4-hydrogen")]);
    // default ("") model runs claude-sonnet-5-5 on Antigravity, so excluding it drops Step::claude()
    let sonnet_agy = BTreeMap::from([("antigravity".to_string(), vec!["claude-sonnet-5-5".to_string()])]);
    assert_eq!(Chain::of(&o.plan, Source::Order, ON, "", "build", &cat, &sonnet_agy), [Step::Api, Step::Subscription]);
    assert_eq!(Chain::skipped_excluded(&o.plan, Source::Order, ON, "", "build", &cat, &sonnet_agy), [Step::claude()]);
}

#[test]
fn an_excluded_subscription_model_is_dropped_and_does_not_truncate() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let sub_ex = BTreeMap::from([("subscription".to_string(), vec!["sonnet".to_string()])]);
    assert_eq!(Chain::of(&o.build, Source::Order, ON, "sonnet", "build", &cat, &sub_ex), [Step::Api, Step::claude(), agy(NEON)]);
    assert_eq!(Chain::skipped_excluded(&o.build, Source::Order, ON, "sonnet", "build", &cat, &sub_ex), [Step::Subscription]);
    // an excluded Subscription does not hide steps listed after it
    let sub_first = [Step::Subscription, Step::Api];
    assert_eq!(Chain::of(&sub_first, Source::Order, ON, "sonnet", "build", &cat, &sub_ex), [Step::Api]);
    assert_eq!(Chain::skipped_excluded(&sub_first, Source::Order, ON, "sonnet", "build", &cat, &sub_ex), [Step::Subscription]);
    // held to Subscription alone with its model excluded leaves no step
    assert!(Chain::of(&o.build, Source::Subscription, ON, "sonnet", "build", &cat, &sub_ex).is_empty());
    // another model is untouched
    assert_eq!(Chain::of(&o.plan, Source::Order, ON, "opus", "plan", &cat, &sub_ex), [Step::Api, Step::claude(), Step::Subscription]);
}

#[test]
fn an_excluded_claude_alias_also_drops_full_claude_model_ids() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let sub_ex = BTreeMap::from([("subscription".to_string(), vec!["opus".to_string()])]);
    assert_eq!(Chain::of(&o.plan, Source::Antigravity, ON, "claude-opus-5-5", "doctor", &cat, &sub_ex), [Step::claude()]);
    assert_eq!(Chain::skipped_excluded(&o.plan, Source::Antigravity, ON, "claude-opus-5-5", "doctor", &cat, &sub_ex), [Step::Subscription]);
    let api_ex = BTreeMap::from([("api".to_string(), vec!["opus".to_string()])]);
    assert_eq!(Chain::of(&o.plan, Source::Order, ON, "claude-opus-5-5", "doctor", &cat, &api_ex), [Step::claude(), Step::Subscription]);
    assert_eq!(Chain::skipped_excluded(&o.plan, Source::Order, ON, "claude-opus-5-5", "doctor", &cat, &api_ex), [Step::Api]);
    let sonnet_ex = BTreeMap::from([("subscription".to_string(), vec!["sonnet".to_string()])]);
    assert_eq!(Chain::of(&o.build, Source::Antigravity, ON, "claude-sonnet-5-5", "docsweep", &cat, &sonnet_ex), [Step::claude(), agy(NEON)]);
    assert_eq!(Chain::skipped_excluded(&o.build, Source::Antigravity, ON, "claude-sonnet-5-5", "docsweep", &cat, &sonnet_ex), [Step::Subscription]);
    // another family is untouched
    assert_eq!(Chain::of(&o.plan, Source::Antigravity, ON, "claude-sonnet-5-5", "doctor", &cat, &sub_ex), [Step::claude(), Step::Subscription]);
}

#[test]
fn a_poolless_antigravity_step_is_ready_when_switch_is_on() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("chain-poolless-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let now = jiff::Timestamp::now();
    for step in [agy("gemini-4-argon"), agy("gemini-pro-orchestrator-g1-pro")] {
        assert!(!Chain::ready(&step, &dir, now), "switch off: {step:?}");
        assert!(!Chain::can_run(&step, &dir, now), "switch off: {step:?}");
    }
    std::fs::write(dir.join("antigravity.on"), "x").unwrap();
    for step in [agy("gemini-4-argon"), agy("gemini-pro-orchestrator-g1-pro")] {
        assert!(Chain::ready(&step, &dir, now), "switch on: {step:?}");
        assert!(Chain::can_run(&step, &dir, now), "switch on: {step:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
