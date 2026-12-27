use crate::common;

use crate::common::settings_window;
use common::watching::{Seen, Watching};
use eframe::egui::Role;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_core::cli::providerrule::ProviderRule;
use prw_window::accounts::{Accounts, Login};
use prw_window::app::App;
use prw_window::settings::Section;
use std::sync::{Arc, Mutex};

const RULES_KEY: &str = "sessions.provider_rules";

fn accounts_both_signed_in() -> Accounts {
    let mut accounts = Accounts::default();
    accounts.provider.claude = Login {
        signed_in: true,
        why: String::new(),
        ..Default::default()
    };
    accounts.provider.agy = Some(Login {
        signed_in: true,
        why: String::new(),
        ..Default::default()
    });
    accounts
}

fn pick_box(harness: &mut Harness<'static, App>, name: &str, option: &str) {
    harness
        .get_by_role_and_label(Role::ComboBox, name)
        .scroll_to_me();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::ComboBox, name).click();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::Button, option).click();
    harness.run_steps(4);
}

fn last_saved_rules(seen: &Arc<Mutex<Seen>>) -> Vec<ProviderRule> {
    let saved = seen.lock().unwrap().settings.clone();
    let (_, text) = saved
        .iter()
        .rev()
        .find(|(key, _)| key == RULES_KEY)
        .expect("sessions.provider_rules saved");
    serde_json::from_str(text).expect("valid ProviderRule list")
}

#[test]
fn provider_rules_shows_executor_column_only_with_orchestrator_saves_and_clears_on_switch() {
    let (prw, seen) = Watching::new();
    let mut harness = settings_window("providerrules-exec.json", Section::Claude, prw);
    harness.state_mut().state.settings.accounts = Some(accounts_both_signed_in());

    harness.state_mut().state.settings.drafts.insert(
        RULES_KEY.into(),
        r#"[{"session":"review","cli":"agy","model":"gemini-4-neon","effort":"high"}]"#.into(),
    );
    harness.run_steps(4);
    assert!(
        harness.query_by_label("Executor").is_none(),
        "Executor column must hide without an Orchestrator rule"
    );
    assert!(harness
        .query_by_role_and_label(Role::ComboBox, "rule_executor_0")
        .is_none());

    harness.state_mut().state.settings.drafts.insert(
        RULES_KEY.into(),
        r#"[{"session":"build","cli":"agy","model":"gemini-pro-orchestrator-neon","effort":"high"},{"session":"review","cli":"claude","model":"opus","effort":"high"}]"#
            .into(),
    );
    harness.run_steps(4);

    let effort_head = harness.get_by_label("Effort").rect();
    let executor_head = harness.get_by_label("Executor").rect();
    assert!(
        executor_head.left() > effort_head.right(),
        "Executor header ({executor_head:?}) must sit beside Effort ({effort_head:?})"
    );

    let exec_box = harness.get_by_role_and_label(Role::ComboBox, "rule_executor_0");
    assert_eq!(
        exec_box.accesskit_node().value().as_deref(),
        Some("Gemini Hydrogen")
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "rule_executor_1")
            .is_none(),
        "non-orchestrator row must not show an Executor dropdown"
    );

    seen.lock().unwrap().settings.clear();
    pick_box(&mut harness, "rule_executor_0", "Gemini Helium");
    let rules = last_saved_rules(&seen);
    assert_eq!(rules[0].executor, "gemini-helium");
    assert_eq!(rules[1].executor, "");

    harness.state_mut().state.settings.drafts.insert(
        RULES_KEY.into(),
        r#"[{"session":"build","cli":"agy","model":"gemini-pro-orchestrator-neon","effort":"high","executor":"gemini-helium"},{"session":"review","cli":"claude","model":"opus","effort":"high"}]"#
            .into(),
    );
    harness.run_steps(4);
    seen.lock().unwrap().settings.clear();
    pick_box(&mut harness, "rule_model_0", "Gemini Neon");
    let rules = last_saved_rules(&seen);
    assert_eq!(rules[0].model, "gemini-4-neon");
    assert_eq!(rules[0].executor, "");
    assert!(
        harness.query_by_label("Executor").is_none(),
        "Executor column must hide once no rule uses an Orchestrator"
    );

    harness.state_mut().state.settings.drafts.insert(
        RULES_KEY.into(),
        r#"[{"session":"build","cli":"agy","model":"gemini-pro-orchestrator-neon","effort":"high","executor":"gemini-helium"}]"#
            .into(),
    );
    harness.run_steps(4);
    seen.lock().unwrap().settings.clear();
    pick_box(&mut harness, "rule_cli_0", "Claude Code");
    let rules = last_saved_rules(&seen);
    assert_eq!(rules[0].cli, "claude");
    assert_eq!(rules[0].model, "");
    assert_eq!(rules[0].effort, "");
    assert_eq!(rules[0].executor, "");
}
