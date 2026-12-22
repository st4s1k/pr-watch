use crate::sessionkit::{answered, run_session, world};
use prw_dev::cmds::usage::figures::Figures;
use prw_dev::reader::quota::{Limit, Quota, Span};
use prw_dev::reader::settings::{
    self as board_settings, HeldPool, Settings as BoardSettings, Source,
};
use prw_dev::reader::sources::{Orders, Pool, Step, Way};
use prw_dev::session::chain::{Chain, ChainSources};
use prw_dev::session::masters::Masters;
use prw_dev::session::pool::KeyRest;
use prw_dev::session::sourcepick::{OnGate, Pick, SourcePick, SourceState, WaitWhy};
use prw_dev::session::world::Real;
use prw_dev::session::{Opts, Settings};
use std::path::Path;

const NEON: &str = "gemini-4-neon";
const CSUB: Step = Step::Agy(Pool::Claude, Way::Subscription);
const GSUB: Step = Step::Agy(Pool::Gemini, Way::Subscription);
const CAPI: Step = Step::Agy(Pool::Claude, Way::Api);
const GAPI: Step = Step::Agy(Pool::Gemini, Way::Api);
const API: Step = Step::Api;
const SUB: Step = Step::Subscription;

#[derive(Clone, Copy, PartialEq, Eq)]
enum QuotaKind {
    Ok,
    Empty,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CreditKind {
    Ok,
    UsedUp,
    Expired,
}

fn row_at(model: &str, effort: &str) -> Settings {
    Settings {
        model: model.into(),
        effort: effort.into(),
        flows: "off".into(),
    }
}

fn default_cells() -> Vec<(Step, Settings)> {
    vec![
        (CSUB, row_at("sonnet", "medium")),
        (GSUB, row_at(NEON, "medium")),
        (SUB, row_at("sonnet", "medium")),
        (API, row_at("sonnet", "medium")),
        (CAPI, row_at("sonnet", "medium")),
        (GAPI, row_at(NEON, "medium")),
    ]
}

struct DiskFixture<'a> {
    order: &'a [Step],
    pinned: Option<Step>,
    masters: Masters,
    rested: Option<Step>,
    quota: QuotaKind,
    credit: CreditKind,
    week_full: bool,
    gate_held: &'a [Step],
    gate_fallback: bool,
    now: jiff::Timestamp,
}

