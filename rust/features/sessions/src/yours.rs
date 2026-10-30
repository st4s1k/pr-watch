//! The hook of a Claude you open yourself (`prw session-start`, at SessionStart and at each prompt): in a clone of a
//! watched repo, with "Show waiting PRs when you start Claude" on, it tells what waits for you, and once per head the
//! open findings of the PR on the folder's branch; anywhere else it prints nothing. A session PR Watch started needs
//! none of it.
use std::path::{Path, PathBuf};
use std::process::Command;

use prw_cards::Card;
use prw_core::table::Registry;
use prw_core::{home, keep, settings, store};
use serde_json::{json, Value};

/// The hooks `install` writes into Claude's settings.
const EVENTS: [&str; 2] = ["SessionStart", "UserPromptSubmit"];
/// What marks a hook as this one's (or the old script's) in Claude's settings.
const MARK: &str = "session-start";

/// `(host, owner/name)` of a git remote, lower case: `https://host/owner/name.git`, `ssh://git@host:22/owner/name`
/// and `git@host:owner/name.git` all give the same.
fn address(url: &str) -> Option<(String, String)> {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    let (host, path) = match url.split_once("://") {
        Some((_, rest)) => rest
            .rsplit_once('@')
            .map_or(rest, |(_, rest)| rest)
            .split_once('/')?,
        None => url
            .rsplit_once('@')
            .map_or(url, |(_, rest)| rest)
            .split_once(':')?,
    };
    let host = host.split(':').next().unwrap_or(host);
    Some((
        host.to_lowercase(),
        path.trim_start_matches('/').to_lowercase(),
    ))
}

fn git(folder: &str, args: &[&str]) -> String {
    Command::new("git")
        .args(["-C", folder])
        .args(args)
        .output()
        .map(|run| String::from_utf8_lossy(&run.stdout).trim().to_string())
        .unwrap_or_default()
}

/// The watched repo whose clone `folder` is in: its origin names the repo.
fn repo_of(state_dir: &Path, folder: &str) -> Option<settings::Repo> {
    let here = address(&git(folder, &["remote", "get-url", "origin"]))?;
    settings::watched(state_dir).into_iter().find(|repo| {
        let host = if repo.host.is_empty() {
            "github.com"
        } else {
            &repo.host
        };
        (host.to_lowercase(), repo.repo.to_lowercase()) == here
    })
}

/// What waits for you in `repo`.
fn waiting(cards: &[Card], repo: &settings::Repo) -> String {
    let mine: Vec<String> = cards
        .iter()
        .filter(|card| card.repo == repo.name && card.open() && card.owner == "you")
        .map(|card| format!("  {} {} · {}\n", card.key, card.pic.title, card.word))
        .collect();
    match mine.len() {
        0 => String::new(),
        count => format!(
            "PR Watch: {count} PR(s) of {} wait for you:\n{}",
            repo.repo,
            mine.concat()
        ),
    }
}

/// The open findings of the PR on this folder's branch, said once per head to each session.
fn findings(
    conn: &mut store::Connection,
    state_dir: &Path,
    cards: &[Card],
    repo: &settings::Repo,
    folder: &str,
    session: &str,
) -> String {
    if settings::setting(state_dir, "auto_fix")["on"].as_bool() == Some(false) {
        return String::new();
    }
    let branch = git(folder, &["symbolic-ref", "--short", "-q", "HEAD"]);
    let Some(card) = cards.iter().find(|card| {
        card.repo == repo.name
            && card.open()
            && card.pic.mine
            && !branch.is_empty()
            && card.pic.branch == branch
    }) else {
        return String::new();
    };
    let open: Vec<&str> = card
        .items
        .iter()
        .filter(|item| item.kind == "finding" && item.state == "open")
        .map(|item| item.id.as_str())
        .collect();
    let told = format!("told:{session}:{}@{}", card.key, card.pic.head);
    let heard = keep::serve_get(conn, &told).ok().flatten().is_some();
    if open.is_empty() || heard || keep::serve_put(conn, &told, "1").is_err() {
        return String::new();
    }
    format!(
        "PR Watch: {} ({}) has {} open finding(s) from the private review: {}. PR Watch's fix session works on them.\n",
        card.key,
        card.pic.title,
        open.len(),
        open.join(", ")
    )
}

/// What the hook prints for the hook's JSON `input`; nothing when the folder is not a clone of a watched repo.
pub fn hook(state_dir: &Path, registry: &Registry, input: &str) -> String {
    let hook: Value = serde_json::from_str(input).unwrap_or_default();
    let folder = hook["cwd"].as_str().map_or_else(
        || {
            std::env::current_dir()
                .map(|dir| dir.display().to_string())
                .unwrap_or_default()
        },
        String::from,
    );
    let session = hook["session_id"].as_str().unwrap_or("none");
    let on = settings::setting(state_dir, "session_list");
    if std::env::var_os("PR_WATCH_BACKGROUND").is_some() || on.as_bool() != Some(true) {
        return String::new();
    }
    let Some(repo) = repo_of(state_dir, &folder) else {
        return String::new();
    };
    let Ok(mut conn) = store::open(&prw_core::paths::db(state_dir)) else {
        return String::new();
    };
    let Ok(cards) = prw_cards::all(&conn, registry) else {
        return String::new();
    };
    let start = hook["hook_event_name"] != "UserPromptSubmit";
    let list = if start {
        waiting(&cards, &repo)
    } else {
        String::new()
    };
    list + &findings(&mut conn, state_dir, &cards, &repo, &folder, session)
}

/// Puts the hook into Claude's settings (`~/.claude/settings.json`), once: a hook of an earlier one is replaced.
pub fn install(prw: &Path) -> Result<PathBuf, String> {
    let file = home::user_dir()
        .ok_or("your home folder is not known")?
        .join(".claude")
        .join("settings.json");
    let mut settings: Value = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}));
    let command = format!("\"{}\" {MARK} --watched-only", prw.display());
    for event in EVENTS {
        let mut hooks: Vec<Value> = settings["hooks"][event]
            .as_array()
            .cloned()
            .unwrap_or_default();
        hooks.retain(|entry| !entry.to_string().contains(MARK));
        hooks.push(json!({"hooks": [{"type": "command", "command": command}]}));
        settings["hooks"][event] = json!(hooks);
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
    }
    std::fs::write(&file, format!("{settings:#}\n"))
        .map_err(|why| format!("{}: {why}", file.display()))?;
    Ok(file)
}
