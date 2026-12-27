use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use prw_store::keep::Keep;
use prw_store::store;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::*;
use crate::week::Group;

struct Sandbox {
    dir: PathBuf,
    project: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("prw-share-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let claude = dir.join("claude");
        let project = claude.join("projects").join("-work-demo");
        fs::create_dir_all(&project).unwrap();
        std::env::set_var("CLAUDE_CONFIG_DIR", &claude);
        std::env::set_var("HOME", &dir);
        Self { dir, project }
    }

    fn claude_line(id: &str, at: i64, output_tokens: u64, model: &str) -> String {
        json!({
            "requestId": format!("req-{id}"),
            "timestamp": clock::stamp(at),
            "message": {
                "id": format!("msg-{id}"),
                "model": model,
                "usage": { "output_tokens": output_tokens }
            }
        })
        .to_string()
    }

    fn agy_line(step: u64, at: i64, output_tokens: u64) -> String {
        json!({
            "step_index": step,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": clock::stamp(at),
            "model": "gemini-4-neon-high",
            "input_tokens": 0,
            "cache_read_tokens": 0,
            "output_tokens": output_tokens
        })
        .to_string()
    }

    fn write_claude(&self, rel: &str, lines: &[String]) -> PathBuf {
        let path = self.project.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, format!("{}\n", lines.join("\n"))).unwrap();
        path
    }

    fn write_agy(&self, conv: &str, lines: &[String]) -> PathBuf {
        let path = self
            .dir
            .join(".gemini")
            .join("antigravity-cli")
            .join("brain")
            .join(conv)
            .join(".system_generated")
            .join("logs")
            .join("transcript_full.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("{}\n", lines.join("\n"))).unwrap();
        path
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn shared_conversation_counts_once_in_total_and_slices_per_session() {
    let box_ = Sandbox::new("shared-conv");
    let now = clock::now();
    let week_start = now - 3600;
    let plan_began = week_start + 100;
    let build_began = week_start + 400;

    box_.write_claude(
        "conv-1.jsonl",
        &[
            Sandbox::claude_line("r1", plan_began + 10, 20, "claude-opus-4"),
            Sandbox::claude_line("r2", plan_began + 20, 20, "claude-opus-4"),
            Sandbox::claude_line("r3", plan_began + 30, 20, "claude-opus-4"),
            Sandbox::claude_line("r4", build_began + 10, 20, "claude-sonnet-4"),
            Sandbox::claude_line("r5", build_began + 20, 20, "claude-sonnet-4"),
        ],
    );

    let plan = Pass {
        kind: "plan".into(),
        claude: "conv-1".into(),
        cli: Cli::Claude,
        folder: String::new(),
        began: plan_began,
        live: false,
        ended: Some(build_began - 10),
    };
    let build = Pass {
        kind: "build".into(),
        claude: "conv-1".into(),
        cli: Cli::Claude,
        folder: String::new(),
        began: build_began,
        live: true,
        ended: None,
    };
    let list = [plan.clone(), build.clone()];
    let passes = Passes::of_since(&list, i64::MIN);

    assert!((passes.total(week_start) - 420.0).abs() < 0.01);
    assert!((passes.units_of(&plan) - 300.0).abs() < 0.01);
    assert!((passes.units_of(&build) - 120.0).abs() < 0.01);

    let rows = passes.by_kind(week_start);
    let plan_row = rows.iter().find(|(k, _)| k == "plan").unwrap();
    let build_row = rows.iter().find(|(k, _)| k == "build").unwrap();
    assert!((plan_row.1.units - 300.0).abs() < 0.01);
    assert!((build_row.1.units - 120.0).abs() < 0.01);

    let week_lines = Group::lines_typed(&list, now, &[Cli::Claude]);
    let w_plan = week_lines.iter().find(|l| l.kind == "plan").unwrap();
    let w_build = week_lines.iter().find(|l| l.kind == "build").unwrap();
    assert_eq!(w_plan.units, Some(300));
    assert_eq!(w_build.units, Some(120));

    let agy_id = "11111111-1111-1111-1111-111111111111";
    box_.write_agy(
        agy_id,
        &[
            Sandbox::agy_line(1, plan_began + 10, 20),
            Sandbox::agy_line(2, plan_began + 20, 20),
            Sandbox::agy_line(3, plan_began + 30, 20),
            Sandbox::agy_line(4, build_began + 10, 20),
            Sandbox::agy_line(5, build_began + 20, 20),
        ],
    );
    let agy_passes = [
        Pass {
            kind: "plan".into(),
            claude: agy_id.into(),
            cli: Cli::Agy,
            folder: String::new(),
            began: plan_began,
            live: false,
            ended: Some(build_began - 10),
        },
        Pass {
            kind: "build".into(),
            claude: agy_id.into(),
            cli: Cli::Agy,
            folder: String::new(),
            began: build_began,
            live: true,
            ended: None,
        },
    ];
    let agy_total = Passes::agy_units_since(&agy_passes, week_start);
    assert!((agy_total - 500.0).abs() < 0.01, "got {agy_total}");
}

#[test]
fn conversation_use_includes_nested_helpers_even_when_only_helper_is_fresh() {
    let box_ = Sandbox::new("helpers");
    let now = clock::now();
    let since = now - 600;

    let parent = box_.write_claude(
        "conv-h.jsonl",
        &[Sandbox::claude_line("p1", since + 10, 20, "claude-opus-4")],
    );
    box_.write_claude(
        "conv-h/subagents/agent-a1.jsonl",
        &[Sandbox::claude_line("h1", since + 20, 40, "claude-opus-4")],
    );
    box_.write_claude(
        "conv-h/subagents/workflows/x/agent-w1.jsonl",
        &[Sandbox::claude_line("h2", since + 30, 60, "claude-opus-4")],
    );

    let pass = Pass {
        kind: "build".into(),
        claude: "conv-h".into(),
        cli: Cli::Claude,
        folder: String::new(),
        began: since,
        live: true,
        ended: None,
    };
    let passes = Passes::of_since(&[pass], i64::MIN);
    assert!((passes.total(since) - 600.0).abs() < 0.01);

    let old_time = SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(now - 3600).unwrap());
    let parent_file = fs::OpenOptions::new().write(true).open(&parent).unwrap();
    parent_file.set_modified(old_time).unwrap();
    assert!((passes.total(since) - 600.0).abs() < 0.01);
}

#[test]
fn span_learn_counts_helpers_and_overwrites_stale_value_at_ten_percent_only() {
    let box_ = Sandbox::new("learn-helpers");
    let now = clock::now();
    let week_reset = now + 3 * 86_400;
    let week_start = week_reset - Span::Week.length();

    box_.write_claude(
        "conv-l.jsonl",
        &[Sandbox::claude_line(
            "p1",
            week_start + 100,
            20,
            "claude-opus-4",
        )],
    );
    box_.write_claude(
        "conv-l/subagents/agent-1.jsonl",
        &[Sandbox::claude_line(
            "h1",
            week_start + 200,
            40,
            "claude-opus-4",
        )],
    );
    box_.write_claude(
        "conv-l/subagents/workflows/x/agent-2.jsonl",
        &[Sandbox::claude_line(
            "h2",
            week_start + 300,
            60,
            "claude-opus-4",
        )],
    );

    let state_path = box_.dir.join("state");
    fs::create_dir_all(&state_path).unwrap();
    let state_dir = StateDir::new(state_path);
    let mut conn = store::open(&state_dir.db()).unwrap();
    Keep::on(&conn)
        .note_put("usage-per-point", "week", "5.0")
        .unwrap();

    let nine = Reading {
        week: 9.0,
        week_reset,
        window: None,
        window_reset: None,
        kind: None,
        at: now,
        estimated: false,
        waiting: None,
    };
    Span::save_learned(&mut conn, &Span::measure(&nine)).unwrap();
    assert_eq!(Span::Week.learned(&conn).unwrap(), Some(5.0));

    let ten = Reading {
        week: 10.0,
        window: Some(15.0),
        window_reset: Some(now + 3600),
        ..nine
    };
    let listed_before = prw_core::cli::log::SessionLog::folders_listed();
    Span::save_learned(&mut conn, &Span::measure(&ten)).unwrap();
    assert_eq!(
        prw_core::cli::log::SessionLog::folders_listed() - listed_before,
        1
    );
    let learned = Span::Week.learned(&conn).unwrap().unwrap();
    assert!((learned - 60.0).abs() < 0.01, "got {learned}");
}

#[test]
fn agy_share_splits_pool_units_and_ignores_other_pools_and_mine_passes() {
    let box_ = Sandbox::new("agy-share");
    let now = clock::now();
    let since = now - 3600;
    let agy_line_model = |step: u64, at: i64, output_tokens: u64, model: &str| {
        json!({
            "step_index": step,
            "source": "MODEL",
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": clock::stamp(at),
            "model": model,
            "input_tokens": 0,
            "cache_read_tokens": 0,
            "output_tokens": output_tokens
        })
        .to_string()
    };

    box_.write_agy(
        "prw-gemini",
        &[agy_line_model(1, since + 60, 60, "gemini-4-neon-high")],
    );
    box_.write_agy(
        "user-gemini",
        &[agy_line_model(1, since + 120, 140, "gemini-4-neon-high")],
    );
    box_.write_agy(
        "prw-claude",
        &[agy_line_model(1, since + 180, 100, "claude-opus-4")],
    );

    let passes = [
        Pass {
            kind: "build".into(),
            claude: "prw-gemini".into(),
            cli: Cli::Agy,
            folder: String::new(),
            began: since,
            live: false,
            ended: Some(now),
        },
        Pass {
            kind: "mine".into(),
            claude: "user-gemini".into(),
            cli: Cli::Agy,
            folder: String::new(),
            began: since,
            live: false,
            ended: Some(now),
        },
        Pass {
            kind: "review".into(),
            claude: "prw-claude".into(),
            cli: Cli::Agy,
            folder: String::new(),
            began: since,
            live: false,
            ended: Some(now),
        },
    ];
    let brain = box_
        .dir
        .join(".gemini")
        .join("antigravity-cli")
        .join("brain");
    let gemini = Passes::agy_share_in(&brain, &passes, SourceId::AgyGemini, since, now, 40.0);
    assert!((gemini - 12.0).abs() < 1e-6, "got {gemini}");
    let claude = Passes::agy_share_in(&brain, &passes, SourceId::AgyClaude, since, now, 40.0);
    assert!((claude - 40.0).abs() < 1e-6, "got {claude}");
}
