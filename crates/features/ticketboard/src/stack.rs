//! Every open branch of the story as chains from its repo's default branch up, read from the PRs' bases: a PR on main
//! is a chain of one, a stack a longer one, and a story may have several of each, in more than one repo. Only open PRs
//! count (a merged one has left the chain); a subtask branch with no PR yet joins on the base its WORK.md names. Chains
//! that are the start of a longer one are dropped.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::facts::Facts;
use crate::subtask::Subtask;
use crate::words::{basename, keys_in};

const DEFAULT_BRANCHES: [&str; 3] = ["main", "master", "develop"];
/// A chain longer than this is a loop in the bases.
const LONGEST: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub struct StackNode {
    pub branch: String,
    pub number: Option<u64>,
    pub url: String,
    pub key: String,
    pub id: String,
    pub mine: bool,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pub repo: String,
    pub base: String,
    pub nodes: Vec<StackNode>,
}

/// A node and the branch it stands on.
#[derive(Clone)]
struct Node {
    node: StackNode,
    base: String,
}

/// The PR a node is read from: its number, page and base.
type Found = (u64, String, String);

struct Reader<'a> {
    facts: &'a dyn Facts,
    mine: BTreeMap<&'a str, &'a Subtask>,
    rows: BTreeMap<(Option<&'a Path>, &'a str), &'a Subtask>,
    seen: BTreeMap<(Option<PathBuf>, String), Node>,
}

impl Reader<'_> {
    /// The node of `branch` in `repo`: the PR given, else the open PR of the branch; read once.
    fn node(&mut self, repo: Option<&Path>, branch: &str, pr: Option<Found>, base: &str) -> Node {
        let id = (repo.map(Path::to_path_buf), branch.to_string());
        if let Some(seen) = self.seen.get(&id) {
            return seen.clone();
        }
        let found = pr.or_else(|| {
            repo.and_then(|r| {
                self.facts
                    .prs_for(r, branch)
                    .into_iter()
                    .find(|p| p.head == branch && p.state == "OPEN")
            })
            .map(|p| (p.number, p.url, p.base))
        });
        let key = keys_in(branch).into_iter().next().unwrap_or_default();
        let sub = self
            .rows
            .get(&(repo, key.as_str()))
            .or_else(|| self.mine.get(key.as_str()))
            .copied();
        let node = Node {
            base: found
                .as_ref()
                .map(|f| f.2.clone())
                .filter(|b| !b.is_empty())
                .unwrap_or_else(|| base.to_string()),
            node: StackNode {
                branch: branch.to_string(),
                number: found.as_ref().map(|f| f.0),
                url: found.as_ref().map_or(String::new(), |f| f.1.clone()),
                id: sub.map_or(String::new(), |s| s.id.clone()),
                mine: self.mine.contains_key(key.as_str()),
                title: sub.map_or(String::new(), |s| s.title.clone()),
                key,
            },
        };
        self.seen.insert(id, node.clone());
        node
    }
}

