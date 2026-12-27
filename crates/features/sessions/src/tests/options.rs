use super::*;
use serde_json::json;

#[test]
fn a_job_with_no_pr_yet_has_no_pr_key() {
    let job = |pr| Job {
        kind: Kind::Build,
        repo: "acme-orders",
        pr,
        ticket: "SHOP-12",
        folder: None,
        input: "",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    assert_eq!(job("").pr_key(), "");
    assert_eq!(job("171").pr_key(), "acme-orders#171");
}

fn name(kind: Kind, ticket: &str, repo: &str, pr: &str) -> String {
    Job {
        kind,
        repo,
        pr,
        ticket,
        folder: None,
        input: "",
        short: false,
        pass: Pass::Full,
        model: None,
    }
    .name()
}

#[test]
fn a_fix_is_named_ticket_repo_pr_stage() {
    assert_eq!(
        name(Kind::Fix, "PRJ-1790", "accounts", "171"),
        "PRJ-1790-accounts-171-fix"
    );
}

#[test]
fn a_review_is_named_ticket_repo_pr_stage() {
    assert_eq!(
        name(Kind::Review, "PRJ-1791", "accounts", "172"),
        "PRJ-1791-accounts-172-review"
    );
}

#[test]
fn a_conflict_is_named_ticket_repo_pr_stage() {
    assert_eq!(
        name(Kind::Conflict, "PRJ-1791", "accounts", "172"),
        "PRJ-1791-accounts-172-conflict"
    );
}

#[test]
fn a_check_is_named_ticket_repo_pr_stage() {
    assert_eq!(
        name(Kind::Check, "ORD-5", "orders", "167"),
        "ORD-5-orders-167-check"
    );
}

#[test]
fn a_plan_has_no_pr_part() {
    assert_eq!(
        name(Kind::Plan, "PRJ-1934", "storage", ""),
        "PRJ-1934-storage-plan"
    );
}

#[test]
fn a_build_is_named_like_its_plan_with_its_own_stage() {
    assert_eq!(
        name(Kind::Build, "PRJ-1934", "storage", ""),
        "PRJ-1934-storage-build"
    );
}

#[test]
fn a_plan_with_no_repo_yet_has_no_repo_part() {
    assert_eq!(name(Kind::Plan, "PRJ-1843", "", ""), "PRJ-1843-plan");
}

#[test]
fn a_review_with_no_ticket_has_no_ticket_part() {
    assert_eq!(
        name(Kind::Review, "", "accounts", "175"),
        "accounts-175-review"
    );
}

#[test]
fn a_chat_is_named_by_its_id() {
    assert_eq!(name(Kind::Chat, "69a79bad", "", ""), "69a79bad-chat");
}

#[test]
fn a_repo_with_a_dot_or_capitals_is_lowered_and_dashed() {
    assert_eq!(
        name(Kind::Review, "PRJ-1790", "acme.Svc", "171"),
        "PRJ-1790-acme-svc-171-review"
    );
}

#[test]
fn a_watch_on_a_pr_key_is_named_without_its_hash() {
    assert_eq!(name(Kind::Watch, "orders#167", "", ""), "orders-167-watch");
}

#[test]
fn a_part_of_a_ticket_in_another_repo_names_its_repo_once() {
    assert_eq!(
        name(Kind::Build, "PRJ-1934@storage", "storage", ""),
        "PRJ-1934-storage-build"
    );
}

fn options(prompt: &str, model: &str) -> Options {
    Options {
        prompt: prompt.into(),
        system: None,
        model: RunsOn {
            name: model.into(),
            effort: String::new(),
            executor: String::new(),
        },
        words: Kind::Review,
        folder: PathBuf::new(),
    }
}

fn job(kind: Kind, short: bool) -> Job<'static> {
    Job {
        kind,
        repo: "orders",
        pr: "201",
        ticket: "",
        folder: None,
        input: "",
        short,
        pass: Pass::Full,
        model: None,
    }
}