fn write_state_files(dir: &Path, f: &DiskFixture) {
    let orders = Orders {
        plan: f.order.to_vec(),
        build: f.order.to_vec(),
        mirror: true,
        gate_fallback: f.gate_fallback,
        pinned: f.pinned,
    };
    orders.write(dir).unwrap();
    std::fs::write(
        dir.join(prw_dev::reader::agy::FILE),
        serde_json::json!({
            "keys": { "gemini": true, "claude": true },
            "models": [
                { "value": "claude-sonnet-5-5", "name": "Claude Sonnet 5.5", "efforts": ["low", "medium", "high"] },
                { "value": "claude-opus-5-5", "name": "Claude Opus 5.5", "efforts": ["low", "medium", "high"] },
                { "value": "gemini-4-neon", "name": "Gemini 4 Neon", "efforts": ["low", "medium", "high", "xhigh"] }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let on_map: serde_json::Map<String, serde_json::Value> = Step::ALL
        .into_iter()
        .map(|step| {
            (
                step.word().to_string(),
                serde_json::json!(f.masters.is_on(step)),
            )
        })
        .collect();
    std::fs::write(
        dir.join("sources-on.json"),
        serde_json::Value::Object(on_map).to_string(),
    )
    .unwrap();
    if let Some(rest) = f.rested {
        let word = rest.word();
        std::fs::write(
            dir.join(format!("{word}-until")),
            format!("{}\n", f.now.as_second() + 3600),
        )
        .unwrap();
    }
    match f.quota {
        QuotaKind::Ok => {
            let q = Quota {
                at: f.now.as_second(),
                limits: vec![
                    Limit {
                        family: "Claude".into(),
                        span: Span::FiveHours,
                        left: Some(80.0),
                        refill: String::new(),
                    },
                    Limit {
                        family: "Gemini".into(),
                        span: Span::FiveHours,
                        left: Some(80.0),
                        refill: String::new(),
                    },
                ],
                error: None,
            };
            std::fs::write(
                dir.join(".progress-quota.json"),
                serde_json::to_string(&q).unwrap(),
            )
            .unwrap();
        }
        QuotaKind::Empty => {
            let refill = (f.now + jiff::SignedDuration::from_hours(1)).to_string();
            let q = Quota {
                at: f.now.as_second(),
                limits: vec![
                    Limit {
                        family: "Claude".into(),
                        span: Span::FiveHours,
                        left: Some(0.0),
                        refill: refill.clone(),
                    },
                    Limit {
                        family: "Gemini".into(),
                        span: Span::FiveHours,
                        left: Some(0.0),
                        refill,
                    },
                ],
                error: None,
            };
            std::fs::write(
                dir.join(".progress-quota.json"),
                serde_json::to_string(&q).unwrap(),
            )
            .unwrap();
        }
        QuotaKind::Unknown => {}
    }
    let used_at = match f.credit {
        CreditKind::Ok => None,
        CreditKind::UsedUp => Some(f.now - jiff::SignedDuration::from_mins(10)),
        CreditKind::Expired => Some(f.now - jiff::SignedDuration::from_mins(70)),
    };
    if let Some(at) = used_at {
        let ts = at.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
        std::fs::write(
            dir.join("api-credit.json"),
            serde_json::json!({ "used_up_at": ts }).to_string(),
        )
        .unwrap();
    }
    if f.week_full {
        let fig = Figures {
            week: 100.0,
            week_used: Some(100.0),
            ..Figures::default()
        };
        std::fs::write(
            dir.join(".progress-usage"),
            serde_json::to_string(&Ok::<Figures, String>(fig)).unwrap(),
        )
        .unwrap();
    }
    if !f.gate_held.is_empty() {
        let future = (f.now + jiff::SignedDuration::from_hours(2))
            .strftime("%Y-%m-%dT%H:%M:%SZ")
            .to_string();
        let look = f.now.strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
        let mut pools = serde_json::Map::new();
        for step in f.gate_held {
            pools.insert(
                step.word().to_string(),
                serde_json::json!({
                    "since": look,
                    "week_reset": future,
                    "goes_on": future,
                    "next_look": look,
                }),
            );
        }
        std::fs::write(
            dir.join("gate-pools.json"),
            serde_json::Value::Object(pools).to_string(),
        )
        .unwrap();
    }
}

#[test]
fn source_pick_table_and_both_disk_loaders_agree() {
    let now = jiff::Timestamp::now();
    let cells = default_cells();

    let orders: &[&[Step]] = &[
        &[SUB],
        &[API],
        &[CSUB],
        &[GSUB],
        &[CAPI],
        &[GAPI],
        &[SUB, API],
        &[CSUB, SUB],
        &[CSUB, GSUB, SUB],
        &[GSUB, API, SUB],
        &[GAPI, SUB],
    ];
    let masters_list = [
        Masters::ALL,
        Masters::ALL.with(CSUB, false),
        Masters::ALL.with(SUB, false),
        Masters::NONE,
    ];
    let rests = [None, Some(CSUB), Some(GSUB), Some(SUB)];
    let quotas = [QuotaKind::Ok, QuotaKind::Empty, QuotaKind::Unknown];
    let credits = [CreditKind::Ok, CreditKind::UsedUp, CreditKind::Expired];
    let pins = [None, Some(GSUB), Some(CSUB)];

    let mut checked = 0usize;
    for (o_idx, &order) in orders.iter().enumerate() {
        for (m_idx, &masters) in masters_list.iter().enumerate() {
            for &rested in &rests {
                for &quota in &quotas {
                    for &credit in &credits {
                        for &week_full in &[false, true] {
                            for &gate_held_sub in &[false, true] {
                                for &on_gate in &[OnGate::Wait, OnGate::Fallback] {
                                    for &pinned in &pins {
                                        if rested.is_some()
                                            && (quota != QuotaKind::Ok
                                                || credit != CreditKind::Ok
                                                || week_full
                                                || gate_held_sub)
                                        {
                                            continue;
                                        }
                                        if quota != QuotaKind::Ok
                                            && (credit != CreditKind::Ok
                                                || week_full
                                                || gate_held_sub)
                                        {
                                            continue;
                                        }
                                        if credit != CreditKind::Ok && (week_full || gate_held_sub)
                                        {
                                            continue;
                                        }
                                        if pinned.is_some() && (week_full || m_idx > 1) {
                                            continue;
                                        }
                                        if o_idx > 2
                                            && m_idx == 3
                                            && (week_full
                                                || gate_held_sub
                                                || on_gate == OnGate::Fallback)
                                        {
                                            continue;
                                        }
                                        let held_vec: Vec<Step> = if gate_held_sub {
                                            vec![SUB, CSUB]
                                        } else {
                                            vec![]
                                        };
                                        let dir =
                                            std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
                                                .join(format!(
                                                    "sp-tbl-{}-{o_idx}-{m_idx}-{checked}",
                                                    std::process::id()
                                                ));
                                        let _ = std::fs::remove_dir_all(&dir);
                                        std::fs::create_dir_all(&dir).unwrap();
                                        write_state_files(
                                            &dir,
                                            &DiskFixture {
                                                order,
                                                pinned,
                                                masters,
                                                rested,
                                                quota,
                                                credit,
                                                week_full,
                                                gate_held: &held_vec,
                                                gate_fallback: on_gate == OnGate::Fallback,
                                                now,
                                            },
                                        );
                                        let bs: BoardSettings = board_settings::read(
                                            &mut prw_dev::reader::Kept::default(),
                                            &dir,
                                            &dir.join("sessions"),
                                            &dir.join("home"),
                                        );
                                        let src = ChainSources {
                                            order,
                                            pinned,
                                            cat: &bs.agy,
                                            cells: &cells,
                                            keys: bs.agy.keys,
                                        };
                                        let steps = Chain::of(
                                            &src,
                                            Source::Order,
                                            masters,
                                            &row_at("sonnet", "medium"),
                                        );
                                        let runner_state = Real::source_state(&dir, now);
                                        for &(lane_key, job_waits) in
                                            &[("", false), ("groom", true)]
                                        {
                                            let runner_pick = runner_state
                                                .as_pick(&steps, Source::Order, job_waits, false)
                                                .decide_held();
                                            let board_pick = SourcePick::new(bs.source_state(
                                                &steps,
                                                Source::Order,
                                                job_waits,
                                                now,
                                            ))
                                            .decide_held();
                                            assert_eq!(
                                                runner_pick, board_pick,
                                                "loader mismatch order={order:?} lane={lane_key:?} wf={week_full} held={gate_held_sub} gate={on_gate:?} pin={pinned:?}"
                                            );
                                            let stage = if job_waits { "plan" } else { "build" };
                                            let fallback = pinned.unwrap_or(Step::Subscription);
                                            let want_display = SourcePick::new(bs.source_state(
                                                &steps,
                                                Source::Order,
                                                job_waits,
                                                now,
                                            ))
                                            .display_step(fallback);
                                            assert_eq!(
                                                bs.first_step(lane_key, stage, "M", now),
                                                want_display
                                            );
                                        }
                                        let _ = std::fs::remove_dir_all(&dir);
                                        checked += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 100, "ran {checked} disk combinations");

    let mut w = world(&[answered("READY abcdef1 ok")]);
    w.order = Some(vec![CSUB, SUB]);
    w.agy = true;
    w.on.push_back(Masters::ALL);
    w.no_room = true;
    w.held_pools = vec![CSUB];
    w.on_gate = OnGate::Wait;
    let end = run_session(
        &mut w,
        "task",
        "build",
        Opts {
            no_source_wait: true,
            ..Opts::default()
        },
    );
    assert!(end.waits(), "session waits on gate: {}", end.result);

    let mut w2 = world(&[answered("READY abcdef1 ok")]);
    w2.order = Some(vec![CSUB, SUB]);
    w2.agy = true;
    w2.on.push_back(Masters::ALL);
    w2.no_room = true;
    w2.held_pools = vec![CSUB];
    w2.on_gate = OnGate::Wait;
    w2.item.urgent = true;
    let end2 = run_session(&mut w2, "task", "build", Opts::default());
    assert!(end2.result.starts_with("READY "), "urgent bypasses gate");
}

#[test]
fn source_pick_pure_cross_product_and_wait_reasons() {
    let now = "2026-12-17T12:00:00Z".parse::<jiff::Timestamp>().unwrap();
    let now_sec = now.as_second();
    let refill_time = now + jiff::SignedDuration::from_secs(1800);
    let empty_quota = Quota {
        at: now_sec,
        limits: vec![
            Limit {
                family: "Claude".into(),
                span: Span::FiveHours,
                left: Some(0.0),
                refill: refill_time.to_string(),
            },
            Limit {
                family: "Gemini".into(),
                span: Span::FiveHours,
                left: Some(0.0),
                refill: (now + jiff::SignedDuration::from_secs(2400)).to_string(),
            },
        ],
        error: None,
    };
    let ok_quota = Quota {
        at: now_sec,
        limits: vec![Limit {
            family: "Claude".into(),
            span: Span::FiveHours,
            left: Some(90.0),
            refill: String::new(),
        }],
        error: None,
    };
    let held_csub = [HeldPool {
        step: CSUB,
        goes_on: Some(now_sec + 900),
    }];

    let orders: &[&[Step]] = &[
        &[SUB],
        &[API],
        &[CSUB],
        &[GSUB, API, SUB],
        &[CSUB, GSUB, SUB],
        &[CAPI, GAPI, SUB],
    ];
    let mut pure_cases = 0usize;
    for &steps in orders {
        for &masters in &[Masters::ALL, Masters::ALL.with(CSUB, false), Masters::NONE] {
            for &rest_csub in &[None, Some(now_sec + 1200)] {
                for &q_kind in &[0u8, 1, 2] {
                    for &credit_at in &[None, Some(now_sec - 300)] {
                        for &week_full in &[false, true] {
                            for &job_waits in &[false, true] {
                                for &gate in &[&[][..], &held_csub[..]] {
                                    for &on_gate in &[OnGate::Wait, OnGate::Fallback] {
                                        for &urgent in &[false, true] {
                                            for &pinned in &[None, Some(GSUB), Some(CAPI)] {
                                                let quota = match q_kind {
                                                    0 => Some(&ok_quota),
                                                    1 => Some(&empty_quota),
                                                    _ => None,
                                                };
                                                let mut key_rests = [None; 6];
                                                key_rests[SourceState::step_index(CSUB)] =
                                                    rest_csub;
                                                let sp = SourcePick::new(SourceState {
                                                    steps,
                                                    pick: Source::Order,
                                                    pinned,
                                                    masters,
                                                    key_rests,
                                                    quota,
                                                    credit_used_up_at: credit_at,
                                                    week_full,
                                                    job_waits,
                                                    gate_held: gate,
                                                    on_gate,
                                                    urgent,
                                                    now,
                                                });
                                                let pick = sp.decide_held();
                                                if let Pick::Picked { step, .. } = pick {
                                                    assert!(sp.step_ready(step));
                                                    assert!(
                                                        !(!urgent
                                                            && steps.len() > 1
                                                            && step.paced()
                                                            && gate.iter().any(|h| h.step == step))
                                                    );
                                                }
                                                pure_cases += 1;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(pure_cases > 10_000, "ran {pure_cases} pure cases");

    let base_state = |steps| SourceState {
        steps,
        pick: Source::Order,
        pinned: None,
        masters: Masters::ALL,
        key_rests: [None; 6],
        quota: None,
        credit_used_up_at: None,
        week_full: false,
        job_waits: false,
        gate_held: &[],
        on_gate: OnGate::Wait,
        urgent: false,
        now,
    };

    assert!(matches!(
        SourcePick::new(SourceState {
            masters: Masters::NONE,
            ..base_state(&[SUB])
        })
        .decide_held(),
        Pick::Waits {
            why: WaitWhy::Off,
            until: None,
            waiting_on: None,
        }
    ));

    let mut rests = [None; 6];
    rests[SourceState::step_index(GAPI)] = Some(now_sec + 1500);
    assert_eq!(
        SourcePick::new(SourceState {
            key_rests: rests,
            ..base_state(&[GAPI])
        })
        .decide_held(),
        Pick::Waits {
            why: WaitWhy::RestingKey,
            until: Some(now_sec + 1500),
            waiting_on: None,
        }
    );

    assert_eq!(
        SourcePick::new(SourceState {
            quota: Some(&empty_quota),
            ..base_state(&[CSUB])
        })
        .decide_held(),
        Pick::Waits {
            why: WaitWhy::PoolEmpty(now_sec + 1800),
            until: Some(now_sec + 1800),
            waiting_on: None,
        }
    );

    assert_eq!(
        SourcePick::new(SourceState {
            credit_used_up_at: Some(now_sec - 600),
            ..base_state(&[API])
        })
        .decide_held(),
        Pick::Waits {
            why: WaitWhy::CreditUsedUp,
            until: Some(now_sec + 3000),
            waiting_on: None,
        }
    );

    assert_eq!(
        SourcePick::new(SourceState {
            week_full: true,
            job_waits: true,
            ..base_state(&[SUB])
        })
        .decide_held(),
        Pick::Waits {
            why: WaitWhy::WeekFull,
            until: None,
            waiting_on: None,
        }
    );

    let held_both = [
        HeldPool {
            step: CSUB,
            goes_on: Some(now_sec + 700),
        },
        HeldPool {
            step: SUB,
            goes_on: Some(now_sec + 2200),
        },
    ];
    assert_eq!(
        SourcePick::new(SourceState {
            gate_held: &held_both,
            ..base_state(&[CSUB, SUB])
        })
        .decide_held(),
        Pick::Waits {
            why: WaitWhy::Gate,
            until: Some(now_sec + 700),
            waiting_on: Some(CSUB),
        }
    );

    assert_eq!(
        SourcePick::new(SourceState {
            pinned: Some(GSUB),
            masters: Masters::ALL.with(GSUB, false),
            ..base_state(&[])
        })
        .decide_held(),
        Pick::Waits {
            why: WaitWhy::PinnedOff(GSUB),
            until: None,
            waiting_on: Some(GSUB),
        }
    );

    let mut mix_rests = [None; 6];
    mix_rests[SourceState::step_index(GAPI)] = Some(now_sec + 2100);
    let mix = SourcePick::new(SourceState {
        key_rests: mix_rests,
        quota: Some(&empty_quota),
        credit_used_up_at: Some(now_sec - 100),
        gate_held: &held_both,
        ..base_state(&[CSUB, GAPI, API, SUB])
    });
    assert_eq!(mix.earliest_until(), Some(now_sec + 700));
}

#[test]
fn off_step_ignores_stale_rests_and_week_full_ignores_subscription_gate_hold() {
    let now = jiff::Timestamp::now();
    let now_sec = now.as_second();
    let empty_quota = Quota {
        at: now_sec,
        limits: vec![
            Limit {
                family: "Claude".into(),
                span: Span::FiveHours,
                left: Some(0.0),
                refill: (now + jiff::SignedDuration::from_mins(25)).to_string(),
            },
            Limit {
                family: "Gemini".into(),
                span: Span::FiveHours,
                left: Some(0.0),
                refill: (now + jiff::SignedDuration::from_mins(40)).to_string(),
            },
        ],
        error: None,
    };
    let mut stale_rests = [None; 6];
    stale_rests[SourceState::step_index(CSUB)] = Some(now_sec + 900);
    stale_rests[SourceState::step_index(GAPI)] = Some(now_sec + 1200);
    let held_all = [
        HeldPool {
            step: SUB,
            goes_on: Some(now_sec + 300),
        },
        HeldPool {
            step: CSUB,
            goes_on: Some(now_sec + 500),
        },
    ];
    let base = |steps| SourceState {
        steps,
        pick: Source::Order,
        pinned: None,
        masters: Masters::NONE,
        key_rests: stale_rests,
        quota: Some(&empty_quota),
        credit_used_up_at: Some(now_sec - 100),
        week_full: false,
        job_waits: false,
        gate_held: &held_all,
        on_gate: OnGate::Wait,
        urgent: false,
        now,
    };

    assert_eq!(
        SourcePick::new(base(&[CSUB, GAPI, API, SUB])).decide_held(),
        Pick::Waits {
            why: WaitWhy::Off,
            until: None,
            waiting_on: None,
        }
    );

    let held_sub = [HeldPool {
        step: SUB,
        goes_on: Some(now_sec + 120),
    }];
    let week_pick = SourcePick::new(SourceState {
        masters: Masters::ALL.with(GSUB, false),
        key_rests: [None; 6],
        credit_used_up_at: None,
        week_full: true,
        job_waits: false,
        gate_held: &held_sub,
        ..base(&[SUB, CSUB, GSUB])
    });
    assert_eq!(week_pick.earliest_until(), Some(now_sec + 1500));
    assert_eq!(
        week_pick.decide_held(),
        Pick::Waits {
            why: WaitWhy::WeekFull,
            until: Some(now_sec + 1500),
            waiting_on: None,
        }
    );
}

#[test]
fn fallback_pools_uses_live_step_open_from_idx_and_skips_exhausted_signin() {
    let now = jiff::Timestamp::now();
    let pick = SourcePick::new(SourceState {
        steps: &[SUB, CSUB, GSUB],
        pick: Source::Order,
        pinned: None,
        masters: Masters::ALL,
        key_rests: [None; 6],
        quota: None,
        credit_used_up_at: None,
        week_full: false,
        job_waits: false,
        gate_held: &[],
        on_gate: OnGate::Fallback,
        urgent: false,
        now,
    });
    let mut open_calls = [0usize; 3];
    let mut seen_pools = Vec::new();
    let decision = pick.decide_with(
        &[false, false, false],
        |idx, _| {
            open_calls[idx] += 1;
            idx != 1
        },
        |pools| {
            seen_pools.push(pools.to_vec());
            pools.iter().copied().find(|s| *s != SUB)
        },
    );
    assert_eq!(seen_pools, vec![vec![SUB, GSUB]]);
    assert!(open_calls.iter().all(|count| *count <= 1), "{open_calls:?}");
    assert_eq!(
        decision.pick,
        Pick::Picked {
            step: GSUB,
            has_fallback: false,
        }
    );

    let mut seen_later = Vec::new();
    let decision_after_skip = pick.decide_with(
        &[true, false, false],
        |idx, _| idx != 1,
        |pools| {
            seen_later.push(pools.to_vec());
            pools.iter().copied().find(|s| *s != CSUB)
        },
    );
    assert_eq!(seen_later, vec![vec![GSUB]]);
    assert_eq!(
        decision_after_skip.pick,
        Pick::Picked {
            step: GSUB,
            has_fallback: false,
        }
    );
}

#[test]
fn the_subscription_rests_by_its_own_file_until_the_rests_end() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sp-sub-rest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let now = jiff::Timestamp::from_second(1_800_000_000).unwrap();
    let ends = now.as_second() + 3600;
    KeyRest::rest(&dir, SUB, ends, "plan or sign-in", now);
    let files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        files.iter().all(|name| !name.contains("antigravity")),
        "{files:?}"
    );

    let resting = Real::source_state(&dir, now);
    assert!(!resting.step_ready(SUB));
    assert_eq!(resting.earliest_until(&[SUB]), Some(ends));
    let Pick::Waits { why, until, .. } = resting
        .as_pick(&[SUB], Source::Order, false, false)
        .decide_held()
    else {
        panic!("a resting source is not picked")
    };
    assert_eq!((why, until), (WaitWhy::RestingKey, Some(ends)));

    let over = Real::source_state(&dir, jiff::Timestamp::from_second(ends).unwrap());
    assert!(over.step_ready(SUB));
    assert_eq!(over.earliest_until(&[SUB]), None);
    let _ = std::fs::remove_dir_all(&dir);
}
