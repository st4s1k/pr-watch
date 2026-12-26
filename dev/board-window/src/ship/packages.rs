use crate::program::Program;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::process::{Command, Stdio};

pub const DEV_FILTER: &str = concat!(
    "(package(=prw-app) & (binary(=pr-watch-app) | test(/^devchat::/))) | ",
    "(package(=prw-window) & (",
    "test(/^(devchat|devpanes|profile|uikit|windowhosts|usageline)::/) | ",
    "test(/(^|::)developer::/))) | ",
    "not (package(=prw-app) | package(=prw-window))"
);

pub const GUARD_PACKAGE: &str = "codeguard";
pub const SKILL_GUARD_PACKAGE: &str = "prw-guard";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packages {
    pub dev: Vec<String>,
    pub crates: Vec<(String, String)>,
    reverse_deps: BTreeMap<String, BTreeSet<String>>,
}

struct Narrowed {
    packages: Vec<String>,
    filter: String,
}

impl Default for Packages {
    fn default() -> Self {
        Packages {
            dev: vec!["prw-app".to_string(), "prw-window".to_string()],
            crates: vec![],
            reverse_deps: BTreeMap::new(),
        }
    }
}

impl Packages {
    pub fn of(metadata: &str) -> Option<Packages> {
        let json: Value = serde_json::from_str(metadata).ok()?;
        let packages = json["packages"].as_array()?;
        let named = |package: &Value| package["name"].as_str().map(str::to_string);
        let dev: Vec<String> = packages
            .iter()
            .filter(|p| {
                p["features"]["dev"]
                    .as_array()
                    .is_some_and(|uses| uses.iter().any(|u| u == "dep:prw-dev"))
            })
            .filter_map(named)
            .collect();
        if dev.is_empty() {
            return None;
        }
        let root = Path::new(json["workspace_root"].as_str().unwrap_or(""));
        let crates = packages
            .iter()
            .filter_map(|p| {
                let manifest = Path::new(p["manifest_path"].as_str()?);
                let dir = manifest.parent()?.strip_prefix(root).ok()?;
                Some((dir.to_str()?.to_string(), named(p)?))
            })
            .collect();
        let reverse_deps = Self::reverse_deps(packages);
        Some(Packages {
            dev,
            crates,
            reverse_deps,
        })
    }

    fn reverse_deps(packages: &[Value]) -> BTreeMap<String, BTreeSet<String>> {
        let workspace: BTreeSet<&str> = packages
            .iter()
            .filter_map(|package| package["name"].as_str())
            .collect();
        let mut reverse: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for package in packages {
            let Some(dependent) = package["name"].as_str() else {
                continue;
            };
            let Some(deps) = package["dependencies"].as_array() else {
                continue;
            };
            for dep in deps {
                if !dep["source"].is_null() {
                    continue;
                }
                let Some(name) = dep["name"].as_str() else {
                    continue;
                };
                if workspace.contains(name) {
                    reverse
                        .entry(name.to_string())
                        .or_default()
                        .insert(dependent.to_string());
                }
            }
        }
        reverse
    }

    pub fn read(folder: &Path) -> Packages {
        Command::new(Program::cargo_of_env())
            .args(["metadata", "--no-deps", "--format-version=1", "--offline"])
            .current_dir(folder)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|ran| ran.status.success())
            .and_then(|ran| Self::of(&String::from_utf8_lossy(&ran.stdout)))
            .unwrap_or_default()
    }

    pub fn dev_clippy(&self) -> Vec<String> {
        let mut args = vec!["clippy".to_string()];
        for name in &self.dev {
            args.extend(["-p".to_string(), name.clone()]);
        }
        args.extend(
            [
                "--all-targets",
                "--features",
                "dev",
                "--message-format=json",
            ]
            .map(String::from),
        );
        args
    }

    pub fn dev_test(&self) -> Vec<String> {
        let mut args: Vec<String> = ["nextest", "run", "--no-fail-fast"]
            .map(String::from)
            .to_vec();
        for name in &self.dev {
            args.extend(["-p".to_string(), name.clone()]);
        }
        args.extend([
            "--features".to_string(),
            "dev".to_string(),
            "-E".to_string(),
            DEV_FILTER.to_string(),
        ]);
        args
    }

    pub fn touched_test(&self, touched: &[String], skills: bool) -> Option<Vec<String>> {
        let mut names: Vec<String> = Vec::new();
        for dir in touched {
            if let Some((_, pkg)) = self.crates.iter().find(|(known, _)| known == dir) {
                if pkg != GUARD_PACKAGE && !names.contains(pkg) {
                    names.push(pkg.clone());
                }
            }
        }
        if skills && !names.iter().any(|known| known == SKILL_GUARD_PACKAGE) {
            names.push(SKILL_GUARD_PACKAGE.to_string());
        }
        if names.is_empty() {
            return None;
        }
        let filter = names
            .iter()
            .map(|pkg| format!("package(={pkg})"))
            .collect::<Vec<_>>()
            .join(" | ");
        let mut args: Vec<String> = ["nextest", "run", "--no-fail-fast", "--no-tests=pass"]
            .map(String::from)
            .to_vec();
        for name in &names {
            args.extend(["-p".to_string(), name.clone()]);
        }
        args.extend(["-E".to_string(), filter]);
        Some(args)
    }

    pub fn app_test(&self, touched: &[String]) -> Vec<String> {
        let mut args: Vec<String> = ["nextest", "run", "--no-fail-fast"]
            .map(String::from)
            .to_vec();
        let mut filter = format!("not package(={GUARD_PACKAGE})");
        if let Some(narrowed) = self.reached(touched) {
            args.push("--no-tests=pass".to_string());
            for name in narrowed.packages {
                args.extend(["-p".to_string(), name]);
            }
            filter = format!("({}) & {filter}", narrowed.filter);
        }
        args.extend(["-E".to_string(), filter]);
        args
    }

    fn reached(&self, touched: &[String]) -> Option<Narrowed> {
        let direct: Vec<String> = touched
            .iter()
            .map(|dir| {
                self.crates
                    .iter()
                    .find(|known| &known.0 == dir)
                    .map(|known| known.1.clone())
            })
            .collect::<Option<Vec<_>>>()?;
        if direct.is_empty() {
            return None;
        }
        let filter = direct
            .iter()
            .map(|pkg| format!("rdeps(={pkg})"))
            .collect::<Vec<_>>()
            .join(" | ");
        let packages = self
            .rdeps_closure(&direct)
            .into_iter()
            .filter(|pkg| pkg != GUARD_PACKAGE)
            .collect();
        Some(Narrowed { packages, filter })
    }

    fn rdeps_closure(&self, seeds: &[String]) -> BTreeSet<String> {
        let mut seen: BTreeSet<String> = seeds.iter().cloned().collect();
        let mut queue: VecDeque<String> = seen.iter().cloned().collect();
        while let Some(pkg) = queue.pop_front() {
            if let Some(dependents) = self.reverse_deps.get(&pkg) {
                for dependent in dependents {
                    if seen.insert(dependent.clone()) {
                        queue.push_back(dependent.clone());
                    }
                }
            }
        }
        seen
    }
}