#[test]
fn the_standing_paragraph_ends_a_review_s_first_prompt_on_opus() {
    for kind in [Kind::Review, Kind::Plan, Kind::Build] {
        let mut ready = options(
            "first line\n\nthe words\nA refused shell command.\n",
            "opus",
        );
        ready.end_standing(&job(kind, false));
        let expected = format!(
            "first line\n\nthe words\nA refused shell command.\n\n{}\n",
            keepgoing::STANDING
        );
        assert_eq!(ready.prompt, expected, "{kind:?}");
    }
}

#[test]
fn none_on_sonnet_or_for_a_short_pass_or_a_fix() {
    let mut sonnet = options("words\n", "sonnet");
    sonnet.end_standing(&job(Kind::Review, false));
    assert_eq!(sonnet.prompt, "words\n");
    let mut short = options("words\n", "opus");
    short.end_standing(&job(Kind::Review, true));
    assert_eq!(short.prompt, "words\n");
    let mut fix = options("words\n", "opus");
    fix.end_standing(&job(Kind::Fix, false));
    assert_eq!(fix.prompt, "words\n");
}

#[test]
fn chat_session_names_match_ticket_pr_and_clean_shapes() {
    assert_eq!(
        name(Kind::Chat, "API-8120", "orders", ""),
        "API-8120-orders-ticket-chat"
    );
    assert_eq!(name(Kind::Chat, "API-8120", "", ""), "API-8120-ticket-chat");
    assert_eq!(
        name(Kind::Chat, "API-8135", "orders", "186"),
        "API-8135-orders-186-pr-chat"
    );
    assert_eq!(name(Kind::Chat, "", "orders", "186"), "orders-186-pr-chat");
    assert_eq!(name(Kind::Chat, "69a79bad", "", ""), "69a79bad-chat");
}

#[test]
fn a_chat_s_first_prompt_is_its_context_alone() {
    let state = StateDir::new("/no/such/state");
    let chat = Job {
        input: "the context",
        ..job(Kind::Chat, false)
    };
    let pick = Pick::plain(Cli::Claude);
    assert_eq!(
        Options::of(&chat, &state, "id", &pick).prompt,
        "the context"
    );
    let plan = Job {
        input: "the context",
        ..job(Kind::Plan, false)
    };
    assert!(Options::of(&plan, &state, "id", &pick)
        .prompt
        .contains("Your words:"));
}

const REVIEW_PASSES: [(Pass, &str, &str, &str); 5] = [
    (Pass::Full, "full", "opus", "low"),
    (Pass::Recheck, "recheck", "fable", "medium"),
    (Pass::MineFirst, "mine_first", "sonnet", "high"),
    (Pass::MineRecheck, "mine_recheck", "haiku", "xhigh"),
    (Pass::Description, "description", "opus", "max"),
];

fn rows(entries: &[(&str, &str, &str)]) -> Settings {
    let models: serde_json::Map<_, _> = entries
        .iter()
        .map(|(row, model, effort)| {
            let entry = json!({"model": model, "effort": effort});
            ((*row).to_string(), entry)
        })
        .collect();
    Settings::from(json!({"auto_review": {"models": models}}))
}

fn model_of(kind: Kind, pass: Pass, settings: &Settings, cli: Cli) -> (String, String) {
    let model = Options::model(
        &Job {
            pass,
            ..job(kind, false)
        },
        settings,
        cli,
        &StateDir::new("/no/such/state"),
    );
    (model.name, model.effort)
}

#[test]
fn each_review_pass_reads_its_own_row() {
    let entries: Vec<_> = REVIEW_PASSES
        .iter()
        .map(|(_, row, m, e)| (*row, *m, *e))
        .collect();
    let settings = rows(&entries);
    for (pass, _, m, e) in REVIEW_PASSES {
        assert_eq!(
            model_of(Kind::Review, pass, &settings, Cli::Claude),
            (m.to_string(), e.to_string()),
            "{pass:?}"
        );
    }
}

#[test]
fn a_review_pass_left_at_default_uses_its_providers_default() {
    let missing = rows(&[]);
    let default = Settings::from(
        json!({"auto_review": {"models": {"recheck": {"model": "default", "effort": "default"}}}}),
    );
    for settings in [missing, default] {
        assert_eq!(
            model_of(Kind::Review, Pass::Recheck, &settings, Cli::Claude),
            ("sonnet".into(), "medium".into())
        );
    }
}

