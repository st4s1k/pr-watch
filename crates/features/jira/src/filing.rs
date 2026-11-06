//! Where `prw jira sync` files a story: the folder that exists, else a new one under the service or `_external/`.
use std::fs;
use std::path::{Path, PathBuf};

const EXTERNAL: &str = "_external";

/// A service is ours when it is the folder part of a watched repo's `owner/repo`, else when the story's own Team is
/// our team (an unset `jira_team` never matches).
pub fn is_ours(listed: &[String], service: &str, team: &str, our_team: &str) -> bool {
    listed.iter().any(|name| name == service) || (!our_team.is_empty() && team == our_team)
}

/// The words printed when a story goes under `_external/`.
pub fn why_external(service: &str, root: &str, team: &str, our_team: &str) -> String {
    let show = |text: &str, none: &'static str| {
        if text.is_empty() {
            none.to_string()
        } else {
            text.to_string()
        }
    };
    format!(
        "Service {service} is not ours and the Team of {root} is '{}', not {}, so it goes under _external/",
        show(team, "<absent>"),
        show(our_team, "<unset>")
    )
}

fn folders(of: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(of)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    found.sort();
    found
}

/// `<base>/<root>` and `<base>/<epic>/<root>` for each folder `base` holds.
fn under(service_folder: &Path, root: &str, found: &mut Vec<PathBuf>) {
    if service_folder.join(root).is_dir() {
        found.push(service_folder.join(root));
    }
    for epic in folders(service_folder) {
        if epic.join(root).is_dir() {
            found.push(epic.join(root));
        }
    }
}

/// The story's folder that exists under the tickets folder: one that holds a `WORK.md`, else one outside `_external`,
/// else the first by path.
pub fn existing(tickets: &Path, root: &str) -> Option<PathBuf> {
    let mut found = Vec::new();
    for top in folders(tickets) {
        if top.file_name().is_some_and(|name| name == EXTERNAL) {
            folders(&top)
                .iter()
                .for_each(|service| under(service, root, &mut found));
        } else {
            under(&top, root, &mut found);
        }
    }
    found
        .iter()
        .find(|path| path.join("WORK.md").is_file())
        .or_else(|| found.iter().find(|path| !is_external(tickets, path)))
        .or_else(|| found.first())
        .cloned()
}

/// Whether a folder sits under `<tickets>/_external/`.
pub fn is_external(tickets: &Path, dir: &Path) -> bool {
    dir.strip_prefix(tickets)
        .is_ok_and(|rel| rel.starts_with(EXTERNAL))
}

/// The place for a story with no folder yet.
pub fn fresh(tickets: &Path, service: &str, ours: bool) -> PathBuf {
    if ours {
        tickets.join(service)
    } else {
        tickets.join(EXTERNAL).join(service)
    }
}
