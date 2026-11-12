//! A reviewing lock a pass could not take off holds the merge. The sweep tries it again at each check; while GitHub
//! still refuses, it is one error in Errors, per PR, with the PR's link, and it works again once the lock is off.

use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_errors::Report;

fn source(key: &str) -> String {
    format!("end-pass:{key}:lock")
}

/// The one more try failed: the lock still blocks the merge.
pub fn still_on(state_dir: &StateDir, (repo, pr): (&Repo, &PrKey), why: &str) {
    let (key, number) = (&pr.to_string(), pr.number());
    let what = format!("{} PR {number}", repo.name);
    let mut error = Report::new(
        &source(key),
        "critical",
        &format!("{what}: reviewing lock still on after one more try: {why}"),
    );
    error.fix_hint = Some(format!(
        "It blocks the merge: dismiss that review on the PR (the link), as {}.",
        repo.me
    ));
    error.link = Some(format!("https://{}/{}/pull/{number}", repo.host, repo.repo));
    error.repo = Some(repo.name.clone());
    error.pr = i64::try_from(number).ok();
    prw_errors::report(state_dir, &error);
    log::action(&format!(
        "{what}: the lock end-pass left is still on after one more try"
    ));
}

/// The lock is off: its error works again.
pub fn off(state_dir: &StateDir, key: &str) {
    prw_errors::recovered(state_dir, &source(key));
}
