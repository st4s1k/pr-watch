// `prw-dev run egui-version [--accept]`: says whether the egui skill's references (skills/egui/references/) are for the
// latest published egui crates (crates.io). With no argument, when the skill loads: one line, current or STALE with what
// to do. Always exits 0, so the skill always loads; offline, it says so and the references stand. It also says when this
// repo's Cargo files use an older egui than the references describe. --accept stamps references/VERSIONS with the
// latest versions, after the references were rewritten for them. Versions compare by minor (0.37), since egui breaks
// its API per minor.
use crate::error::Error;
use crate::program::PROGRAM;
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const CRATES: [&str; 5] = ["egui", "eframe", "egui_extras", "egui_kittest", "egui_plot"];
const GIT: &str = "/usr/bin/git"; // a fixed path, not a search through PATH

/// The egui skill's version check, as one type
pub struct EguiVersion;

impl EguiVersion {
    /// "0.37" of "0.37.2" or "v0.37", none when it has no two numbers
    fn minor(version: &str) -> Option<String> {
        let m = Regex::new(r"^\D*(\d+)\.(\d+)").ok()?.captures(version)?;
        Some(format!("{}.{}", &m[1], &m[2]))
    }

    /// Versions in order, 0.9 before 0.10
    fn by_minor(a: &String, b: &String) -> std::cmp::Ordering {
        let num = |v: &String| {
            v.split('.')
                .map(|p| p.parse::<u64>().unwrap_or(0))
                .collect::<Vec<_>>()
        };
        num(a).cmp(&num(b))
    }

