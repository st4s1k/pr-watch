//! The crate graph and the text a closed set leaks (DECISIONS "The code is one tree of types under `App`"): the
//! graph's depth and edges, and per crate the matches on `.as_str()`, the `.contains(&x.as_str())` lists and the `_ =>`
//! arms on our own enums. Nothing rises, and what falls is written down.
use super::code_shape::{code, sources, NOBODY};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Each normal dependency between two workspace packages, as `"prw-serve -> prw-health"`, sorted.
fn edges() -> Vec<String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .current_dir(root())
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--offline",
        ])
        .output()
        .expect("cargo runs");
    assert!(
        out.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta: Value = serde_json::from_slice(&out.stdout).unwrap();
    let packages = meta["packages"].as_array().unwrap();
    let names: BTreeSet<&str> = packages.iter().filter_map(|p| p["name"].as_str()).collect();
    let mut found = BTreeSet::new();
    for package in packages {
        for dep in package["dependencies"].as_array().unwrap() {
            let target = dep["name"].as_str().unwrap();
            if dep["kind"].is_null() && names.contains(target) {
                found.insert(format!("{} -> {target}", package["name"].as_str().unwrap()));
            }
        }
    }
    found.into_iter().collect()
}

/// The most edges on one chain that ends at `prw-core`.
fn depth(edges: &[String]) -> usize {
    let mut deps: HashMap<&str, Vec<&str>> = HashMap::new();
    for edge in edges {
        let (from, to) = edge.split_once(" -> ").unwrap();
        deps.entry(from).or_default().push(to);
    }
    fn walk<'a>(
        node: &'a str,
        deps: &HashMap<&'a str, Vec<&'a str>>,
        seen: &mut HashMap<&'a str, Option<usize>>,
    ) -> Option<usize> {
        if node == "prw-core" {
            return Some(0);
        }
        if let Some(known) = seen.get(node) {
            return *known; // a cycle in progress counts as no way
        }
        seen.insert(node, None);
        let best = deps
            .get(node)
            .and_then(|next| next.iter().filter_map(|n| walk(n, deps, seen)).max());
        let here = best.map(|d| d + 1);
        seen.insert(node, here);
        here
    }
    let mut seen = HashMap::new();
    let nodes: Vec<&str> = deps.keys().copied().collect();
    nodes
        .iter()
        .filter_map(|node| walk(node, &deps, &mut seen))
        .max()
        .unwrap_or(0)
}

const TEXTS: [&str; 3] = ["match_as_str", "contains_as_str", "wildcard_own_enum"];

/// Our own enums' names, from every source.
fn enum_names(sources: &[(String, String, String)]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (_, _, text) in sources {
        let blanked = code(text);
        let mut words = blanked.split(|c: char| !(c.is_alphanumeric() || c == '_'));
        while let Some(word) = words.next() {
            if word == "enum" {
                names.extend(words.next().map(String::from));
            }
        }
    }
    names
}

/// The places of each text count in one file's blanked code: `file:line`.
fn text_places(
    file: &str,
    blanked: &str,
    enums: &BTreeSet<String>,
) -> BTreeMap<&'static str, Vec<String>> {
    let mut found: BTreeMap<&'static str, Vec<String>> =
        TEXTS.iter().map(|t| (*t, Vec::new())).collect();
    let mut arms: Vec<(usize, String)> = Vec::new(); // the last arm head at each indent
    for (n, line) in blanked.lines().enumerate() {
        let trimmed = line.trim();
        let place = format!("{file}:{}", n + 1);
        if trimmed.is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if trimmed.starts_with("match ")
            && trimmed.contains(".as_str()")
            && trimmed.ends_with(".as_str() {")
        {
            found.get_mut("match_as_str").unwrap().push(place.clone());
        }
        if trimmed.starts_with("match ") || trimmed.contains(" match ") {
            arms.retain(|(at, _)| *at <= indent);
        }
        for (at, _) in line.match_indices(".contains(&") {
            let rest = &line[at + 11..];
            let path = rest
                .split(|c: char| !(c.is_alphanumeric() || "_.:".contains(c)))
                .next()
                .unwrap_or("");
            if path.ends_with(".as_str") && rest[path.len()..].starts_with("())") {
                found
                    .get_mut("contains_as_str")
                    .unwrap()
                    .push(place.clone());
            }
        }
        if trimmed.starts_with("_ =>") {
            let own = arms
                .iter()
                .rev()
                .find(|(at, _)| *at == indent)
                .is_some_and(|(_, head)| {
                    head.starts_with("Self::")
                        || head
                            .split("::")
                            .next()
                            .filter(|_| head.contains("::"))
                            .is_some_and(|x| enums.contains(x))
                });
            if own {
                found.get_mut("wildcard_own_enum").unwrap().push(place);
            }
        } else if !trimmed.starts_with(['|', '}', ')', ']']) {
            arms.retain(|(at, _)| *at != indent);
            arms.push((indent, trimmed.to_string()));
        }
    }
    found
}

