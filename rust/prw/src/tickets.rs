//! `prw tickets [--json]`: My tickets as the tab draws them, from the kept read of Jira. What reads Jira is the check.
use std::path::Path;

use prw_core::wire::{self, usage, Args, Reply};
use prw_core::{paths, store};

pub fn run(state_dir: &Path, args: &Args) -> Reply {
    let conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let answer = prw_tickets::answer(state_dir, &conn);
    if args.json() {
        return Ok(wire::json(answer));
    }
    let mut out = String::new();
    for group in answer["groups"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "{} · {}\n",
            group["title"].as_str().unwrap_or(""),
            group["note"].as_str().unwrap_or("")
        ));
        for row in group["rows"].as_array().into_iter().flatten() {
            out.push_str(&format!(
                "  {} {} · {}\n",
                row["key"].as_str().unwrap_or(""),
                row["status"].as_str().unwrap_or(""),
                row["title"].as_str().unwrap_or("")
            ));
        }
    }
    if out.is_empty() {
        out.push_str(&format!(
            "{}\n",
            answer["note"]
                .as_str()
                .filter(|n| !n.is_empty())
                .unwrap_or("No tickets read yet: the check reads Jira.")
        ));
    }
    Ok(out)
}
