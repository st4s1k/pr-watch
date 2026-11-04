//! What a PR of yours lacks of its base, for its red line ("behind main, lacks 3 commits"), and the checks other PRs
//! into the same base ran that a blocked PR never ran (bin/myprs/behind.py and missingchecks.py are the reference).
//! Only a hint for the card: a failed call is no count, never a failed read.
use prw_pr::picture::Picture;
use serde_json::Value;

/// The repo's own Stale main check is never CI: it is no missing check.
const NOT_CI: &str = "stale main";

/// The names of the checks on a PR's last commit, as GraphQL gave them.
pub fn ran(node: &Value) -> Vec<String> {
    node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|context| {
            ["context", "name"]
                .iter()
                .filter_map(|key| context[key].as_str())
                .map(str::trim)
                .find(|name| !name.is_empty())
        })
        .map(String::from)
        .collect()
}

fn open(pic: &Picture) -> bool {
    !pic.merged && !pic.closed
}

/// While GitHub blocks a PR of yours: the checks the other open PRs into its base ran that it never ran, each once.
pub fn fill_missing(pictures: &mut [Picture], ran: &[Vec<String>]) {
    let found: Vec<Vec<String>> = pictures
        .iter()
        .enumerate()
        .map(|(at, pic)| {
            if !(pic.mine && open(pic) && pic.merge_state == "BLOCKED") {
                return Vec::new();
            }
            let mut names: Vec<String> = Vec::new();
            for (other, theirs) in pictures.iter().zip(ran) {
                if other.key == pic.key || other.base != pic.base || !open(other) {
                    continue;
                }
                for name in theirs {
                    let new = !ran[at].contains(name)
                        && !name.eq_ignore_ascii_case(NOT_CI)
                        && !names.contains(name);
                    if new {
                        names.push(name.clone());
                    }
                }
            }
            names
        })
        .collect();
    for (pic, names) in pictures.iter_mut().zip(found) {
        pic.missing_checks = names;
    }
}

/// Whether a PR of yours needs the compare: the repo's Stale main check is red, or the repo has none.
pub fn wanted(pic: &Picture) -> bool {
    pic.mine
        && open(pic)
        && pic
            .stale_main
            .as_ref()
            .is_none_or(|stale| stale.state == "red")
}

/// The base's head when an open PR of the repo has the base as its branch: its head and number.
pub fn sibling_tip(pictures: &[Picture], base: &str) -> Option<(String, u64)> {
    pictures
        .iter()
        .find(|pic| open(pic) && pic.branch == base)
        .map(|pic| (pic.head.clone(), number_of(&pic.key)))
}

fn number_of(key: &str) -> u64 {
    key.rsplit('#')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// `gh api` for the head of a branch that no open PR of the read has.
pub fn tip_args(repo: &str, base: &str) -> Vec<String> {
    [
        "api",
        &format!("repos/{repo}/branches/{base}"),
        "--jq",
        ".commit.sha",
    ]
    .map(String::from)
    .to_vec()
}

/// `gh api` for how far `head` is behind `tip`.
pub fn compare_args(repo: &str, tip: &str, head: &str) -> Vec<String> {
    [
        "api",
        &format!("repos/{repo}/compare/{tip}...{head}?per_page=1"),
        "--jq",
        "{behind: .behind_by, base: .merge_base_commit.sha}",
    ]
    .map(String::from)
    .to_vec()
}

/// (commits behind, the short sha the branch left its base at) from the compare's answer.
pub fn compared(out: &str) -> (u32, String) {
    let read: Value = serde_json::from_str(out).unwrap_or_default();
    (
        u32::try_from(read["behind"].as_u64().unwrap_or(0)).unwrap_or(0),
        read["base"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(7)
            .collect(),
    )
}
