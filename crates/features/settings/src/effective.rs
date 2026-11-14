//! Settings → Repos & rules as a table (DECISIONS "Settings resolve per repo and author"): what the check finds on each
//! rule (never applies, disagrees with, changes nothing, wins over) and the effective settings grid, repos down and
//! authors across, each cell with the rule that decided it. Plain functions of an expanded config: no file, no GitHub.
use std::collections::BTreeSet;

use serde_json::{json, Map, Value};

use crate::rows::{Rows, LEVEL_NAMES, RULE_KEYS};

const ASK: &str = "ask";
const REVIEWED: [&str; 2] = ["full", "comments"];
/// A switch in a rule's sentence: its word, then its on and off words.
const WORDS: [(&str, &str, &str, &str); 3] = [
    ("auto_approve", "approval", "auto", "manual"),
    ("suggest_conflicts", "conflicts", "on", "off"),
    ("investigate_checks", "checks", "on", "off"),
];

fn level_name(level: &str) -> &'static str {
    match level {
        "full" => "Full review",
        "comments" => "Comments only",
        "ask" => "Only when you ask",
        _ => "Not reviewed",
    }
}

#[derive(Clone, PartialEq)]
enum Src {
    Global,
    Own,
    Rule(usize),
}

/// One rule that applies to a PR: its rank, its name, the values it sets and where it comes from.
#[derive(Clone)]
struct Layer {
    rank: i64,
    name: String,
    values: Map<String, Value>,
    src: Src,
}

struct Repo {
    repo: String,
    name: String,
    host: String,
    entry: Value,
}

struct Column {
    name: String,
    login: Option<String>,
    groups: BTreeSet<String>,
    members: Vec<String>,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").trim().to_string()
}

fn repos(config: &Value) -> Vec<Repo> {
    let host = Some(text(&config["github_host"]))
        .filter(|host| !host.is_empty())
        .unwrap_or_else(|| "github.com".into());
    config["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry.is_object() && text(&entry["repo"]).contains('/'))
        .map(|entry| {
            let repo = text(&entry["repo"]);
            let named = text(&entry["name"]);
            Repo {
                name: if named.is_empty() {
                    repo.rsplit('/').next().unwrap_or("").to_string()
                } else {
                    named
                },
                host: Some(text(&entry["host"]))
                    .filter(|h| !h.is_empty())
                    .unwrap_or_else(|| host.clone()),
                repo,
                entry: entry.clone(),
            }
        })
        .collect()
}

fn rule_repo(given: &str, repo: &Repo) -> bool {
    let given = given.trim().to_lowercase();
    given == repo.repo.to_lowercase()
        || given == repo.name.to_lowercase()
        || given == format!("{}/{}", repo.host, repo.repo).to_lowercase()
}

fn groups_of(config: &Value, login: &str) -> BTreeSet<String> {
    let login = login.trim().to_lowercase();
    config["groups"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, members)| {
            !login.is_empty()
                && members
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|member| text(member).to_lowercase() == login)
        })
        .map(|(name, _)| name.trim().to_string())
        .collect()
}

/// The keys of a rule or a repo's entry that carry a value a rule takes.
fn valid(given: &Value) -> Map<String, Value> {
    RULE_KEYS
        .iter()
        .filter_map(|key| {
            let value = &given[*key];
            let ok = if *key == "review_level" {
                value
                    .as_str()
                    .is_some_and(|level| LEVEL_NAMES.contains(&level))
            } else {
                value.is_boolean()
            };
            ok.then(|| (key.to_string(), value.clone()))
        })
        .collect()
}

/// Everyone's switch as Settings saves it, `"auto_approve": {"on": true}`; `default` when it is not there. The reviews
/// read Approve by itself through this too, so the two never read it differently.
pub fn on(config: &Value, key: &str, default: bool) -> bool {
    config[key]["on"].as_bool().unwrap_or(default)
}

fn everyone_on(config: &Value) -> bool {
    config["auto_review"]["on"].as_bool().unwrap_or(true)
}

