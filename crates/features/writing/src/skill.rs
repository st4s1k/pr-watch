const MAX_LINES: usize = 500;
const MAX_BYTES: usize = 24 * 1024;
const KEYS: [&str; 4] = ["name", "description", "metadata", "allowed-tools"];

pub struct SkillShape<'a> {
    pub path: &'a str,
    pub text: &'a str,
}

impl SkillShape<'_> {
    pub fn is_skill(path: &str) -> bool {
        prw_types::hostpath::HostPath::name(prw_types::System::Windows, path) == "SKILL.md"
    }

    pub fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        let lines = self.text.lines().count();
        if lines > MAX_LINES {
            faults.push(format!(
                "{lines} lines, over {MAX_LINES}: move sections to references/"
            ));
        }
        if self.text.len() > MAX_BYTES {
            faults.push(format!(
                "{} bytes, over {MAX_BYTES}: move sections to references/",
                self.text.len()
            ));
        }
        faults.extend(self.foreign_keys());
        faults.extend(
            self.text
                .lines()
                .filter(|l| l.starts_with("!`"))
                .map(|_| "a line starting with !` runs a command at load time".to_string()),
        );
        faults
    }

    fn foreign_keys(&self) -> Vec<String> {
        let mut lines = self.text.lines();
        if lines.next() != Some("---") {
            return Vec::new();
        }
        lines
            .take_while(|l| *l != "---")
            .filter(|l| !l.starts_with([' ', '\t', '-', '#']))
            .filter_map(|l| l.split_once(':').map(|(key, _)| key.trim()))
            .filter(|key| !KEYS.contains(key))
            .map(|key| format!("frontmatter key `{key}` is read by Claude Code only"))
            .collect()
    }
}