#[test]
fn fix_chat_and_check_read_their_own_rows_whatever_the_pass() {
    let settings = rows(&[
        ("fix", "opus", "low"),
        ("chat", "sonnet", "medium"),
        ("checks", "haiku", "high"),
        ("recheck", "fable", "max"),
    ]);
    for (kind, expected) in [
        (Kind::Fix, "opus"),
        (Kind::Chat, "sonnet"),
        (Kind::Check, "haiku"),
    ] {
        assert_eq!(
            model_of(kind, Pass::Recheck, &settings, Cli::Claude).0,
            expected,
            "{kind:?}"
        );
    }
}

#[test]
fn a_model_the_picked_cli_lacks_falls_back_to_its_providers_default() {
    let settings = rows(&[("full", "opus", "max")]);
    assert_eq!(
        model_of(Kind::Review, Pass::Full, &settings, Cli::Agy),
        ("gemini-4-neon".into(), "high".into())
    );
    let agy_row = Settings::from(json!({
        "auto_review": {
            "models": {
                "claude": {"full": {"model": "gemini-4-neon", "effort": "xhigh"}},
                "agy": {"full": {"model": "gemini-4-neon", "effort": "xhigh"}}
            }
        }
    }));
    assert_eq!(
        model_of(Kind::Review, Pass::Full, &agy_row, Cli::Claude),
        ("opus".into(), "xhigh".into())
    );
    assert_eq!(
        model_of(Kind::Review, Pass::Full, &agy_row, Cli::Agy),
        ("gemini-4-neon".into(), "xhigh".into())
    );
}

#[test]
fn each_provider_starts_with_its_own_default_and_override() {
    let empty = Settings::from(json!({}));
    assert_eq!(
        model_of(Kind::Review, Pass::Full, &empty, Cli::Claude),
        ("opus".into(), "high".into())
    );
    assert_eq!(
        model_of(Kind::Review, Pass::Full, &empty, Cli::Agy),
        ("gemini-4-neon".into(), "high".into())
    );
    assert_eq!(
        model_of(Kind::Build, Pass::Full, &empty, Cli::Agy),
        ("gemini-pro-orchestrator-neon".into(), "high".into())
    );
    assert_eq!(
        model_of(Kind::Watch, Pass::Full, &empty, Cli::Claude),
        ("sonnet".into(), "low".into())
    );
    assert_eq!(
        model_of(Kind::Watch, Pass::Full, &empty, Cli::Agy),
        ("gemini-4-hydrogen".into(), "low".into())
    );

    let both = Settings::from(json!({
        "auto_review": {
            "models": {
                "claude": {"full": {"model": "fable", "effort": "max"}},
                "agy": {"full": {"model": "gemini-4-carbon", "effort": "medium"}}
            }
        }
    }));
    assert_eq!(
        model_of(Kind::Review, Pass::Full, &both, Cli::Claude),
        ("fable".into(), "max".into())
    );
    assert_eq!(
        model_of(Kind::Review, Pass::Full, &both, Cli::Agy),
        ("gemini-4-carbon".into(), "medium".into())
    );
}