pub fn stack(facts: &dyn Facts, subs: &[Subtask]) -> Vec<Chain> {
    let mut mine: BTreeMap<&str, &Subtask> = BTreeMap::new();
    for s in subs {
        mine.entry(s.key.as_str()).or_insert(s);
    }
    // the same key may have a row in several repos
    let rows = subs
        .iter()
        .map(|s| ((s.repo.as_deref(), s.key.as_str()), s))
        .collect();
    let mut reader = Reader {
        facts,
        mine,
        rows,
        seen: BTreeMap::new(),
    };
    let mut defaults: BTreeMap<Option<&Path>, String> = BTreeMap::new();
    let mut chains: Vec<(String, String, Vec<Node>)> = Vec::new();
    for s in subs {
        let repo = s.repo.as_deref();
        let root = defaults
            .entry(repo)
            .or_insert_with(|| repo.map_or("main".to_string(), |r| facts.default_branch(r)))
            .clone();
        let is_root = |b: &str| b.is_empty() || b == root || DEFAULT_BRANCHES.contains(&b);
        let open: Vec<_> = s.prs.iter().filter(|p| p.state == "OPEN").collect();
        let starts: Vec<Option<_>> = if !open.is_empty() {
            open.into_iter().map(Some).collect()
        } else if s.has_branch {
            vec![None]
        } else {
            Vec::new()
        };
        for p in starts {
            let first = match p {
                Some(p) => reader.node(
                    repo,
                    &p.branch,
                    Some((p.number, p.url.clone(), p.base.clone())),
                    "",
                ),
                None => reader.node(repo, &s.branch, None, &s.base),
            };
            let mut path = vec![first];
            while !is_root(&path[0].base) && path.len() < LONGEST {
                let below = path[0].base.clone();
                path.insert(0, reader.node(repo, &below, None, ""));
            }
            let base = if path[0].base.is_empty() {
                root.clone()
            } else {
                path[0].base.clone()
            };
            chains.push((
                s.repo.as_deref().map_or(String::new(), basename),
                base,
                path,
            ));
        }
    }
    let names: Vec<Vec<&str>> = chains
        .iter()
        .map(|(repo, base, path)| {
            [repo.as_str(), base.as_str()]
                .into_iter()
                .chain(path.iter().map(|n| n.node.branch.as_str()))
                .collect()
        })
        .collect();
    let starts_longer = |n: &[&str]| {
        names
            .iter()
            .any(|m| m.len() > n.len() && n.iter().zip(m.iter()).all(|(a, b)| a == b))
    };
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for (i, (repo, base, path)) in chains.iter().enumerate() {
        if starts_longer(&names[i]) {
            continue;
        }
        let sig = std::iter::once(repo.as_str())
            .chain(path.iter().map(|n| n.node.branch.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
        if done.insert(sig) {
            out.push(Chain {
                repo: repo.clone(),
                base: base.clone(),
                nodes: path.iter().map(|n| n.node.clone()).collect(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use crate::board::board;
    use crate::fake::Fake;

    #[test]
    fn every_open_branch_from_its_repos_default_branch_up_two_stacks_in_one_repo_the_default_branch_by_its_real_name(
    ) {
        let b = board(&Fake::new(), "");
        let shown: Vec<_> = b
            .stack
            .iter()
            .map(|c| {
                let nodes: Vec<_> = c
                    .nodes
                    .iter()
                    .map(|n| (n.number, n.key.as_str(), n.mine))
                    .collect();
                (c.repo.as_str(), c.base.as_str(), nodes)
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("acme-platform", "main", vec![(Some(353), "ABC-101", true)]), // on main alone: a chain of one
                (
                    "acme-invoices",
                    "main",
                    vec![
                        (Some(149), "ABC-98", false),
                        (Some(150), "ABC-99", false),
                        (Some(152), "ABC-102", true)
                    ]
                )
            ]
        );
        let mut p: Value = Fake::new().fact("prs");
        p["feature/ABC-103"] = json!({"number": 153, "state": "OPEN", "baseRefName": "develop", "headRefOid": "x",
            "title": "[ABC-103] Tests", "url": "https://github.example/acme/acme-invoices/pull/153"});
        p["feature/ABC-98"]["baseRefName"] = json!("develop");
        let fake = Fake::new().with(
            json!({"prs": p, "default_branch": {"acme-invoices": "develop"}}),
            Value::Null,
        );
        let numbers: Vec<_> = board(&fake, "")
            .stack
            .into_iter()
            .filter(|c| c.repo == "acme-invoices")
            .map(|c| {
                (
                    c.base,
                    c.nodes
                        .into_iter()
                        .filter_map(|n| n.number)
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        assert_eq!(
            numbers,
            [
                ("develop".to_string(), vec![149, 150, 152]),
                ("develop".to_string(), vec![153])
            ]
        );
    }
}
