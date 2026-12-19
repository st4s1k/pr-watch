use std::path::{Path, PathBuf};

use prw_core::config::Settings;
use prw_core::session::env::DockerEnv;
use prw_core::session::Kind;
use prw_types::paths;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;
use prw_types::SessionId;

use crate::options::Job;

pub(crate) struct SessionEnv<'a> {
    state_dir: &'a StateDir,
}

impl<'a> SessionEnv<'a> {
    pub(crate) fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub(crate) fn session_skills(&self, kind: Kind) -> Option<PathBuf> {
        let folder = self.state_dir.session_skills();
        let wanted = prw_guard::spec(kind)
            .skills
            .iter()
            .any(|skill| paths::SESSION_ONLY.contains(skill));
        (wanted && folder.is_dir()).then_some(folder)
    }

    pub(crate) fn tickets_folder(setting: &str, kind: Kind) -> Option<PathBuf> {
        if setting.is_empty() || !matches!(kind, Kind::Review) {
            return None;
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let dir = match (setting.strip_prefix("~/"), home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(setting),
        };
        dir.is_dir().then_some(dir)
    }

    pub(crate) fn ticket_work(&self, kind: Kind, ticket: &str) -> Option<PathBuf> {
        if !kind.on_ticket() && kind != Kind::Fix {
            return None;
        }
        TicketKey::parse_unit(ticket)
            .ok()
            .map(|(key, _)| self.state_dir.ticket_work(&key))
    }

    pub(crate) fn vars(
        &self,
        prw: &Path,
        job: &Job,
        kind: Kind,
        id: &SessionId,
    ) -> Vec<(String, String)> {
        let state_dir = self.state_dir;
        let mut path: Vec<PathBuf> = Vec::new();
        if let Ok(bin) = prw_core::session::start::bin_dir() {
            path.push(bin);
        }
        if let Some(dir) = prw.parent().map(Path::to_path_buf) {
            if !path.contains(&dir) {
                path.push(dir);
            }
        }
        path.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        let helper = format!(
            "!'{}' git-credential",
            prw.to_string_lossy().replace('\'', "'\\''")
        );
        let mut env = vec![
            ("PR_WATCH_BACKGROUND".to_string(), id.to_string()),
            ("PRW_STATE_DIR".into(), state_dir.display().to_string()),
            ("PRW_SESSION_KIND".into(), kind.word().to_string()),
            ("GH_BROWSER".into(), "true".into()),
            ("GIT_CONFIG_COUNT".into(), "2".into()),
            ("GIT_CONFIG_KEY_0".into(), "credential.helper".into()),
            ("GIT_CONFIG_VALUE_0".into(), String::new()),
            ("GIT_CONFIG_KEY_1".into(), "credential.helper".into()),
            ("GIT_CONFIG_VALUE_1".into(), helper),
            (
                "PATH".into(),
                std::env::join_paths(path)
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            ),
        ];
        let host = Settings::of(state_dir)
            .watched()
            .into_iter()
            .find(|repo| repo.name.as_str() == job.repo)
            .map(|repo| repo.host)
            .filter(|host| !host.is_empty() && host != "github.com");
        env.extend(host.map(|host| ("GH_HOST".to_string(), host)));
        env.extend(DockerEnv::new(state_dir).vars());
        env
    }
}
