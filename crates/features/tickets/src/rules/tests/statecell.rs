use super::StateCell;
use crate::rules::dev::Dev;
use crate::rules::pull::Pull;
use crate::rules::pullstate::PullState;

fn pull(state: PullState) -> Pull {
    Pull {
        ticket: "ABC-13".into(),
        state,
        ..Pull::default()
    }
}

fn merged(sha: &str, dev: Dev) -> Pull {
    pull(PullState::Merged {
        sha: sha.into(),
        dev,
    })
}

#[test]
fn a_merged_pull_now_closed_reads_closed_with_no_commit() {
    assert_eq!(
        StateCell::next("Merged (abc1234)", &pull(PullState::Closed)),
        Some("Closed".into())
    );
}

#[test]
fn a_merge_at_another_commit_replaces_the_one_written_and_a_shorter_same_one_keeps_it() {
    assert_eq!(
        StateCell::next("Merged (abc1234)", &merged("def5678", Dev::Unknown)),
        Some("Merged (`def5678`)".into())
    );
    assert_eq!(
        StateCell::next("Merged (abc1234567)", &merged("abc1234", Dev::Unknown)),
        None
    );
}

#[test]
fn a_dev_deploy_running_stays_written_while_the_merge_still_waits_for_dev() {
    let running = "Merged (abc1234), dev deploy running";
    assert_eq!(
        StateCell::next(running, &merged("abc1234", Dev::Waits)),
        None
    );
    assert_eq!(
        StateCell::next(running, &merged("abc1234", Dev::In)),
        Some("Merged (`abc1234`), in dev".into())
    );
    assert_eq!(
        StateCell::next(running, &merged("abc1234", Dev::Unknown)),
        Some("Merged (`abc1234`)".into())
    );
}
