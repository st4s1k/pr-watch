//! What a PR of yours lacks of its base, for its red line ("behind main, lacks 3 commits"), and the checks other PRs
//! into the same base ran that a blocked PR never ran (bin/myprs/behind.py and missingchecks.py are the reference).
//! Only a hint for the card: a failed call is no count, never a failed read.
use crate::picture::Picture;
use crate::Error;
use prw_core::prkey::PrKey;
use serde_json::Value;

/// The repo's own Stale main check is never CI: it is no missing check.
const NOT_CI: &str = "stale main";

/// The pictures one repo's read made, filled with what they lack of their base.
pub(super) struct Behind<'a> {
    repo: &'a str,
    pictures: Vec<Picture>,
}

impl<'a> Behind<'a> {
    pub fn of(repo: &'a str, pictures: Vec<Picture>) -> Behind<'a> {
        Behind { repo, pictures }
    }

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

    /// While GitHub blocks a PR of yours: the checks the other open PRs into its base ran that it never ran, each once.
    pub fn fill_missing(&mut self, ran: &[Vec<String>]) {
        let pictures = &mut self.pictures;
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

    /// The base's head when an open PR of the repo has the base as its branch: its head and number.
    fn sibling_tip(&self, base: &str) -> Option<(String, u64)> {
        self.pictures
            .iter()
            .find(|pic| open(pic) && pic.branch == base)
            .map(|pic| (pic.head.clone(), number_of(&pic.key)))
    }

    /// `gh api` for the head of a branch that no open PR of the read has.
    fn tip_args(&self, base: &str) -> Vec<String> {
        [
            "api",
            &format!("repos/{}/branches/{base}", self.repo),
            "--jq",
            ".commit.sha",
        ]
        .map(String::from)
        .to_vec()
    }

    /// `gh api` for how far `head` is behind `tip`.
    fn compare_args(&self, tip: &str, head: &str) -> Vec<String> {
        [
            "api",
            &format!("repos/{}/compare/{tip}...{head}?per_page=1", self.repo),
            "--jq",
            "{behind: .behind_by, base: .merge_base_commit.sha}",
        ]
        .map(String::from)
        .to_vec()
    }

    /// Each picture that needs it gets what it lacks of its base: the commits behind and where it left, and the base's
    /// tip. `ask` makes one named gh call; a call that fails leaves the picture as it is.
    pub fn fill_tips(
        &mut self,
        ask: &mut impl FnMut(String, Vec<String>) -> Result<String, Error>,
    ) {
        for at in 0..self.pictures.len() {
            // The open PR a picture is built on is named at every check: the readers take 0 as "it merged or closed".
            let sibling = self.sibling_tip(&self.pictures[at].base);
            self.pictures[at].base_pr = sibling.as_ref().map_or(0, |(_, number)| *number);
            if wanted(&self.pictures[at]) {
                let pic = self.pictures[at].clone();
                let tip = match sibling {
                    Some((tip, _)) => tip,
                    None => ask(format!("{} base", pic.base), self.tip_args(&pic.base))
                        .map(|out| out.trim().to_string())
                        .unwrap_or_default(),
                };
                if tip.is_empty() {
                    continue;
                }
                let compare = self.compare_args(&tip, &pic.head);
                if let Ok(out) = ask(format!("{} compare", pic.key), compare) {
                    let (lacks, forked) = compared(&out);
                    self.pictures[at].behind_by = lacks;
                    self.pictures[at].forked = forked;
                }
                self.pictures[at].tip = tip.chars().take(7).collect();
            }
        }
    }

    pub fn into_pictures(self) -> Vec<Picture> {
        self.pictures
    }
}

fn open(pic: &Picture) -> bool {
    !pic.merged && !pic.closed
}

/// Whether a PR of yours needs the compare: the repo's Stale main check is red, or the repo has none.
fn wanted(pic: &Picture) -> bool {
    pic.mine
        && open(pic)
        && pic
            .stale_main
            .as_ref()
            .is_none_or(|stale| stale.state == "red")
}

fn number_of(key: &str) -> u64 {
    key.parse::<PrKey>().map_or(0, |pr| pr.number())
}

/// (commits behind, the short sha the branch left its base at) from the compare's answer.
fn compared(out: &str) -> (u32, String) {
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