    /// crate -> latest stable version on crates.io; an error when offline
    fn latest() -> Result<BTreeMap<String, String>, Error> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(5))
            .user_agent("pr-watch-egui-skill")
            .build()?;
        let one = |name: &str| -> Result<(String, String), Error> {
            let res = client
                .get(format!("https://crates.io/api/v1/crates/{name}"))
                .send()?;
            if !res.status().is_success() {
                return Err(Error::Failed(format!(
                    "crates.io said {} for {name}",
                    res.status().as_u16()
                )));
            }
            let body: serde_json::Value = res.json()?;
            Ok((
                name.to_string(),
                body["crate"]["max_stable_version"]
                    .as_str()
                    .unwrap_or("")
                    .to_string(),
            ))
        };
        std::thread::scope(|s| {
            // together, so offline it waits 5 s, not 25
            let asked: Vec<_> = CRATES.iter().map(|name| s.spawn(|| one(name))).collect();
            asked
                .into_iter()
                .map(|t| {
                    t.join()
                        .unwrap_or_else(|_| Err(Error::Failed("a request failed".into())))
                })
                .collect()
        })
    }

    /// crate -> minors this repo's Cargo.lock and Cargo.toml files use, outside target/ folders
    fn used(skill: &Path) -> BTreeMap<String, Vec<String>> {
        let git = |args: &[&str]| {
            Command::new(GIT)
                .arg("-C")
                .arg(skill)
                .args(args)
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        };
        let (Some(files), Some(top)) = (
            git(&[
                "ls-files",
                "--full-name",
                "--",
                "*Cargo.lock",
                "*Cargo.toml",
            ]),
            git(&["rev-parse", "--show-toplevel"]),
        ) else {
            return BTreeMap::new();
        };
        let lock =
            Regex::new(r#"name = "([\w-]+)"\nversion = "([^"]+)""#).expect("a fixed pattern");
        let toml = Regex::new(
            r#"(?m)^[ \t]*([\w-]+)[ \t]*=[ \t]*(?:"([^"]+)"|\{[^}]*version[ \t]*=[ \t]*"([^"]+)")"#,
        )
        .expect("a fixed pattern");
        let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for rel in files.lines().filter(|l| !l.is_empty()) {
            let file = Path::new(top.trim()).join(rel);
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            if rel.split('/').any(|p| p == "target") {
                continue;
            }
            let pairs: Vec<(String, String)> = if rel.ends_with("Cargo.lock") {
                lock.captures_iter(&text)
                    .map(|m| (m[1].to_string(), m[2].to_string()))
                    .collect()
            } else {
                toml.captures_iter(&text)
                    .map(|m| {
                        (
                            m[1].to_string(),
                            m.get(2).or(m.get(3)).map_or("", |v| v.as_str()).to_string(),
                        )
                    })
                    .collect()
            };
            for (name, v) in pairs {
                let Some(minor) = Self::minor(&v).filter(|_| CRATES.contains(&name.as_str()))
                else {
                    continue;
                };
                let seen = found.entry(name).or_default();
                if !seen.contains(&minor) {
                    seen.push(minor);
                }
            }
        }
        found
    }

    /// The minors the references were stamped for: (crate, minor), in the file's order
    fn stamped(stamp: &Path) -> Vec<(String, String)> {
        let text = fs::read_to_string(stamp).unwrap_or_default();
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .filter_map(|l| {
                let mut words = l.split_whitespace();
                Some((
                    words.next()?.to_string(),
                    words.next().unwrap_or("").to_string(),
                ))
            })
            .collect()
    }

    fn check(tools: &Path, accept: bool) -> Result<String, Error> {
        let skill = tools.join("skills/egui");
        let stamp = skill.join("references/VERSIONS");
        let (now, offline) = match Self::latest() {
            Ok(now) => (now, String::new()),
            Err(why) => (BTreeMap::new(), why.to_string()),
        };
        let now_minor = |c: &str| now.get(c).and_then(|v| Self::minor(v)).unwrap_or_default();
        if accept {
            if !offline.is_empty() {
                return Ok(format!("egui skill: offline ({offline}); nothing stamped."));
            }
            let stamps: Vec<String> = CRATES
                .iter()
                .map(|c| format!("{c} {}", now_minor(c)))
                .collect();
            fs::write(
                &stamp,
                stamps.iter().map(|s| format!("{s}\n")).collect::<String>(),
            )?;
            return Ok(format!(
                "egui skill: references stamped for {}",
                stamps.join(", ")
            ));
        }
        let order = Self::stamped(&stamp);
        let had: BTreeMap<String, String> = order.iter().cloned().collect();
        let refs = order
            .iter()
            .map(|(c, v)| format!("{c} {v}"))
            .collect::<Vec<_>>()
            .join(", ");
        let mut lines = Vec::new();
        if !offline.is_empty() {
            lines.push(format!(
                "egui skill: crates.io not reached ({offline}); references are for {refs}."
            ));
        } else {
            let stale: Vec<String> = CRATES
                .iter()
                .filter(|c| Some(&now_minor(c)) != had.get(**c))
                .map(|c| {
                    format!(
                        "{c} {} (references: {})",
                        now[*c],
                        had.get(*c).map_or("none", String::as_str)
                    )
                })
                .collect();
            if stale.is_empty() {
                lines.push(format!(
                    "egui skill: current, references match the latest on crates.io ({refs})."
                ));
            } else {
                lines.push(format!("egui skill: STALE. Newer on crates.io: {}. Refresh now, then go on: for each, get its source with \
    `curl -sL https://static.crates.io/crates/<crate>/<crate>-<version>.crate | tar xz -C <a scratch folder>`, read its CHANGELOG.md and src/, \
    rewrite {}/references/ and the Versions line of SKILL.md, run dev/{PROGRAM} run egui-version --accept, and commit the skill.",
                    stale.join("; "), skill.display()));
            }
        }
        let behind: Vec<String> = Self::used(&skill)
            .into_iter()
            .filter_map(|(c, mut v)| {
                v.sort_by(Self::by_minor);
                (had.contains_key(&c) && v.last() != had.get(&c))
                    .then(|| format!("{c} {}", v.join("/")))
            })
            .collect();
        if !behind.is_empty() {
            lines.push(format!("This repo's Cargo files use {}, not the references' version: mind the differences, or move the crate up.", behind.join(", ")));
        }
        Ok(lines.join("\n"))
    }

    /// Never stops the skill from loading: always exit 0
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        match Self::check(tools, args.iter().any(|a| a == "--accept")) {
            Ok(said) => println!("{said}"),
            Err(why) => println!("egui skill: version check failed ({why}); compare references/VERSIONS with crates.io by hand."),
        }
        0
    }
}
