// The node that runs .ts files (22.18 or newer), the twin of runner/ts.sh's find_node: the first on PATH, else Homebrew's,
// else nvm's newest. Used by the SonarQube scan (cmds/sonarscan.rs) and setup (cmds/devsetup/). `on_path` finds any program.
use std::path::{Path, PathBuf};
use std::process::Command;

/// nvm's node paths (.../v24.1.0/bin/node), the newest first: v24 before v9, by number, not by name
pub fn newest_first(mut paths: Vec<String>) -> Vec<String> {
    let number = |path: &str| -> Vec<u64> {
        let version = path.trim_end_matches("/bin/node").rsplit("/v").next().unwrap_or("");
        version.split('.').map(|n| n.parse().unwrap_or(0)).collect()
    };
    paths.sort_by_key(|p| std::cmp::Reverse(number(p)));
    paths
}

/// Whether this node runs .ts files as they are
fn runs_ts(node: &Path) -> bool {
    let out = Command::new(node).args(["-p", "process.features.typescript"]).output();
    out.is_ok_and(|o| matches!(String::from_utf8_lossy(&o.stdout).trim(), "strip" | "transform"))
}

/// The first program of that name on PATH
pub fn on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_file())
}

fn nvm_nodes() -> Vec<String> {
    let Some(home) = std::env::var_os("HOME") else { return Vec::new() };
    let Ok(versions) = std::fs::read_dir(PathBuf::from(home).join(".nvm/versions/node")) else { return Vec::new() };
    let found = versions.flatten().map(|v| v.path().join("bin/node")).filter(|p| p.is_file());
    newest_first(found.map(|p| p.to_string_lossy().into_owned()).collect())
}

/// The first node that runs .ts files; none when there is no such node
pub fn find() -> Option<PathBuf> {
    let fixed = ["/opt/homebrew/bin/node", "/usr/local/bin/node"].map(PathBuf::from);
    let found = on_path("node").into_iter().chain(fixed).chain(nvm_nodes().into_iter().map(PathBuf::from));
    found.filter(|p| p.is_file()).find(|p| runs_ts(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_node_comes_first_by_number() {
        let paths = ["/h/.nvm/versions/node/v9.11.2/bin/node", "/h/.nvm/versions/node/v24.1.0/bin/node", "/h/.nvm/versions/node/v22.18.0/bin/node"];
        let sorted = newest_first(paths.iter().map(|p| p.to_string()).collect());
        assert_eq!(sorted, [paths[1], paths[2], paths[0]]);
    }
}