/// The Everyone rule: the settings in Reviews; Only when you ask while Automatic review is off (Not reviewed stays).
fn global_values(config: &Value) -> Map<String, Value> {
    let level = config["review_level"]
        .as_str()
        .filter(|l| LEVEL_NAMES.contains(l))
        .unwrap_or("comments");
    let mut values = Map::new();
    values.insert(
        "review_level".into(),
        json!(if everyone_on(config) || level == "none" {
            level
        } else {
            ASK
        }),
    );
    values.insert(
        "auto_approve".into(),
        json!(on(config, "auto_approve", false)),
    );
    values.insert(
        "suggest_conflicts".into(),
        json!(on(config, "suggest_conflicts", true)),
    );
    values.insert(
        "investigate_checks".into(),
        json!(on(config, "investigate_checks", true)),
    );
    values
}

/// A repo's built-in rule: its own keys; its Auto review switch off answers Only when you ask.
fn repo_values(config: &Value, repo: &Repo) -> Map<String, Value> {
    let mut found = valid(&repo.entry);
    let global = global_values(config)["review_level"].clone();
    let own = found
        .get("review_level")
        .cloned()
        .unwrap_or_else(|| global.clone());
    let level = found
        .get("review_level")
        .and_then(Value::as_str)
        .unwrap_or("");
    if repo.entry["auto_review"] == json!(false) && own != json!("none") {
        found.insert("review_level".into(), json!(ASK));
    } else if REVIEWED.contains(&level) && !everyone_on(config) {
        if global == json!(ASK) {
            found.remove("review_level");
        } else {
            found.insert("review_level".into(), json!(ASK));
        }
    }
    found
}

/// Every rule that applies to a PR by `login` (in `groups`) in `repo`, from the least specific to the most.
fn matching(config: &Value, repo: &Repo, login: &str, groups: &BTreeSet<String>) -> Vec<Layer> {
    let mut found = vec![
        Layer {
            rank: 0,
            name: "global".into(),
            values: global_values(config),
            src: Src::Global,
        },
        Layer {
            rank: 1,
            name: repo.name.clone(),
            values: repo_values(config, repo),
            src: Src::Own,
        },
    ];
    for (index, rule) in config["rules"].as_array().into_iter().flatten().enumerate() {
        if !rule.is_object() || Rows::rank(rule) == 0 {
            continue;
        }
        let (given, group, author) = (
            text(&rule["repo"]),
            text(&rule["group"]),
            text(&rule["author"]),
        );
        if !given.is_empty() && !rule_repo(&given, repo)
            || !group.is_empty() && !groups.contains(&group)
            || group.is_empty()
                && !author.is_empty()
                && author.to_lowercase() != login.trim().to_lowercase()
        {
            continue;
        }
        let who = if group.is_empty() { author } else { group };
        let name = [
            if given.is_empty() {
                ""
            } else {
                repo.name.as_str()
            },
            who.as_str(),
        ]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · ");
        found.push(Layer {
            rank: Rows::rank(rule),
            name,
            values: valid(rule),
            src: Src::Rule(index),
        });
    }
    found.sort_by_key(|layer| layer.rank);
    found
}

fn parts(values: &Map<String, Value>) -> Vec<String> {
    WORDS
        .iter()
        .filter_map(|(key, word, yes, no)| {
            values
                .get(*key)
                .map(|v| format!("{word} {}", if v == &json!(true) { yes } else { no }))
        })
        .collect()
}

/// What a rule's values say after "PRs": "get Full review · approval manual", "are Not reviewed", ...
fn answer(values: &Map<String, Value>) -> String {
    let level = values
        .get("review_level")
        .and_then(Value::as_str)
        .unwrap_or("");
    let rest = parts(values).join(" · ");
    match level {
        "none" => "are Not reviewed".into(),
        ASK => format!(
            "are reviewed only when you ask{}",
            if rest.is_empty() {
                String::new()
            } else {
                format!(" · {rest}")
            }
        ),
        _ => {
            let mut all = if level.is_empty() {
                vec![]
            } else {
                vec![level_name(level).to_string()]
            };
            all.extend(parts(values));
            format!(
                "get {}",
                if all.is_empty() {
                    "nothing of their own".into()
                } else {
                    all.join(" · ")
                }
            )
        }
    }
}

