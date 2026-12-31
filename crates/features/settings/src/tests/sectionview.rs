use super::SectionView;
use crate::standins::StandIns;
use prw_core::cli::Cli;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;

fn answer(name: &str, config: &Value) -> Value {
    answer_with_clis(name, config, &[Cli::Claude, Cli::Agy])
}

fn answer_with_clis(name: &str, config: &Value, clis: &[Cli]) -> Value {
    let _standins = StandIns::signed_in(clis);
    let folder = fresh_dir(&format!("prw-sectionview-{name}"));
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    SectionView::of(&state_dir).answer_found(false, &[], "")
}

fn setting(all: &Value, section: &str, name: &str) -> Value {
    all["sections"][section]
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .find(|s| s["name"] == json!(name))
        .cloned()
        .unwrap_or(Value::Null)
}

#[cfg(feature = "plus")]
#[test]
fn a_text_shows_what_is_saved_and_its_default_as_the_hint() {
    let all = answer("text", &json!({"me": "me"}));
    let folder = &setting(&all, "tickets", "Tickets folder")["parts"][0];
    assert_eq!(folder["kind"], json!("text"));
    assert_eq!(
        (folder["value"].clone(), folder["default"].clone()),
        (json!(""), json!("~/tickets"))
    );
    let all = answer("text-saved", &json!({"tickets_dir": "~/work"}));
    assert_eq!(
        setting(&all, "tickets", "Tickets folder")["parts"][0]["value"],
        json!("~/work")
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_switch_not_set_takes_its_default_and_one_set_shows_that() {
    let all = answer("switch", &json!({"auto_rebase": {"on": true}}));
    let on = |name: &str| setting(&all, "mine", name)["parts"][0]["value"].clone();
    assert_eq!(on("Auto-rebase"), json!("true"));
    assert_eq!(on("Private review"), json!("true"), "its default is on");
    assert_eq!(on("Auto-fix"), json!("false"), "its default is off");
    assert_eq!(on("Auto-merge"), json!("false"), "its default is off");
}

#[test]
fn an_interval_lists_its_presets_and_a_saved_value_no_preset_has() {
    let all = answer("time", &json!({"check_interval": 7200}));
    let part = &setting(&all, "general", "Check PRs every")["parts"][0];
    assert_eq!(part["kind"], json!("time"));
    assert_eq!(part["value"], json!("7200"));
    assert_eq!(part["choices"][0], json!(["0", "Manual"]));
    assert_eq!(
        part["choices"].as_array().unwrap().last().unwrap(),
        &json!(["7200", "2 h"])
    );
    let all = answer("time-default", &json!({}));
    let part = &setting(&all, "general", "Check PRs every")["parts"][0];
    assert_eq!(part["value"], json!("60"), "left out, it is its default");
    assert_eq!(part["choices"].as_array().unwrap().len(), 6);
}

#[test]
fn a_pick_not_set_shows_its_default_and_a_model_row_starts_with_its_providers_default() {
    let all = answer("pick", &json!({}));
    let level = &setting(&all, "reviews", "What a review may do")["parts"][0];
    assert_eq!(level["value"], json!("comments"));
    let model = &setting(&all, "claude", "Full review of others' PRs")["parts"];
    assert_eq!(model[0]["key"], json!("auto_review.models.full.model"));
    assert_eq!(model[0]["value"], json!("opus"));
    assert_eq!(model[1]["key"], json!("auto_review.models.full.effort"));
    assert_eq!(model[1]["value"], json!("high"));
    assert_eq!(model[1]["choices"][0], json!(["low", "Low"]));
}

#[test]
fn the_models_stand_in_the_model_per_kind_fold_of_claude() {
    let all = answer("advanced", &json!({}));
    let model = setting(&all, "claude", "Full review of others' PRs");
    assert_eq!(model["advanced"], json!(false));
    assert_eq!(model["fold"], json!("Model per kind"));
    assert_eq!(
        setting(&all, "reviews", "What a review may do")["advanced"],
        json!(false)
    );
}

#[test]
fn the_model_rows_say_their_help_once() {
    let all = answer("model-help", &json!({}));
    let rows: Vec<&Value> = all["sections"]["claude"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| {
            s["parts"][0]["key"]
                .as_str()
                .unwrap_or("")
                .starts_with("auto_review.models.")
        })
        .collect();
    assert!(rows.len() > 1, "{rows:?}");
    assert!(
        rows[0]["more"]
            .as_str()
            .unwrap()
            .contains("Each provider keeps its own values."),
        "{:?}",
        rows[0]
    );
    assert!(
        rows[1..]
            .iter()
            .all(|row| row["help"].as_str().unwrap().is_empty()),
        "{rows:?}"
    );
}

#[test]
fn working_hours_are_live_only_while_their_switch_is_on() {
    let off = answer("hours-off", &json!({}));
    let parts = &setting(&off, "general", "Working hours")["parts"];
    assert_eq!(parts[0]["value"], json!("false"));
    assert_eq!(
        (parts[1]["live"].clone(), parts[2]["live"].clone()),
        (json!(false), json!(false))
    );
    assert_eq!(parts[1]["kind"], json!("clock"));
    let on = answer(
        "hours-on",
        &json!({"working_hours": {"on": true, "from": "09:30"}}),
    );
    let parts = &setting(&on, "general", "Working hours")["parts"];
    assert_eq!(parts[1]["live"], json!(true));
    assert_eq!(parts[1]["value"], json!("09:30"));
}

#[cfg(feature = "plus")]
#[test]
fn the_ticket_switches_wait_for_jira() {
    let all = answer("jira-out", &json!({}));
    assert_eq!(setting(&all, "tickets", "Plan by itself"), Value::Null);
    assert_ne!(setting(&all, "mine", "Private review"), Value::Null);
}

#[test]
fn the_sections_with_a_screen_of_their_own_and_the_look_are_left_out() {
    let all = answer("left-out", &json!({}));
    let sections: Vec<&String> = all["sections"].as_object().unwrap().keys().collect();
    for gone in ["accounts", "usage"] {
        assert!(!sections.iter().any(|s| *s == gone), "{gone}: {sections:?}");
    }
    assert_eq!(setting(&all, "general", "Theme"), Value::Null);
    assert_eq!(setting(&all, "general", "Reduce animations"), Value::Null);
    assert_ne!(setting(&all, "general", "Merged PRs stay for"), Value::Null);
}

#[cfg(feature = "plus")]
fn kinds(all: &Value, section: &str, name: &str) -> Vec<(String, String)> {
    setting(all, section, name)["parts"]
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .map(|p| {
            (
                p["kind"].as_str().unwrap().to_string(),
                p["key"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[cfg(feature = "plus")]
#[test]
fn the_tools_are_parts_of_their_own_kind_the_window_draws_by_key() {
    let all = answer("tools", &json!({}));
    let pair = |kind: &str, key: &str| (kind.to_string(), key.to_string());
    assert_eq!(kinds(&all, "repos", "Repos"), [pair("repos", "repos")]);
    assert_eq!(kinds(&all, "repos", "Rules"), [pair("rules", "rules")]);
    assert_eq!(kinds(&all, "repos", "Groups"), [pair("groups", "groups")]);
    assert_eq!(
        kinds(&all, "repos", "Team presets"),
        [pair("tool", "tools.presets")]
    );
    assert_eq!(
        kinds(&all, "repos", "Reference repos"),
        [pair("tool", "tools.refs")]
    );
    assert_eq!(
        kinds(&all, "claude", "Review skills"),
        [pair("tool", "tools.review_skills")]
    );
    assert_eq!(
        kinds(&all, "phone", "Open on your phone"),
        [pair("tool", "tools.phone")]
    );
    assert_eq!(
        kinds(&all, "tickets", "Start in my session"),
        [pair("tool", "tools.mine")]
    );
}

#[test]
fn reference_repos_follows_repos_outside_advanced() {
    let all = answer("refs-place", &json!({}));
    let settings = all["sections"]["repos"]
        .as_array()
        .expect("the repos section");
    let at = settings
        .iter()
        .position(|one| one["name"] == json!("Repos"))
        .expect("Repos");
    assert_eq!(settings[at + 1]["name"], json!("Reference repos"));
    assert_eq!(settings[at + 1]["advanced"], json!(false));
}

#[cfg(feature = "plus")]
fn with_jira(config: &Value, statuses: &[&str]) -> Value {
    let _standins = StandIns::both_signed_in();
    let folder = fresh_dir("prw-sectionview-jira");
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    let names: Vec<String> = statuses
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    SectionView::of(&state_dir).answer_found(true, &names, "")
}

#[cfg(feature = "plus")]
#[test]
fn a_jira_status_is_a_pick_of_the_statuses_read_with_no_move_first() {
    let config = json!({"tickets": {"jira_moves": {"pr": {"status": "Code Review"}}}});
    let all = with_jira(&config, &["Open", "Code Review", "Done"]);
    let moves = setting(&all, "tickets", "Jira moves");
    let parts = moves["parts"].as_array().unwrap();
    let pr = parts
        .iter()
        .find(|p| p["key"] == json!("tickets.jira_moves.pr.status"))
        .unwrap();
    assert_eq!(pr["kind"], json!("pick"));
    assert_eq!(pr["value"], json!("Code Review"));
    assert_eq!(
        pr["choices"],
        json!([
            ["—", "— (no move)"],
            ["Open", "Open"],
            ["Code Review", "Code Review"],
            ["Done", "Done"]
        ])
    );
    assert_eq!(parts.last().unwrap()["key"], json!("tools.statuses"));
}

#[cfg(feature = "plus")]
#[test]
fn a_status_the_project_no_longer_has_stays_as_gone_and_none_read_leaves_only_the_one_in_force() {
    let config = json!({"tickets": {"open_up_to": "Waiting"}});
    let all = with_jira(&config, &["Open", "Done"]);
    let open = &setting(&all, "tickets", "Open groups up to")["parts"][0];
    assert_eq!(open["value"], json!("Waiting"));
    assert_eq!(
        open["choices"].as_array().unwrap().last().unwrap(),
        &json!(["Waiting", "Waiting · gone"])
    );
    let all = with_jira(&config, &[]);
    let open = &setting(&all, "tickets", "Open groups up to")["parts"][0];
    assert_eq!(open["choices"], json!([["Waiting", "Waiting"]]));
}

#[cfg(feature = "plus")]
#[test]
fn a_search_keeps_the_settings_whose_name_help_or_part_labels_have_every_word() {
    let _standins = StandIns::both_signed_in();
    let folder = fresh_dir("prw-sectionview-find");
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), "{}").unwrap();
    let all = SectionView::of(&state_dir).answer_found(false, &[], "merge squash");
    let kept: Vec<&str> = all["sections"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|settings| settings.as_array().unwrap())
        .map(|setting| setting["name"].as_str().unwrap())
        .collect();
    assert!(kept.contains(&"Merge my PRs with"), "{kept:?}");
    assert!(!kept.contains(&"Merged PRs stay for"), "{kept:?}");
    assert!(
        all["sections"].get("general").is_none(),
        "a section with no hit is left out"
    );
    let none = SectionView::of(&state_dir).answer_found(false, &[], "zzzzzz");
    assert_eq!(none["sections"], json!({}));
}

#[test]
fn with_antigravity_picked_the_model_rows_list_agys_models_and_both_orchestrators() {
    let all = answer("agy-models", &json!({"sessions": {"cli": "agy"}}));
    let model = &setting(&all, "claude", "Full review of others' PRs")["parts"][0];
    let ids: Vec<&str> = model["choices"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|one| one[0].as_str())
        .collect();
    assert!(ids.contains(&"gemini-4-neon"), "{ids:?}");
    assert!(ids.contains(&"gemini-pro-orchestrator-neon"), "{ids:?}");
    assert!(ids.contains(&"gemini-pro-orchestrator"), "{ids:?}");
    assert!(!ids.contains(&"opus"), "{ids:?}");
}

#[test]
fn the_ai_provider_section_starts_with_the_pick_and_fallback_switch() {
    let all = answer("claude-top", &json!({}));
    let rows = all["sections"]["claude"].as_array().unwrap();
    assert_eq!(rows[0]["name"], json!("Sessions run on"));
    assert_eq!(rows[0]["parts"][0]["key"], json!("sessions.cli"));
    assert_eq!(rows[0]["parts"][0]["value"], json!("claude"));
    assert_eq!(
        rows[1]["name"],
        json!("When usage runs out, go on with the other provider")
    );
    assert_eq!(rows[1]["parts"][0]["key"], json!("sessions.usage_fallback"));
    assert_eq!(rows[1]["parts"][0]["value"], json!("true"));
}

fn provider_rules_text(all: &Value) -> &str {
    all["sections"]["claude"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|row| row["parts"].as_array().into_iter().flatten())
        .find(|part| part["key"] == json!("sessions.provider_rules"))
        .and_then(|part| part["value"].as_str())
        .expect("sessions.provider_rules part in claude section")
}

#[test]
fn provider_rules_load_from_saved_config_into_section_view() {
    let all = answer(
        "provider-rules-view",
        &json!({
            "sessions": {
                "provider_rules": [
                    {"repo": "orders", "author": "any", "session": "review", "cli": "agy", "model": "gemini-4-neon", "effort": "high"}
                ]
            }
        }),
    );
    let raw = provider_rules_text(&all);
    assert!(!raw.contains("\"repo\""), "{raw}");
    assert!(!raw.contains("\"author\""), "{raw}");
    let parsed: Vec<prw_core::cli::providerrule::ProviderRule> = serde_json::from_str(raw).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].session, "review");
    assert_eq!(parsed[0].cli, "agy");
}

#[test]
fn a_provider_rule_that_does_not_read_leaves_the_others_in_the_section_view() {
    let unreadable = json!({"session": "review", "cli": "agy", "effort": 3});
    let all = answer(
        "provider-rules-one-unreadable",
        &json!({
            "sessions": {
                "provider_rules": [unreadable, {"session": "build", "cli": "agy"}]
            }
        }),
    );
    let text: Value = serde_json::from_str(provider_rules_text(&all)).unwrap();
    let sessions: Vec<String> = prw_core::cli::providerrule::ProviderRule::read(&text)
        .into_iter()
        .map(|rule| rule.session)
        .collect();
    assert_eq!(sessions, ["build"], "{text}");
    assert!(text.as_array().unwrap().contains(&unreadable), "{text}");
}

#[cfg(feature = "plus")]
#[test]
fn each_row_uses_its_providers_models_and_defaults() {
    let all = answer(
        "provider-rows-defaults",
        &json!({
            "sessions": {
                "cli": "agy",
                "provider_rules": [
                    {"session": "plan", "cli": "claude", "model": "", "effort": ""}
                ]
            },
            "auto_review": {
                "models": {
                    "full": {"model": "opus", "effort": "max"}
                }
            }
        }),
    );
    let full = &setting(&all, "claude", "Full review of others' PRs")["parts"];
    assert_eq!(full[0]["value"], json!("gemini-4-neon"));
    assert_eq!(full[1]["value"], json!("high"));
    for part in full.as_array().unwrap() {
        let choices = part["choices"].as_array().unwrap();
        assert!(
            !choices.iter().any(|c| c[0] == json!("default")),
            "no default choice: {choices:?}"
        );
        assert!(
            !choices
                .iter()
                .any(|c| c[1].as_str().unwrap_or("").contains("not on Antigravity")),
            "no not-on-Antigravity: {choices:?}"
        );
    }

    let plan = &setting(&all, "claude", "Planning a ticket")["parts"];
    assert_eq!(plan[0]["value"], json!("opus"));
    assert_eq!(plan[1]["value"], json!("high"));
    let plan_ids: Vec<&str> = plan[0]["choices"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c[0].as_str())
        .collect();
    assert!(plan_ids.contains(&"opus"), "{plan_ids:?}");
    assert!(!plan_ids.contains(&"gemini-4-neon"), "{plan_ids:?}");
}

#[test]
fn saved_values_stay_per_provider_across_switches() {
    let config = |cli: &str| {
        json!({
            "sessions": {"cli": cli},
            "auto_review": {
                "models": {
                    "claude": {"full": {"model": "fable", "effort": "xhigh"}},
                    "agy": {"full": {"model": "gemini-4-carbon", "effort": "medium"}}
                }
            }
        })
    };
    let on_claude = answer("switch-claude", &config("claude"));
    let parts = &setting(&on_claude, "claude", "Full review of others' PRs")["parts"];
    assert_eq!(parts[0]["value"], json!("fable"));
    assert_eq!(parts[1]["value"], json!("xhigh"));

    let on_agy = answer("switch-agy", &config("agy"));
    let parts = &setting(&on_agy, "claude", "Full review of others' PRs")["parts"];
    assert_eq!(parts[0]["value"], json!("gemini-4-carbon"));
    assert_eq!(parts[1]["value"], json!("medium"));

    let back_on_claude = answer("switch-back", &config("claude"));
    let parts = &setting(&back_on_claude, "claude", "Full review of others' PRs")["parts"];
    assert_eq!(parts[0]["value"], json!("fable"));
    assert_eq!(parts[1]["value"], json!("xhigh"));
}

#[test]
fn claude_only_rows_hide_when_claude_unused() {
    let agy_only = answer_with_clis("agy-only-rows", &json!({"sessions": {"cli": "agy"}}), &[]);

    for name in [
        "Show waiting PRs when you start Claude",
        "Ticket-workflow skill",
        "Permission rules",
    ] {
        assert_eq!(setting(&agy_only, "claude", name), Value::Null, "{name}");
    }
    assert_eq!(
        setting(&agy_only, "tickets", "Start in my session"),
        Value::Null
    );
    assert_ne!(setting(&agy_only, "claude", "Review skills"), Value::Null);
}

#[test]
fn base_hides_plus_settings() {
    let all = answer("base-plus-filter", &json!({}));
    let sections = all["sections"].as_object().unwrap();
    if cfg!(feature = "plus") {
        assert!(sections.contains_key("mine"));
        assert!(sections.contains_key("tickets"));
        assert_ne!(setting(&all, "mine", "Auto-fix"), Value::Null);
        assert_ne!(setting(&all, "mine", "Private review"), Value::Null);
    } else {
        assert!(!sections.contains_key("mine"));
        assert!(!sections.contains_key("tickets"));
        assert!(!sections.contains_key("accounts"));
        assert_eq!(setting(&all, "mine", "Auto-fix"), Value::Null);
        assert_eq!(setting(&all, "mine", "Auto-push"), Value::Null);
        assert_eq!(setting(&all, "mine", "Auto-rebase"), Value::Null);
        assert_eq!(setting(&all, "mine", "Auto-merge"), Value::Null);
        assert_eq!(setting(&all, "mine", "Private review"), Value::Null);
        assert_eq!(setting(&all, "mine", "My PRs workers"), Value::Null);
        assert_eq!(
            setting(&all, "claude", "Ticket-workflow skill"),
            Value::Null
        );
        assert_ne!(setting(&all, "reviews", "Auto review"), Value::Null);
        assert_ne!(
            setting(&all, "reviews", "What a review may do"),
            Value::Null
        );
        assert_ne!(setting(&all, "claude", "Review skills"), Value::Null);
    }
}

#[test]
fn searching_automatic_finds_auto_review() {
    let row = crate::table::SETTINGS
        .iter()
        .find(|s| s.name == "Auto review")
        .expect("Auto review setting");
    assert!(row.matches("automatic"));
}

#[test]
fn effort_choices_filter_by_selected_model() {
    let all = answer_with_clis(
        "effort-filter",
        &json!({
            "sessions": {"cli": "agy"},
            "auto_review": {
                "models": {
                    "agy": {"full": {"model": "gemini-4-carbon", "effort": "medium"}}
                }
            }
        }),
        &[],
    );

    let effort = &setting(&all, "claude", "Full review of others' PRs")["parts"][1];
    let ids: Vec<&str> = effort["choices"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c[0].as_str())
        .collect();
    assert!(!ids.contains(&"xhigh"), "{ids:?}");
    assert!(!ids.contains(&"max"), "{ids:?}");
    assert!(ids.contains(&"medium"), "{ids:?}");
}

#[test]
fn labels_has_eight_sections_in_plus_and_six_in_base_with_legacy_redirects() {
    use crate::labels::{Labels, Redirect};
    assert_eq!(Labels::ALL.len(), 8);
    assert_eq!(
        Labels::resolve("automation"),
        Some(Redirect {
            section: "reviews",
            fold: None
        })
    );
    assert_eq!(
        Labels::resolve("checking"),
        Some(Redirect {
            section: "general",
            fold: None
        })
    );
    assert_eq!(
        Labels::resolve("updates"),
        Some(Redirect {
            section: "general",
            fold: None
        })
    );
    assert_eq!(
        Labels::resolve("appearance"),
        Some(Redirect {
            section: "general",
            fold: None
        })
    );
    assert_eq!(
        Labels::resolve("github"),
        Some(Redirect {
            section: "accounts",
            fold: None
        })
    );
    assert_eq!(
        Labels::resolve("jira"),
        Some(Redirect {
            section: "accounts",
            fold: None
        })
    );
    assert_eq!(
        Labels::resolve("advanced"),
        Some(Redirect {
            section: "general",
            fold: Some("advanced")
        })
    );
    assert_eq!(
        Labels::resolve("models"),
        Some(Redirect {
            section: "claude",
            fold: Some("Model per kind")
        })
    );
}

#[test]
fn every_config_key_remains_present_and_editable() {
    use crate::fields::FIELDS;
    use crate::table::{editable, SETTINGS};
    let plain_count = SETTINGS
        .iter()
        .flat_map(|s| s.parts)
        .filter(|p| p.kind.is_plain())
        .count();
    assert_eq!(plain_count, 111);
    assert_eq!(SETTINGS.len(), 89);
    for field in &FIELDS {
        if field.key == "label" {
            continue;
        }
        assert!(
            editable(field.key).is_some(),
            "missing editable key: {}",
            field.key
        );
    }
}

#[test]
fn every_setting_has_concise_one_line_subtitle_and_search_finds_folded_and_caveat_terms() {
    use crate::table::SETTINGS;
    for setting in SETTINGS {
        assert!(
            !setting.help.contains('\n'),
            "multiline help: {}",
            setting.name
        );
        let words = setting.help.split_whitespace().count();
        assert!(
            words <= 10,
            "{} has {} words in help: {}",
            setting.name,
            words,
            setting.help
        );
    }
    let _standins = StandIns::both_signed_in();
    let folder = fresh_dir("prw-sectionview-folds");
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), "{}").unwrap();
    let model_hit = SectionView::of(&state_dir).answer_found(true, &[], "full review");
    assert_ne!(
        setting(&model_hit, "claude", "Full review of others' PRs"),
        Value::Null
    );
    let hook_hit = SectionView::of(&state_dir).answer_found(true, &[], "backup");
    assert_ne!(
        setting(&hook_hit, "claude", "Permission rules"),
        Value::Null
    );
    let branch_hit = SectionView::of(&state_dir).answer_found(true, &[], "clone");
    assert_ne!(
        setting(&branch_hit, "general", "Update from branch"),
        Value::Null
    );
    if cfg!(feature = "plus") {
        let jira_hit = SectionView::of(&state_dir).answer_found(true, &[], "story done");
        assert_ne!(setting(&jira_hit, "tickets", "Jira moves"), Value::Null);
    }
}

#[cfg(feature = "plus")]
#[test]
fn claude_promotes_your_instructions_and_folds_models_and_skills_hooks() {
    let all = answer("claude-folds", &json!({}));
    let instructions = setting(&all, "claude", "Your instructions");
    assert_eq!(instructions["advanced"], json!(false));
    assert_eq!(instructions["fold"], json!(""));
    let model_count = all["sections"]["claude"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["fold"] == json!("Model per kind"))
        .count();
    assert_eq!(model_count, 13);
    for name in [
        "Review skills",
        "Ticket-workflow skill",
        "Show waiting PRs when you start Claude",
        "Permission rules",
    ] {
        assert_eq!(
            setting(&all, "claude", name)["fold"],
            json!("Skills & hooks"),
            "{name}"
        );
    }
}

#[test]
fn the_answer_carries_the_stamp_of_the_file_it_was_read_from() {
    let config = json!({"me": "me"});
    let all = answer("stamp", &config);
    let folder = std::env::temp_dir().join(format!("prw-sectionview-stamp-{}", std::process::id()));
    let state_dir = StateDir::new(folder);
    assert_eq!(
        all["stamp"],
        json!(crate::file::ConfigFile::of(&state_dir).stamp())
    );
}

#[test]
fn empty_limit_numbers_show_no_limit_hint_and_jira_site_says_address_once() {
    let all = answer("limits-and-jira", &json!({}));
    let per_day = &setting(&all, "reviews", "Auto reviews per day")["parts"][0];
    let max_lines = &setting(&all, "reviews", "Auto review up to (lines)")["parts"][0];
    assert_eq!(per_day["default"], json!("no limit"));
    assert_eq!(max_lines["default"], json!("no limit"));
    let site = crate::table::SETTINGS
        .iter()
        .find(|s| s.name == "Site")
        .expect("Site setting in table");
    assert_eq!(site.help, "Your Jira address.");
}

#[cfg(feature = "plus")]
#[test]
fn executor_part_shows_only_for_antigravity_orchestrator_rows() {
    let agy_default = answer("exec-agy-default", &json!({"sessions": {"cli": "agy"}}));
    let building = setting(&agy_default, "claude", "Building a ticket")["parts"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(building.len(), 3, "{building:?}");
    assert_eq!(
        building[2]["key"],
        json!("auto_review.models.building.executor")
    );
    assert_eq!(building[2]["label"], json!("Executor"));
    assert_eq!(building[2]["value"], json!("gemini-4-hydrogen"));
    assert_eq!(building[2]["default"], json!("gemini-4-hydrogen"));
    let ids: Vec<&str> = building[2]["choices"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c[0].as_str())
        .collect();
    assert!(ids.contains(&"gemini-4-hydrogen"), "{ids:?}");
    assert!(ids.contains(&"gemini-helium"), "{ids:?}");
    assert!(ids.contains(&"claude-opus-5-5"), "{ids:?}");
    assert!(!ids.contains(&"gemini-pro-orchestrator-neon"), "{ids:?}");
    assert!(!ids.contains(&"gemini-pro-orchestrator"), "{ids:?}");

    let full = setting(&agy_default, "claude", "Full review of others' PRs")["parts"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(
        full.len(),
        2,
        "non-orchestrator agy row omits executor: {full:?}"
    );

    let agy_custom = answer(
        "exec-agy-custom",
        &json!({
            "sessions": {"cli": "agy"},
            "auto_review": {
                "models": {
                    "agy": {
                        "full": {
                            "model": "gemini-pro-orchestrator",
                            "effort": "medium",
                            "executor": "gemini-helium"
                        }
                    }
                }
            }
        }),
    );
    let custom_full = setting(&agy_custom, "claude", "Full review of others' PRs")["parts"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(custom_full.len(), 3, "{custom_full:?}");
    assert_eq!(
        custom_full[2]["key"],
        json!("auto_review.models.full.executor")
    );
    assert_eq!(custom_full[2]["value"], json!("gemini-helium"));

    let claude = answer("exec-claude", &json!({"sessions": {"cli": "claude"}}));
    let claude_building = setting(&claude, "claude", "Building a ticket")["parts"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(
        claude_building.len(),
        2,
        "claude row never shows executor: {claude_building:?}"
    );
}

#[test]
fn agy_credits_switch_shows_after_fallback_when_agy_available_and_hides_without_agy() {
    let both = answer("agy-credits-both", &json!({}));
    let rows = both["sections"]["claude"].as_array().unwrap();
    assert_eq!(rows[1]["parts"][0]["key"], json!("sessions.usage_fallback"));
    assert_eq!(
        rows[2]["name"],
        json!("Use Google AI credits when quota runs out")
    );
    assert_eq!(
        rows[2]["parts"][0]["key"],
        json!("sessions.agy_use_credits")
    );
    assert_eq!(rows[2]["parts"][0]["kind"], json!("switch"));
    assert_eq!(rows[2]["parts"][0]["value"], json!("false"));
    assert_eq!(rows[2]["parts"][0]["default"], json!("false"));

    let _standins = StandIns::claude_only_without_agy();
    let folder = fresh_dir("prw-sectionview-agy-credits-hidden");
    let state_dir = StateDir::new(folder);
    fs::write(
        state_dir.config(),
        json!({"sessions": {"cli": "claude"}}).to_string(),
    )
    .unwrap();
    let claude_only = SectionView::of(&state_dir).answer_found(false, &[], "");
    assert_eq!(
        setting(
            &claude_only,
            "claude",
            "Use Google AI credits when quota runs out"
        ),
        Value::Null
    );

    fs::write(
        state_dir.config(),
        json!({
            "sessions": {
                "cli": "claude",
                "provider_rules": [{"session": "review", "cli": "agy"}]
            }
        })
        .to_string(),
    )
    .unwrap();
    let agy_used = SectionView::of(&state_dir).answer_found(false, &[], "");
    assert_ne!(
        setting(
            &agy_used,
            "claude",
            "Use Google AI credits when quota runs out"
        ),
        Value::Null
    );
}

#[test]
fn empty_config_displays_and_validates_all_six_write_switches_as_false() {
    #[cfg(feature = "plus")]
    {
        let all = answer("empty-write-switches", &json!({}));
        for name in [
            "Auto-fix",
            "Auto-push",
            "Ask for reviewers",
            "Post every reply",
            "Ask again after fixes",
            "Solve conflicts by itself",
        ] {
            let part = &setting(&all, "mine", name)["parts"][0];
            assert_eq!(part["value"], json!("false"), "{name}");
            assert_eq!(part["default"], json!("false"), "{name}");
        }
    }

    let (errors, clean) = crate::validate(&json!({"repos": [{"repo": "acme/api"}]}), None, None);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(clean["auto_fix"]["on"], json!(false));
    assert_eq!(clean["auto_push"]["on"], json!(false));
    assert_eq!(clean["post_every_reply"]["on"], json!(false));
    assert_eq!(clean["ask_again"]["on"], json!(false));
    assert_eq!(clean["solve_conflicts"]["on"], json!(false));
    assert_eq!(clean["tickets"]["ask_reviewers"], json!(false));
}
