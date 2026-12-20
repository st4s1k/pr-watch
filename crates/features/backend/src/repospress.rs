use prw_answers::refusal::Refusal;
use prw_answers::settings::SeenReposAnswer;
use prw_core::config::Settings;
use prw_firstrun::repos::Seen;
use prw_settings::actions::Press;
use prw_settings::file::ConfigFile;
use prw_types::statedir::StateDir;

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct RepoRoutes;

impl RepoRoutes {
    pub fn seen_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
    ) -> Result<SeenReposAnswer, Refusal> {
        let host = Settings::of(state_dir).github_host();
        let list = parts
            .host_or()
            .map_err(str::to_string)
            .and_then(|host_api| Seen::kept(&host, host_api).map_err(|why| why.to_string()))
            .map_err(Refusal::upstream)?;
        let raw = ConfigFile::of(state_dir).read_or_empty();
        let repos = Refusal::from_json(Seen::answer(&list, &raw))?;
        Ok(SeenReposAnswer { ok: true, repos })
    }

    pub fn add_typed(runtime: &AppRuntime, repo: &str) -> Result<String, Refusal> {
        let press = Press {
            state_dir: &runtime.state_dir,
            by: "window: add repo".into(),
        };
        match press.add_repo(repo) {
            Ok(message) => {
                runtime.nudge();
                Ok(message)
            }
            Err(why) => Err(Refusal::bad_input(why.to_string())),
        }
    }
}
