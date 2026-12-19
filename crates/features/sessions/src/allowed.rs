use prw_core::config::Settings;
use prw_core::session::Kind;
use prw_types::paths;
use prw_types::statedir::StateDir;

pub(crate) struct Allowed<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Allowed<'a> {
    pub(crate) fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub(crate) fn read_folders(&self, kind: Kind, on_ticket: bool) -> Vec<String> {
        let copies = self.state_dir.join("skills");
        let plugin = self.state_dir.session_skills();
        if on_ticket {
            return vec![
                "~/.claude/skills".into(),
                copies.display().to_string(),
                plugin.display().to_string(),
            ];
        }
        let mut folders: Vec<String> = prw_guard::spec(kind)
            .skills
            .iter()
            .flat_map(|skill| {
                let mut own = vec![
                    format!("~/.claude/skills/{skill}"),
                    copies.join(skill).display().to_string(),
                ];
                if paths::SESSION_ONLY.contains(skill) {
                    own.push(plugin.join("skills").join(skill).display().to_string());
                }
                own
            })
            .collect();
        if matches!(kind, Kind::Fix) {
            folders.push(
                copies
                    .join("prw-pr-implement/references")
                    .display()
                    .to_string(),
            );
            folders.push(
                plugin
                    .join("skills/prw-pr-implement/references")
                    .display()
                    .to_string(),
            );
            folders.push("~/.claude/skills/verify-changes".into());
            folders.extend(
                Settings::of(self.state_dir)
                    .watched()
                    .iter()
                    .filter_map(prw_types::settings::Repo::your_folder)
                    .map(|clone| clone.display().to_string()),
            );
        }
        folders
    }

    pub(crate) fn permissions(kind: Kind) -> Vec<String> {
        let mut allow = prw_guard::KindWords(kind).permissions();
        allow.extend(["Read", "Write", "Edit", "Glob", "Grep"].map(String::from));
        allow
    }
}
