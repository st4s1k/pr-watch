// A Dock start gets PATH=/usr/bin:/bin:/usr/sbin:/sbin, which lacks Homebrew and ~/.local/bin (runner/ts/world.mjs BIN_DIRS).

/// The PATH of a Dock start
pub struct DockPath;

impl DockPath {
    /// `path` with Homebrew's, the system's and `home`'s `.local/bin` added where they are missing
    pub fn fixed(path: &str, home: &str) -> String {
        let mut parts: Vec<String> = path
            .split(':')
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect();
        let local = format!("{home}/.local/bin");
        let mut wanted = vec!["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"];
        if !home.is_empty() {
            wanted.push(&local);
        }
        for dir in wanted {
            if !parts.iter().any(|p| p == dir) {
                parts.push(dir.to_string());
            }
        }
        parts.join(":")
    }
}
