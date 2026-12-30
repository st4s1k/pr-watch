use prw_core::claude;
use prw_core::config::Settings;
use prw_core::session::Kind;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;

pub(crate) struct Allowed<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Allowed<'a> {
    pub(crate) fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn skill_path(sub: Option<&str>) -> String {
        match claude::skills_folder() {
            Some(dir) => {
                let full = match sub {
                    Some(sub) => dir.join(sub),
                    None => dir,
                };
                HostPath::short_home(&full)
            }
            None => match sub {
                Some(sub) => format!("~/.claude/skills/{sub}"),
                None => "~/.claude/skills".into(),
            },
        }
    }

    pub(crate) fn read_folders(&self, kind: Kind, on_ticket: bool) -> Vec<String> {
        let copies = self.state_dir.join("skills");
        let plugin = self.state_dir.session_skills();
        if on_ticket {
            return vec![
                Self::skill_path(None),
                copies.display().to_string(),
                plugin.display().to_string(),
            ];
        }
        let mut folders: Vec<String> = prw_guard::spec(kind)
            .skills
            .iter()
            .flat_map(|skill| {
                vec![
                    Self::skill_path(Some(skill)),
                    copies.join(skill).display().to_string(),
                    plugin.join("skills").join(skill).display().to_string(),
                ]
            })
            .collect();
        if matches!(kind, Kind::Fix) {
            folders.push(
                copies
                    .join("prw-pr-implement")
                    .join("references")
                    .display()
                    .to_string(),
            );
            folders.push(
                plugin
                    .join("skills")
                    .join("prw-pr-implement")
                    .join("references")
                    .display()
                    .to_string(),
            );
            folders.push(Self::skill_path(Some("verify-changes")));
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
        allow.extend(["Read", "Glob", "Grep"].map(String::from));
        if !matches!(kind, Kind::Review | Kind::Watch) {
            allow.extend(["Write", "Edit"].map(String::from));
        }
        allow
    }
}
