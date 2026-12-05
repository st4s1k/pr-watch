use crate::sessionkit;
use prw_dev::reader::settings::Source;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::session::cloud::{CloudTask, BLOCKER};
use prw_dev::session::{End, Opts, Session};
use serde_json::Value;
use sessionkit::{answered, world, Fake, HoldFlags, ItemFlags};

const READY: &str = "READY abc1234 build\n";
const STARTED: &str =
    "Session ID: session_01AB\nView: https://claude.ai/code/session_01AB?from=cli&m=0\n";
const LINK: &str = "https://claude.ai/code/session_01AB";
const BRANCH: &str = "cloud/testfix/fix-a-test-1";

fn opts<'a>() -> Opts<'a> {
    Opts {
        item: "Fix a test".into(),
        cloud: Some(CloudTask {
            task: "BUILD IT".into(),
            branch: BRANCH.into(),
            wait_minutes: 3.0,
        }),
        ..Opts::default()
    }
}

fn run(w: &mut Fake) -> End {
    Session::run(w, "Do it.", "build", opts())
}

fn mac_only() -> Fake {
    Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Subscription]),
        ..world(&[answered(READY)])
    }
}

fn said(w: &Fake, words: &str) -> bool {
    w.said.iter().any(|line| line.contains(words))
}

fn bins(w: &Fake) -> Vec<&str> {
    w.calls.iter().map(|call| call.bin.as_str()).collect()
}

#[test]
fn a_cloud_lane_on_the_subscription_step_starts_a_cloud_session_and_no_claude() {
    let mut w = Fake {
        cloud_out: [STARTED].into(),
        cloud_tips: [None, Some(("abc1234", "Fix a test\n\nREADY"))].into(),
        ..mac_only()
    };
    let end = run(&mut w);
    assert_eq!(end.result, "READY abc1234 Fix a test");
    assert_eq!(w.cloud_tasks, ["BUILD IT"]);
    assert_eq!(w.calls.len(), 0, "no local claude: {:?}", bins(&w));
    assert_eq!(w.slept, [60], "it looked again after a minute");
    assert!(said(
        &w,
        &format!("build session: cloud {LINK} on {BRANCH}")
    ));
    assert!(said(&w, "no Mac item to compare"), "{:?}", w.said);
    let source: Value = serde_json::from_str(&w.files[&format!("{}.source", end.answer)]).unwrap();
    assert_eq!(
        (source["source"].as_str(), source["link"].as_str()),
        (Some("cloud"), Some(LINK))
    );
}

#[test]
fn a_cloud_lane_with_no_room_at_the_usage_gate_starts_nothing_in_the_cloud() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![
            Step::Agy(Pool::Gemini, Way::Subscription),
            Step::Subscription,
        ]),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room: true,
        refill: 3,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w);
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(w.cloud_tasks.len(), 0);
    assert_eq!(bins(&w), ["agy"]);
}

#[test]
fn a_cloud_lane_whose_order_picks_the_api_credit_runs_the_local_session() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(vec![Step::Api, Step::Subscription]),
        api_ready: true,
        ..world(&[answered(READY)])
    };
    let end = run(&mut w);
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(w.cloud_tasks.len(), 0);
    assert_eq!(bins(&w), ["api"]);
}

#[test]
fn a_prompt_that_names_a_company_runs_on_the_mac_and_says_why() {
    let mut w = Fake {
        item: ItemFlags {
            company: true,
            ..ItemFlags::default()
        },
        ..mac_only()
    };
    let end = run(&mut w);
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(w.cloud_tasks.len(), 0);
    assert_eq!(bins(&w), ["claude"]);
    assert!(
        said(
            &w,
            "build session: runs on this machine, the prompt names a company or the config is unread"
        ),
        "{:?}",
        w.said
    );
}

#[test]
fn a_start_with_no_link_says_what_the_cli_said_and_asks_for_nothing() {
    for out in [
        "Uploading a bundle of your repository...\n",
        "Not uploading this working tree: git is older than 2.31\n",
        "Error: --cloud requires an interactive terminal.\n",
    ] {
        let mut w = Fake {
            cloud_out: [out].into(),
            ..mac_only()
        };
        let end = run(&mut w);
        assert_eq!(end.result, "READY abc1234 build", "{out}");
        assert_eq!(bins(&w), ["claude"], "{out}");
        assert!(
            said(&w, &format!("no cloud session started: {}", out.trim_end())),
            "{out}: {:?}",
            w.said
        );
        assert!(!said(&w, "GitHub App"), "{out}: {:?}", w.said);
        assert_eq!(w.cloud_blocks.len(), 0, "{out}");
    }
}