fn text_counts() -> BTreeMap<String, BTreeMap<&'static str, Vec<String>>> {
    let all = sources();
    let enums = enum_names(&all);
    let mut found: BTreeMap<String, BTreeMap<&'static str, Vec<String>>> = BTreeMap::new();
    for (key, path, text) in &all {
        for (what, mut places) in text_places(path, &code(text), &enums) {
            found
                .entry(key.clone())
                .or_default()
                .entry(what)
                .or_default()
                .append(&mut places);
        }
    }
    found
}

fn baseline() -> Value {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/testsuite/owners.json");
    serde_json::from_str(&std::fs::read_to_string(file).unwrap_or_else(|_| "{}".into())).unwrap()
}

fn fail(lines: &[String], now: &Value) {
    assert!(
        lines.is_empty(),
        "{}\n{NOBODY}\nThe baseline now:\n{}",
        lines.join("\n"),
        serde_json::to_string_pretty(now).unwrap()
    );
}

#[test]
fn a_planted_text_count_is_found() {
    let text = "
fn f(s: String, w: Word) {
    match s.as_str() {
        _ => {}
    }
    let a = LIST.contains(&w.as_str());
    match w {
        Which::A => 1,
        _ => 2,
    };
    match o {
        Some(_) => 1,
        _ => 2,
    };
}
enum Which { A }
";
    let enums = enum_names(&[("c".into(), "c.rs".into(), text.into())]);
    let places = text_places("c.rs", &code(text), &enums);
    assert_eq!(places["match_as_str"], vec!["c.rs:3"]);
    assert_eq!(places["contains_as_str"], vec!["c.rs:6"]);
    assert_eq!(places["wildcard_own_enum"], vec!["c.rs:9"]);
}

#[test]
fn the_depth_of_a_planted_graph() {
    let edges: Vec<String> = ["a -> b", "b -> prw-core", "a -> prw-core"]
        .map(String::from)
        .to_vec();
    assert_eq!(depth(&edges), 2);
}

#[test]
fn the_crate_graph_holds_its_baseline() {
    let now = edges();
    let deepest = depth(&now);
    let was = baseline();
    let was_edges: Vec<String> = was["edges"].as_array().map_or(vec![], |a| {
        a.iter().map(|e| e.as_str().unwrap().into()).collect()
    });
    let was_depth = was["depth"].as_u64().unwrap_or(0) as usize;
    let mut lines = Vec::new();
    if deepest > was_depth {
        lines.push(format!(
            "the crate graph is {deepest} deep, baseline {was_depth}"
        ));
    } else if deepest < was_depth {
        lines.push(format!(
            "lower `depth` to {deepest} in the baseline file in this change"
        ));
    }
    lines.extend(
        now.iter()
            .filter(|e| !was_edges.contains(e))
            .map(|e| format!("new crate edge `{e}`")),
    );
    lines.extend(
        was_edges
            .iter()
            .filter(|e| !now.contains(e))
            .map(|e| format!("remove the edge `{e}` from the baseline file in this change")),
    );
    fail(
        &lines,
        &json!({ "depth": deepest, "edges": now, "text": was["text"] }),
    );
}

#[test]
fn each_crate_holds_its_text_counts() {
    let found = text_counts();
    let was = baseline();
    let mut now: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut lines = Vec::new();
    for (key, row) in &found {
        for (what, places) in row {
            if places.is_empty() {
                continue;
            }
            now.entry(key).or_default().insert(what, places.len());
        }
    }
    let keys: BTreeSet<&str> = now
        .keys()
        .copied()
        .chain(
            was["text"]
                .as_object()
                .into_iter()
                .flat_map(|o| o.keys().map(String::as_str)),
        )
        .collect();
    for key in keys {
        for what in TEXTS {
            let count = now.get(key).and_then(|r| r.get(what)).copied().unwrap_or(0);
            let before = was["text"][key][what].as_u64().unwrap_or(0) as usize;
            let places: &[String] = found.get(key).and_then(|r| r.get(what)).map_or(&[], |p| p);
            lines.extend(super::code_shape::off_line(
                key, what, count, before, places,
            ));
        }
    }
    fail(
        &lines,
        &json!({ "depth": was["depth"], "edges": was["edges"], "text": now }),
    );
}