fn short_repo(repos: &[Repo], given: &str) -> String {
    repos
        .iter()
        .find(|repo| rule_repo(given, repo))
        .map_or(given.trim().to_string(), |repo| repo.name.clone())
}

struct World<'a> {
    config: &'a Value,
    repos: Vec<Repo>,
}

impl World<'_> {
    fn sentence(&self, rule: &Value) -> String {
        let given = text(&rule["repo"]);
        let where_ = if given.is_empty() {
            String::new()
        } else {
            format!("In {}, ", short_repo(&self.repos, &given))
        };
        let who = [text(&rule["group"]), text(&rule["author"])]
            .into_iter()
            .find(|w| !w.is_empty())
            .unwrap_or_else(|| "anyone".into());
        format!("{where_}PRs by {who} {}", answer(&valid(rule)))
    }

    fn said(&self, layer: &Layer) -> String {
        match layer.src {
            Src::Rule(index) => self.sentence(&self.config["rules"][index]),
            Src::Own => format!("In {}, PRs {}", layer.name, answer(&layer.values)),
            Src::Global => format!("PRs {}", answer(&layer.values)),
        }
    }
}

fn setters<'a>(layers: &'a [Layer], key: &str) -> Vec<&'a Layer> {
    layers
        .iter()
        .filter(|layer| layer.values.contains_key(key))
        .collect()
}

