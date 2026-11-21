// The chain of steps one session tries (src/session/chain.rs): from the stage's order, the row's pick, the switches and the
// model. Pure, no world.
use prw_dev::reader::agy::{self, AgyCatalog};
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{Orders, Step};
use prw_dev::session::chain::Chain;
use prw_dev::session::masters::Masters;

const ON: Masters = Masters { api: true, agy: true };
const ARGON: &str = "gemini-4-argon";

fn agy(model: &str) -> Step {
    Step::Agy(model.into())
}

#[test]
fn the_default_orders_give_todays_chains() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    assert_eq!(Chain::of(&o.plan, Source::Order, ON, "opus", "plan", &cat), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&o.build, Source::Order, ON, "sonnet", "build", &cat), [Step::Api, Step::claude(), agy(ARGON), Step::Subscription]);
}

#[test]
fn a_changed_table_changes_the_chain() {
    let cat = AgyCatalog::fallback("test");
    let moved = [Step::claude(), Step::Api, Step::Subscription];
    assert_eq!(Chain::of(&moved, Source::Order, ON, "sonnet", "build", &cat), [Step::claude(), Step::Api, Step::Subscription]);
    let removed = [Step::Api, Step::Subscription];
    assert_eq!(Chain::of(&removed, Source::Order, ON, "sonnet", "build", &cat), [Step::Api, Step::Subscription]);
    let new = [Step::Api, agy("gemini-3.8-flash"), Step::Subscription];
    assert_eq!(Chain::of(&new, Source::Order, ON, "sonnet", "build", &cat), [Step::Api, agy("gemini-3.8-flash"), Step::Subscription]);
    // nothing comes after the subscription, and one is always last
    let early = [Step::Subscription, Step::Api];
    assert_eq!(Chain::of(&early, Source::Order, ON, "sonnet", "build", &cat), [Step::Subscription]);
    assert_eq!(Chain::of(&[Step::Api], Source::Order, ON, "sonnet", "build", &cat), [Step::Api, Step::Subscription]);
}

#[test]
fn a_pick_holds_the_row() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let pick = |pick: Source| Chain::of(&o.build, pick, ON, "sonnet", "build", &cat);
    assert_eq!(pick(Source::Order), [Step::Api, Step::claude(), agy(ARGON), Step::Subscription]);
    assert_eq!(pick(Source::Subscription), [Step::Subscription]);
    assert_eq!(pick(Source::Api), [Step::Api, Step::Subscription]);
    assert_eq!(pick(Source::Antigravity), [Step::claude(), agy(ARGON), Step::Subscription]);
    // a table with no such step: the pick still has its one
    let bare = [Step::Subscription];
    assert_eq!(Chain::of(&bare, Source::Api, ON, "sonnet", "build", &cat), [Step::Api, Step::Subscription]);
    assert_eq!(Chain::of(&bare, Source::Antigravity, ON, "sonnet", "build", &cat), [Step::claude(), Step::Subscription]);
}

#[test]
fn a_switch_off_drops_its_steps() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let chain = |masters: Masters, pick: Source, model: &str| Chain::of(&o.build, pick, masters, model, "build", &cat);
    assert_eq!(chain(Masters { api: false, agy: true }, Source::Order, "sonnet"), [Step::claude(), agy(ARGON), Step::Subscription]);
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
    let of = |key: &str| Chain::of(o.of(Chain::stage(key)), Source::Order, ON, "sonnet", key, &cat);
    assert_eq!(of("docsweep").len(), 4); // Build: api, agy claude, argon, subscription
    for key in ["groom", "doctor", "triage"] {
        assert_eq!(of(key), [Step::Api, Step::claude(), Step::Subscription], "{key}");
    }
}

#[test]
fn a_gemini_job_starts_on_its_model_and_goes_on_with_the_claude_chain() {
    let o = Orders::defaults();
    let cat = AgyCatalog::fallback("test");
    let flash = "gemini-3.8-flash";
    let on = |pick: Source, label: &str| Chain::of(o.of(Chain::stage(label)), pick, ON, flash, label, &cat);
    assert_eq!(on(Source::Antigravity, "docsweep"), [agy(flash), Step::claude(), agy(ARGON), Step::Subscription]);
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
    let order = [Step::Api, agy("gemini-9-nova"), agy("gemini-3.8-flash"), Step::claude(), Step::Subscription];
    assert_eq!(Chain::of(&order, Source::Order, ON, "sonnet", "build", &cat), [Step::Api, agy("gemini-3.8-flash"), Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&order, Source::Antigravity, ON, "sonnet", "build", &cat), [agy("gemini-3.8-flash"), Step::claude(), Step::Subscription]);
    let unread = AgyCatalog::fallback("no list");
    assert_eq!(Chain::of(&order, Source::Order, ON, "sonnet", "build", &unread), [Step::Api, agy("gemini-9-nova"), agy("gemini-3.8-flash"), Step::claude(), Step::Subscription]);
    // docsweep and triage on an unlisted Gemini model skip that model when the list was read, and keep it on fallback
    let plain = [Step::Api, Step::claude(), Step::Subscription];
    assert_eq!(Chain::of(&plain, Source::Order, ON, "gemini-9-nova", "triage", &cat), [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&plain, Source::Antigravity, ON, "gemini-9-nova", "docsweep", &cat), [Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&plain, Source::Order, ON, "gemini-3.8-flash", "triage", &cat), [agy("gemini-3.8-flash"), Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(Chain::of(&plain, Source::Antigravity, ON, "gemini-9-nova", "docsweep", &unread), [agy("gemini-9-nova"), Step::claude(), Step::Subscription]);
}
