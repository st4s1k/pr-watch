use super::SectionView;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;

fn answer(name: &str, config: &Value) -> Value {
    let folder =
        std::env::temp_dir().join(format!("prw-sectionview-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    let mut board = MockTicketBoard::new();
    board.expect_signed_in().returning(|| false);
    SectionView::of(&state_dir).answer(&board)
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
    let on = |name: &str| setting(&all, "automation", name)["parts"][0]["value"].clone();
    assert_eq!(on("Auto-rebase"), json!("true"));
    assert_eq!(on("Auto-fix"), json!("true"), "its default is on");
    assert_eq!(on("Auto-merge"), json!("false"), "its default is off");
}

#[test]
fn an_interval_lists_its_presets_and_a_saved_value_no_preset_has() {
    let all = answer("time", &json!({"check_interval": 7200}));
    let part = &setting(&all, "checking", "Check PRs every")["parts"][0];
    assert_eq!(part["kind"], json!("time"));
    assert_eq!(part["value"], json!("7200"));
    assert_eq!(part["choices"][0], json!(["0", "Manual"]));
    assert_eq!(
        part["choices"].as_array().unwrap().last().unwrap(),
        &json!(["7200", "2 h"])
    );
    let all = answer("time-default", &json!({}));
    let part = &setting(&all, "checking", "Check PRs every")["parts"][0];
    assert_eq!(part["value"], json!("60"), "left out, it is its default");
    assert_eq!(part["choices"].as_array().unwrap().len(), 6);
}

#[test]
fn a_pick_not_set_shows_its_default_and_a_model_row_starts_with_its_providers_default() {
    let all = answer("pick", &json!({}));
    let level = &setting(&all, "reviews", "What a review may do")["parts"][0];
    assert_eq!(level["value"], json!("comments"));
    let model = &setting(&all, "reviews", "Full review of others' PRs")["parts"];
    assert_eq!(model[0]["key"], json!("auto_review.models.full.model"));
    assert_eq!(model[0]["value"], json!("opus"));
    assert_eq!(model[1]["key"], json!("auto_review.models.full.effort"));
    assert_eq!(model[1]["value"], json!("high"));
    assert_eq!(model[1]["choices"][0], json!(["low", "Low"]));
}

#[test]
fn the_models_stand_in_the_advanced_fold_of_reviews() {
    let all = answer("advanced", &json!({}));
    let model = setting(&all, "reviews", "Full review of others' PRs");
    assert_eq!(model["advanced"], json!(true));
    assert_eq!(model["group"], json!("Model per kind of session"));
    assert_eq!(
        setting(&all, "reviews", "What a review may do")["advanced"],
        json!(false)
    );
}

#[test]
fn the_model_rows_say_their_help_once() {
    let all = answer("model-help", &json!({}));
    let helps: Vec<&str> = all["sections"]["reviews"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| {
            s["parts"][0]["key"]
                .as_str()
                .unwrap_or("")
                .starts_with("auto_review.models.")
        })
        .map(|s| s["help"].as_str().unwrap())
        .collect();
    assert!(helps.len() > 1, "{helps:?}");
    assert!(
        helps[0].contains("Each provider keeps its own values."),
        "{helps:?}"
    );
    assert!(helps[1..].iter().all(|help| help.is_empty()), "{helps:?}");
}

#[test]
fn working_hours_are_live_only_while_their_switch_is_on() {
    let off = answer("hours-off", &json!({}));
    let parts = &setting(&off, "checking", "Working hours")["parts"];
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
    let parts = &setting(&on, "checking", "Working hours")["parts"];
    assert_eq!(parts[1]["live"], json!(true));
    assert_eq!(parts[1]["value"], json!("09:30"));
}

#[cfg(feature = "plus")]
#[test]
fn the_ticket_switches_wait_for_jira() {
    let all = answer("jira-out", &json!({}));
    assert_eq!(setting(&all, "automation", "Plan by itself"), Value::Null);
    assert_ne!(setting(&all, "automation", "Private review"), Value::Null);
}

#[test]
fn the_sections_with_a_screen_of_their_own_and_the_look_are_left_out() {
    let all = answer("left-out", &json!({}));
    let sections: Vec<&String> = all["sections"].as_object().unwrap().keys().collect();
    for gone in ["github", "jira", "usage"] {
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
    let folder = std::env::temp_dir().join(format!("prw-sectionview-jira-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    let names: Vec<String> = statuses
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    SectionView::of(&state_dir).answer_with(true, &names)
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
    let folder = std::env::temp_dir().join(format!("prw-sectionview-find-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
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
    let model = &setting(&all, "reviews", "Full review of others' PRs")["parts"][0];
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
    let part = all["sections"]["claude"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|row| row["parts"].as_array().into_iter().flatten())
        .find(|part| part["key"] == json!("sessions.provider_rules"))
        .expect("sessions.provider_rules part in claude section");
    let raw = part["value"].as_str().unwrap();
    assert!(!raw.contains("\"repo\""), "{raw}");
    assert!(!raw.contains("\"author\""), "{raw}");
    let parsed: Vec<prw_core::cli::providerrule::ProviderRule> = serde_json::from_str(raw).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].session, "review");
    assert_eq!(parsed[0].cli, "agy");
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
    let full = &setting(&all, "reviews", "Full review of others' PRs")["parts"];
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

    let plan = &setting(&all, "reviews", "Planning a ticket")["parts"];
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
    let parts = &setting(&on_claude, "reviews", "Full review of others' PRs")["parts"];
    assert_eq!(parts[0]["value"], json!("fable"));
    assert_eq!(parts[1]["value"], json!("xhigh"));

    let on_agy = answer("switch-agy", &config("agy"));
    let parts = &setting(&on_agy, "reviews", "Full review of others' PRs")["parts"];
    assert_eq!(parts[0]["value"], json!("gemini-4-carbon"));
    assert_eq!(parts[1]["value"], json!("medium"));

    let back_on_claude = answer("switch-back", &config("claude"));
    let parts = &setting(&back_on_claude, "reviews", "Full review of others' PRs")["parts"];
    assert_eq!(parts[0]["value"], json!("fable"));
    assert_eq!(parts[1]["value"], json!("xhigh"));
}

#[test]
fn claude_only_rows_hide_when_claude_unused() {
    let dir = std::env::temp_dir().join(format!("prw-sv-hide-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let empty_bin = dir.join("empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
    prw_core::cli::providers::Providers::clear_cache();

    let agy_only = answer("agy-only-rows", &json!({"sessions": {"cli": "agy"}}));

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    match prev_claude {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    prw_core::cli::providers::Providers::clear_cache();
    let _ = fs::remove_dir_all(&dir);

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
        assert_ne!(setting(&all, "automation", "Auto-fix"), Value::Null);
        assert_ne!(setting(&all, "automation", "Private review"), Value::Null);
    } else {
        assert!(!sections.contains_key("mine"));
        assert!(!sections.contains_key("tickets"));
        assert!(!sections.contains_key("jira"));
        assert_eq!(setting(&all, "automation", "Auto-fix"), Value::Null);
        assert_eq!(setting(&all, "automation", "Auto-push"), Value::Null);
        assert_eq!(setting(&all, "automation", "Auto-rebase"), Value::Null);
        assert_eq!(setting(&all, "automation", "Auto-merge"), Value::Null);
        assert_eq!(setting(&all, "automation", "Private review"), Value::Null);
        assert_eq!(setting(&all, "reviews", "My PRs workers"), Value::Null);
        assert_eq!(
            setting(&all, "claude", "Ticket-workflow skill"),
            Value::Null
        );
        assert_ne!(setting(&all, "automation", "Automatic review"), Value::Null);
        assert_ne!(
            setting(&all, "reviews", "What a review may do"),
            Value::Null
        );
        assert_ne!(setting(&all, "claude", "Review skills"), Value::Null);
    }
}

#[test]
fn effort_choices_filter_by_selected_model() {
    let dir = std::env::temp_dir().join(format!("prw-sv-effort-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let empty_bin = dir.join("empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
    prw_core::cli::providers::Providers::clear_cache();

    let all = answer(
        "effort-filter",
        &json!({
            "sessions": {"cli": "agy"},
            "auto_review": {
                "models": {
                    "agy": {"full": {"model": "gemini-4-carbon", "effort": "medium"}}
                }
            }
        }),
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    match prev_claude {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    prw_core::cli::providers::Providers::clear_cache();
    let _ = fs::remove_dir_all(&dir);

    let effort = &setting(&all, "reviews", "Full review of others' PRs")["parts"][1];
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