/// The grid's authors across: a column per group with rules, per login named in a rule or in two such groups, then anyone else.
fn columns(config: &Value) -> Vec<Column> {
    let rules: Vec<&Value> = config["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r.is_object() && Rows::rank(r) > 0)
        .collect();
    let groups = config["groups"].as_object().cloned().unwrap_or_default();
    let ruled: Vec<&String> = groups
        .keys()
        .filter(|name| rules.iter().any(|r| text(&r["group"]) == **name))
        .collect();
    let named: BTreeSet<String> = rules
        .iter()
        .filter(|r| text(&r["group"]).is_empty() && !text(&r["author"]).is_empty())
        .map(|r| text(&r["author"]))
        .collect();
    let members: BTreeSet<String> = ruled
        .iter()
        .flat_map(|name| groups[*name].as_array().into_iter().flatten().map(text))
        .filter(|l| !l.is_empty())
        .collect();
    let their = |login: &String| -> BTreeSet<String> {
        groups_of(config, login)
            .into_iter()
            .filter(|g| ruled.contains(&g))
            .collect()
    };
    let mut own: Vec<String> = named
        .iter()
        .cloned()
        .chain(members.iter().filter(|l| their(l).len() > 1).cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    own.sort_by_key(|login| login.to_lowercase());
    let apart: BTreeSet<String> = own.iter().map(|l| l.to_lowercase()).collect();
    let mut found: Vec<Column> = ruled
        .iter()
        .map(|name| Column {
            name: (*name).clone(),
            login: None,
            groups: BTreeSet::from([(*name).clone()]),
            members: members
                .iter()
                .filter(|l| {
                    their(l) == BTreeSet::from([(*name).clone()])
                        && !apart.contains(&l.to_lowercase())
                })
                .cloned()
                .collect(),
        })
        .filter(|column| !column.members.is_empty())
        .collect();
    found.extend(own.iter().map(|login| Column {
        name: login.clone(),
        login: Some(login.clone()),
        groups: groups_of(config, login),
        members: vec![login.clone()],
    }));
    found.push(Column {
        name: "anyone else".into(),
        login: None,
        groups: BTreeSet::new(),
        members: vec![],
    });
    found
}

type Grid = Vec<((String, String), Vec<Layer>)>;

fn who(names: &BTreeSet<String>, every: &[String]) -> String {
    let names: Vec<&String> = every.iter().filter(|n| names.contains(*n)).collect();
    if names.len() == every.len() {
        return "every author".into();
    }
    let mut shown: Vec<String> = names.iter().take(3).map(|n| n.to_string()).collect();
    if names.len() > 3 {
        shown.push(format!("{} more", names.len() - 3));
    }
    match shown.split_last() {
        Some((last, head)) if !head.is_empty() => format!("{} and {last}", head.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

fn named_once(sentences: &BTreeSet<String>, many: &str, verb: &str) -> String {
    if sentences.len() == 1 {
        format!(
            "\"{}\" {verb}",
            sentences.iter().next().unwrap_or(&String::new())
        )
    } else {
        format!("{many} {}", verb.trim_end_matches('s'))
    }
}

/// Insert into an ordered map of sets (the order things were first met).
fn push(map: &mut Vec<(String, BTreeSet<String>)>, key: String, value: String) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some((_, set)) => {
            set.insert(value);
        }
        None => map.push((key, BTreeSet::from([value]))),
    }
}

fn unmatched(world: &World, rule: &Value) -> String {
    let given = text(&rule["repo"]);
    if Rows::rank(rule) == 0 {
        "Never applies: it names no repo and no author.".into()
    } else if !given.is_empty() && !world.repos.iter().any(|repo| rule_repo(&given, repo)) {
        format!("Never applies: {given} is not watched.")
    } else if !text(&rule["group"]).is_empty() {
        format!("Never applies: {} has no members.", text(&rule["group"]))
    } else {
        "Never applies: it matches no PR here.".into()
    }
}

fn won(winner: i64, loser: i64) -> String {
    let whose = |r: i64| {
        [
            "Everyone's",
            "a repo's",
            "a group's",
            "a login's",
            "a repo and group",
            "a repo and login",
        ][r as usize]
    };
    if winner == loser {
        "it sits higher in its group".into()
    } else if [winner, loser] == [3, 2]
        || [winner, loser] == [2, 3]
        || [winner, loser] == [5, 4]
        || [winner, loser] == [4, 5]
    {
        "a login's rule wins over a group's".into()
    } else if (winner == 2 || winner == 3) && loser == 1 {
        "an author's rule wins over a repo's".into()
    } else {
        format!(
            "{} rule wins over {}{}",
            whose(winner),
            whose(loser),
            if (1..=3).contains(&loser) {
                ""
            } else {
                " rule"
            }
        )
    }
}

/// What the check finds on rule `index`: `[{kind: never | nothing | disagrees | wins, text}]`.
fn findings(world: &World, index: usize, grid: &Grid, every: &[String]) -> Vec<Value> {
    let rule = &world.config["rules"][index];
    let mine: Vec<(&(String, String), &Vec<Layer>, &Layer)> = grid
        .iter()
        .filter_map(|(at, layers)| {
            layers
                .iter()
                .find(|l| l.src == Src::Rule(index))
                .map(|own| (at, layers, own))
        })
        .collect();
    if mine.is_empty() {
        return vec![json!({"kind": "never", "text": unmatched(world, rule)})];
    }
    let (mut wins, mut beaten) = (Vec::<(String, bool)>::new(), BTreeSet::<String>::new());
    let (mut over, mut against) = (Vec::new(), Vec::new());
    for ((_, column), layers, own) in &mine {
        for (key, value) in &own.values {
            let setting = setters(layers, key);
            let place = setting.iter().position(|l| l.src == own.src).unwrap_or(0);
            let top = setting[setting.len() - 1];
            if top.src != own.src {
                beaten.insert(world.said(top));
                if top.rank == own.rank && top.values[key] != *value {
                    push(&mut against, world.said(top), column.clone());
                }
                continue;
            }
            let below = setting[place.saturating_sub(1)];
            wins.push((world.said(below), below.values[key] == *value));
            if below.values[key] != *value && below.src != Src::Global {
                push(&mut over, world.said(below), column.clone());
            }
        }
    }
    if wins.is_empty() {
        let names = mine
            .iter()
            .map(|((_, column), _, _)| column.clone())
            .collect();
        return vec![
            json!({"kind": "never", "text": format!("Never applies: {} every PR it matches ({}).", named_once(&beaten, "the rules above it", "decides"), who(&names, every))}),
        ];
    }
    if wins.iter().all(|(_, same)| *same) && against.is_empty() {
        let givers: BTreeSet<String> = wins.iter().map(|(text, _)| text.clone()).collect();
        return vec![
            json!({"kind": "nothing", "text": format!("Changes nothing: {} this.", named_once(&givers, "the rules below it", "already gives"))}),
        ];
    }
    against
        .iter()
        .map(|(text, names)| json!({"kind": "disagrees", "text": format!("Disagrees with \"{text}\" for {}: the higher wins.", who(names, every))}))
        .chain(over.iter().take(2).map(|(text, names)| json!({"kind": "wins", "text": format!("wins over \"{text}\" for {}", who(names, every))})))
        .collect()
}

fn settings_place(key: &str) -> &'static str {
    if key == "review_level" {
        "Settings › Reviews"
    } else {
        "Settings › Automation"
    }
}

/// `{key: {value, from}}` of each setting rule `index` leaves to the rules below it, as its PRs get it.
fn defaults(world: &World, index: usize, grid: &Grid) -> Value {
    let own = valid(&world.config["rules"][index]);
    let mut found = Map::new();
    for key in RULE_KEYS.iter().filter(|key| !own.contains_key(**key)) {
        let (mut values, mut sources) = (Vec::<Value>::new(), Vec::<String>::new());
        for (_, layers) in grid {
            if let Some(place) = layers.iter().position(|l| l.src == Src::Rule(index)) {
                let below = setters(&layers[..place], key).pop();
                if let Some(below) = below {
                    let from = if below.src == Src::Global {
                        settings_place(key).to_string()
                    } else {
                        format!("\"{}\"", world.said(below))
                    };
                    if !values.contains(&below.values[*key]) {
                        values.push(below.values[*key].clone());
                    }
                    if !sources.contains(&from) {
                        sources.push(from);
                    }
                }
            }
        }
        if values.is_empty() {
            values.push(global_values(world.config)[*key].clone());
            sources.push(settings_place(key).into());
        }
        found.insert(key.to_string(), json!({"value": if values.len() == 1 { values[0].clone() } else { Value::Null }, "from": if sources.len() == 1 { json!(sources[0]) } else { Value::Null }}));
    }
    Value::Object(found)
}

fn cell(world: &World, repo: &Repo, column: &Column, layers: &[Layer]) -> Value {
    let decider = setters(layers, "review_level")
        .pop()
        .expect("Everyone sets the level");
    let approver = setters(layers, "auto_approve")
        .pop()
        .expect("Everyone sets the approval");
    let level = decider.values["review_level"]
        .as_str()
        .unwrap_or("comments");
    let lower: Vec<&Layer> = setters(layers, "review_level")
        .into_iter()
        .rev()
        .skip(1)
        .filter(|l| l.values["review_level"] != json!(level))
        .take(1)
        .collect();
    let over = lower.first().map(|l| {
        format!(
            "it wins over \"{}\": {}",
            world.said(l),
            won(decider.rank, l.rank)
        )
    });
    json!({"level": level, "approve": approver.values["auto_approve"] == json!(true), "auto": REVIEWED.contains(&level),
        "text": level_name(level), "where": format!("for {} in {}", column.name, repo.name),
        "decided": format!("decided by: {}", world.said(decider)), "over": over})
}

/// The built-in rules of the Rules list, to read: each watched repo's (its Auto review switch) and Everyone's (Settings
/// › Reviews and Automation): `{repos: [{name, level, on}], everyone: {review_level, auto_approve, ...}}`.
pub fn built_in(config: &Value) -> Value {
    let everyone = global_values(config);
    let repos: Vec<Value> = repos(config)
        .iter()
        .map(|repo| {
            let own = repo_values(config, repo);
            let level = own
                .get("review_level")
                .cloned()
                .unwrap_or_else(|| everyone["review_level"].clone());
            json!({"name": repo.name, "level": level, "on": repo.entry["auto_review"] != json!(false)})
        })
        .collect();
    json!({"repos": repos, "everyone": everyone})
}

/// `{rules: [{rank, findings, defaults}], grid: {repos, columns, cells, approve}}` of an expanded config.
pub fn table(config: &Value) -> Value {
    let world = World {
        config,
        repos: repos(config),
    };
    let every = columns(config);
    let grid: Grid = world
        .repos
        .iter()
        .flat_map(|repo| every.iter().map(move |column| (repo, column)))
        .map(|(repo, column)| {
            let login = column.login.clone().unwrap_or_default();
            (
                (repo.name.clone(), column.name.clone()),
                matching(config, repo, &login, &column.groups),
            )
        })
        .collect();
    let names: Vec<String> = every.iter().map(|c| c.name.clone()).collect();
    let rules: Vec<Value> = config["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, rule)| {
            if rule.is_object() {
                json!({"rank": Rows::rank(rule), "findings": findings(&world, index, &grid, &names), "defaults": defaults(&world, index, &grid)})
            } else {
                json!({"rank": 0, "findings": [], "defaults": {}})
            }
        })
        .collect();
    let shown: Vec<Vec<Value>> = world
        .repos
        .iter()
        .map(|repo| {
            every
                .iter()
                .map(|column| {
                    let layers = &grid
                        .iter()
                        .find(|(at, _)| *at == (repo.name.clone(), column.name.clone()))
                        .expect("every pair is in the grid")
                        .1;
                    cell(&world, repo, column, layers)
                })
                .collect()
        })
        .collect();
    let approvals: BTreeSet<bool> = shown
        .iter()
        .flatten()
        .filter(|c| c["level"] == "full")
        .map(|c| c["approve"] == json!(true))
        .collect();
    json!({"rules": rules, "grid": {
        "repos": world.repos.iter().map(|r| r.name.clone()).collect::<Vec<_>>(),
        "columns": every.iter().map(|c| json!({"name": c.name, "members": c.members,
            "count": if c.login.is_none() && !c.groups.is_empty() { json!(c.members.len()) } else { Value::Null }})).collect::<Vec<_>>(),
        "cells": shown,
        "approve": if approvals.len() == 1 { json!(if approvals.contains(&true) { "auto" } else { "manual" }) } else { Value::Null }}})
}

/// Why a rule of `rank` may not be dropped among the rules of rank `to` ("" when it may: the same rank).
pub fn refused(rank: i64, to: i64) -> String {
    let kind = [
        "the fallback (Everyone)",
        "a rule on a repo",
        "a rule on a group",
        "a rule on a login",
        "a rule on a repo and a group",
        "a rule on a repo and a login",
    ];
    let stays = |r: i64| match r {
        5 | 4 => "Repo + author",
        3 | 2 => "Authors",
        _ => "Each repo",
    };
    let capital = |text: &str| {
        let mut c = text.chars();
        c.next().map_or(String::new(), |f| {
            f.to_uppercase().collect::<String>() + c.as_str()
        })
    };
    if rank == to {
        String::new()
    } else if to == 0 {
        "Everyone holds only the built-in rule: the Automatic review switch in Settings › Automation and Settings › Reviews.".into()
    } else if [rank, to] == [2, 3]
        || [rank, to] == [3, 2]
        || [rank, to] == [4, 5]
        || [rank, to] == [5, 4]
    {
        "A login's rule always wins over a group's, wherever it sits: logins stay above groups."
            .into()
    } else if (rank == 2 || rank == 3) && to == 1 {
        "An author's rule always wins over a repo's, wherever it sits: it stays in Authors or Repo + author.".into()
    } else {
        let how = if rank == 1 {
            "Pick an author in its words to move it."
        } else if to > rank {
            "Pick a repo in its words to move it."
        } else if to == 2 || to == 3 {
            "Clear its repo to move it."
        } else {
            "Clear its author to move it."
        };
        let (winner, loser) = if rank > to { (rank, to) } else { (to, rank) };
        format!(
            "{} always wins over {}: it stays in {}. {how}",
            capital(kind[winner as usize]),
            kind[loser as usize],
            stays(rank)
        )
    }
}
