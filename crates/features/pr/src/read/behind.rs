use crate::picture::Picture;
use crate::Error;
use prw_core::prkey::PrKey;
use serde_json::Value;

const NOT_CI: &str = "stale main";

pub(super) struct Behind<'a> {
    repo: &'a str,
    pictures: Vec<Picture>,
}

impl<'a> Behind<'a> {
    pub fn of(repo: &'a str, pictures: Vec<Picture>) -> Behind<'a> {
        Behind { repo, pictures }
    }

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

    fn sibling_tip(&self, base: &str) -> Option<(String, u64)> {
        self.pictures
            .iter()
            .find(|pic| open(pic) && pic.branch == base)
            .map(|pic| (pic.head.clone(), number_of(&pic.key)))
    }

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

    pub fn fill_tips(
        &mut self,
        ask: &mut impl FnMut(String, Vec<String>) -> Result<String, Error>,
    ) {
        for at in 0..self.pictures.len() {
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
