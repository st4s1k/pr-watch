//! What a private pass is, in the lines `self-start` prints: the first review of the PR, a full review again (Review
//! now at a head reviewed before), or a recheck since the head the last review read, with the range to read. A recheck
//! reads that range and the code it calls and that calls it, checks each earlier finding, and raises a new one outside
//! the range only for a real defect.
//!
//! Why (the maintainer, 2026-10-10): after a fix the private review always found something else, because each push got
//! a fresh full review that looked at what the last one did not.
use prw_core::github::Github;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;

/// `git range-diff` pairs each commit with its old self, however much its patch changed.
const PAIRED: &str = "--creation-factor=100";

fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

/// The `pass:` line, and a recheck's `range:` line. `since`: the head the last private review read (none: the PR was
/// never reviewed here); `head`: the head now; `base`: the PR's base branch.
pub fn lines(repo: &Repo, pr: &PrKey, base: &str, (since, head): (&str, &str)) -> Vec<String> {
    let number = pr.number();
    if since.is_empty() {
        return vec!["pass: a full review: the first private review of this PR".into()];
    }
    if since == head {
        return vec![format!(
            "pass: a full review: Review now at {}, the head reviewed before: review the whole PR as a first review",
            short(since)
        )];
    }
    let pass = format!("pass: a recheck since {}", short(since));
    let ahead = Github::find()
        .and_then(|github| github.pr(repo, pr.number()).compare(since, head))
        .is_ok_and(|status| status == "ahead" || status == "identical");
    let range = if ahead {
        format!(
            "range: `prw read pr {} {number} range {since} {head}` (what changed since the last review)",
            repo.name
        )
    } else {
        format!("range: git range-diff {PAIRED} origin/{base} {since} {head} (the PR's commits at the last review against its commits now, each paired with its old self however much its patch changed: rebased or rewritten since; a bad revision: git fetch origin first)")
    };
    vec![pass, range]
}