#[test]
fn a_start_that_timed_out_says_so_and_asks_for_nothing() {
    let mut w = Fake {
        cloud_timeout: Some(180),
        ..mac_only()
    };
    let end = run(&mut w);
    assert_eq!(end.result, "READY abc1234 build");
    assert!(said(&w, "timed out after 180 s"), "{:?}", w.said);
    assert!(!said(&w, "GitHub App"), "{:?}", w.said);
    assert_eq!(w.cloud_blocks.len(), 0);
}

#[test]
fn an_output_that_names_the_github_app_asks_for_the_app() {
    let mut w = Fake {
        cloud_out: ["Error: the Claude GitHub App is not installed on st4s1k/pr-watch\n"].into(),
        ..mac_only()
    };
    let end = run(&mut w);
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&w), ["claude"]);
    assert_eq!(w.cloud_blocks, [BLOCKER]);
    assert!(said(&w, BLOCKER), "{:?}", w.said);
}

#[test]
fn a_cloud_failed_that_needs_macos_builds_on_the_mac_once() {
    let mut w = Fake {
        cloud_out: [STARTED].into(),
        cloud_tips: [Some(("abc1234", "FAILED tests need macOS"))].into(),
        ..mac_only()
    };
    let end = run(&mut w);
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(w.cloud_tasks.len(), 1);
    assert_eq!(bins(&w), ["claude"]);
    assert!(said(&w, "needs macOS"), "{:?}", w.said);
}

#[test]
fn any_other_cloud_failed_ends_failed() {
    let mut w = Fake {
        cloud_out: [STARTED].into(),
        cloud_tips: [Some((
            "abc1234",
            "Fix a test\n\nFAILED plan wrong: no such file",
        ))]
        .into(),
        ..mac_only()
    };
    let end = run(&mut w);
    assert_eq!(end.result, "FAILED Fix a test · plan wrong: no such file");
    assert_eq!(w.calls.len(), 0);
}

#[test]
fn a_cloud_session_with_no_branch_by_the_hung_time_builds_on_the_mac() {
    let mut w = Fake {
        cloud_out: [STARTED].into(),
        ..mac_only()
    };
    let end = run(&mut w);
    assert_eq!(end.result, "READY abc1234 build");
    assert_eq!(bins(&w), ["claude"]);
    assert_eq!(
        w.slept.iter().sum::<u64>(),
        180,
        "it waited the three minutes"
    );
    assert!(said(
        &w,
        &format!("build session: cloud session silent, {LINK}")
    ));
}

#[test]
fn a_stop_while_the_cloud_session_runs_ends_the_wait() {
    let mut w = Fake {
        cloud_out: [STARTED].into(),
        came: |_, slept| slept >= 1,
        ..mac_only()
    };
    let end = Session::run(
        &mut w,
        "Do it.",
        "build",
        Opts {
            ends: "tools".into(),
            ..opts()
        },
    );
    assert!(end.stopped);
    assert_eq!(w.calls.len(), 0);
}

const GB: u64 = 1024 * 1024 * 1024;

#[test]
fn a_cloud_build_line_names_the_mac_ram_peak_seen_while_it_waited() {
    let mut w = Fake {
        cloud_out: [STARTED].into(),
        cloud_tips: [None, None, Some(("abc1234", "READY"))].into(),
        rams: [11 * GB, 14 * GB, 12 * GB].into(),
        ..mac_only()
    };
    let end = run(&mut w);
    assert!(said(&w, "RAM peak 14.0 GB"), "{:?}", w.said);
    assert_eq!(
        w.files[&format!("{}.ram", end.answer)].trim(),
        (14 * GB).to_string()
    );
}

#[test]
fn a_local_build_line_names_the_ram_peak_its_answer_file_holds() {
    let mut w = mac_only();
    w.files.insert(
        format!("{}.ram", sessionkit::ANSWER),
        "22980000000\n".into(),
    );
    let end = Session::run(&mut w, "Do it.", "build", Opts::default());
    assert_eq!(end.result, "READY abc1234 build");
    assert!(said(&w, "· RAM peak 21.4 GB"), "{:?}", w.said);
    let mut none = mac_only();
    Session::run(&mut none, "Do it.", "build", Opts::default());
    assert!(!said(&none, "RAM peak"), "{:?}", none.said);
}