fn chosen_for_chat(settings: &str, own: Option<(&str, &str)>) -> (String, String) {
    let dir = std::env::temp_dir().join(format!(
        "prw-chosen-{}-{}",
        own.map_or("none", |(name, _)| name),
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let state = StateDir::new(&dir);
    std::fs::write(state.config(), settings).unwrap();
    let chat = Job {
        model: own.map(|(name, effort)| RunsOn {
            name: name.into(),
            effort: effort.into(),
            executor: String::new(),
        }),
        ..job(Kind::Chat, false)
    };
    let pick = Pick::plain(Cli::Claude);
    let model = Options::chosen(&chat, &state, &pick);
    std::fs::remove_dir_all(&dir).unwrap();
    (model.name, model.effort)
}

const CHAT_ROW: &str = r#"{"auto_review":{"models":{"chat":{"model":"haiku","effort":"low"}}}}"#;

#[test]
fn a_chat_job_with_its_own_model_runs_on_it() {
    assert_eq!(
        chosen_for_chat(CHAT_ROW, Some(("sonnet", "high"))),
        ("sonnet".into(), "high".into())
    );
}

#[test]
fn a_chat_job_pair_from_another_provider_falls_back() {
    assert_eq!(
        chosen_for_chat(CHAT_ROW, Some(("gemini-4-neon", "unheard"))),
        ("haiku".into(), "low".into())
    );
}

#[test]
fn a_new_chat_takes_the_chat_row() {
    assert_eq!(
        chosen_for_chat(CHAT_ROW, None),
        ("haiku".into(), "low".into())
    );
}

fn step_of(kind: Kind, pass: Pass) -> Option<StepKind> {
    Job {
        pass,
        ..job(kind, false)
    }
    .step()
}

#[test]
fn a_private_review_takes_review_and_a_review_of_others_takes_others() {
    let steps: Vec<Option<StepKind>> = [
        Pass::MineFirst,
        Pass::MineRecheck,
        Pass::Full,
        Pass::Recheck,
        Pass::Description,
    ]
    .into_iter()
    .map(|pass| step_of(Kind::Review, pass))
    .collect();
    assert_eq!(
        steps,
        [
            Some(StepKind::Review),
            Some(StepKind::Review),
            Some(StepKind::Others),
            Some(StepKind::Others),
            Some(StepKind::Review),
        ]
    );
}

#[test]
fn fix_conflict_and_check_each_get_their_own_page() {
    let steps: Vec<Option<StepKind>> = [Kind::Fix, Kind::Conflict, Kind::Check]
        .into_iter()
        .map(|kind| step_of(kind, Pass::Full))
        .collect();
    assert_eq!(
        steps,
        [
            Some(StepKind::Fix),
            Some(StepKind::Conflict),
            Some(StepKind::Check)
        ]
    );
}

#[test]
fn chat_and_watch_get_none() {
    let state = StateDir::new("/no/such/state");
    for kind in [Kind::Chat, Kind::Watch] {
        assert_eq!(step_of(kind, Pass::Full), None, "{kind:?}");
        assert_eq!(job(kind, false).page(&state).unwrap(), None, "{kind:?}");
    }
}

#[test]
fn chosen_carries_orchestrator_executor_from_row_rule_and_job_override() {
    let dir = prw_types::fresh_dir("prw-options-exec");
    let state = StateDir::new(&dir);
    let config = json!({
        "sessions": {
            "cli": "agy",
            "provider_rules": [
                {
                    "session": "plan",
                    "cli": "agy",
                    "model": "gemini-pro-orchestrator-neon",
                    "effort": "high",
                    "executor": "claude-opus-5-5"
                }
            ]
        },
        "auto_review": {
            "models": {
                "agy": {
                    "building": {
                        "model": "gemini-pro-orchestrator-neon",
                        "effort": "high",
                        "executor": "gemini-helium"
                    }
                }
            }
        }
    });
    std::fs::write(state.config(), config.to_string()).unwrap();
    let settings = Settings::from(config);

    let from_row = Options::chosen(
        &job(Kind::Build, false),
        &state,
        &Pick::of(&settings, Kind::Build),
    );
    assert_eq!(from_row.executor, "gemini-helium");

    let from_rule = Options::chosen(
        &job(Kind::Plan, false),
        &state,
        &Pick::of(&settings, Kind::Plan),
    );
    assert_eq!(from_rule.executor, "claude-opus-5-5");

    let job_override = Job {
        model: Some(RunsOn {
            name: "gemini-pro-orchestrator-neon".into(),
            effort: "medium".into(),
            executor: "gemini-4-neon".into(),
        }),
        ..job(Kind::Build, false)
    };
    let overridden = Options::chosen(&job_override, &state, &Pick::of(&settings, Kind::Build));
    assert_eq!(overridden.executor, "gemini-4-neon");

    let _ = std::fs::remove_dir_all(&dir);
}
