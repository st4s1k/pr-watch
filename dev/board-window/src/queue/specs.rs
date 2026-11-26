use super::pairs::Pairs;
use super::Queue;
use regex::Regex;
use std::collections::BTreeSet;
use std::fs;
use std::sync::LazyLock;

static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"specs/([A-Za-z0-9][A-Za-z0-9._-]*\.(?:md|png|html|css|js|txt|item))")
        .expect("a fixed pattern")
});

const ALWAYS: [&str; 2] = ["design-system.md", "ts-kept.txt"];

pub struct Specs<'q>(pub &'q Queue);

impl Specs<'_> {
    fn named_in(text: &str) -> BTreeSet<String> {
        NAMED
            .captures_iter(text)
            .map(|c| c[1].to_string())
            .filter(|n| !ALWAYS.contains(&n.as_str()))
            .collect()
    }

    pub fn names(&self, rel: &str) -> BTreeSet<String> {
        let Ok(item) = self.0.pairs.read(rel) else {
            return BTreeSet::new();
        };
        Pairs::files_of(rel, &item)
            .iter()
            .filter_map(|f| fs::read_to_string(self.0.pairs.root.join(f)).ok())
            .flat_map(|t| Specs::named_in(&t))
            .collect()
    }

    pub fn drop(&self, names: &BTreeSet<String>, title: &str) -> usize {
        let waiting: Vec<String> = self
            .0
            .waiting()
            .iter()
            .flat_map(|(_, w)| Pairs::files_of("", w))
            .filter_map(|f| fs::read_to_string(self.0.pairs.root.join(f)).ok())
            .collect();
        let others: BTreeSet<String> = waiting.iter().flat_map(|t| Specs::named_in(t)).collect();
        let tracked = |n: &str| {
            self.0
                .branch
                .run(
                    &self.0.branch.repo,
                    &["ls-files", "--error-unmatch", &format!("dev/specs/{n}")],
                    "",
                )
                .ok()
        };
        let candidates: Vec<&String> = names
            .iter()
            .filter(|n| !others.contains(*n) && tracked(n))
            .collect();
        let mut pathspec: Vec<String> = vec![".".into()];
        pathspec.extend(
            candidates
                .iter()
                .map(|n| format!(":(exclude,literal)dev/specs/{n}")),
        );
        let gone: Vec<String> = candidates
            .iter()
            .filter(|n| {
                let mut args = vec!["grep", "-qIF", n.as_str(), "--"];
                args.extend(pathspec.iter().map(String::as_str));
                self.0.branch.run(&self.0.branch.repo, &args, "").status == 1
            })
            .map(|n| format!("dev/specs/{n}"))
            .collect();
        if gone.is_empty() {
            return 0;
        }
        let message = format!("Specs: {title} shipped, its spec files deleted");
        if self.0.branch.drop_from_main(&gone, &message) {
            gone.len()
        } else {
            0
        }
    }
}
