use prw_answers::refusal::Refusal;
use prw_answers::usage::UsageAnswer;
use prw_core::config::Settings;
use prw_sessions::mine::Mine;
use prw_sessions::usage::SessionUsage;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct UsagePress;

impl UsagePress {
    pub fn usage_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
    ) -> Result<UsageAnswer, Refusal> {
        SessionUsage::answer_typed(state_dir, parts.claude(), clock::now())
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn open_mine_typed(runtime: &AppRuntime, pr: &PrKey) -> Result<String, Refusal> {
        if pr.repo().is_empty() {
            return Err(Refusal::bad_input("no PR named"));
        }
        let key = pr.to_string();
        let name = pr.repo();
        let prompt = Store::open_read(&runtime.state_dir.db())
            .ok()
            .and_then(|conn| prw_reviews::View::held_prompt(&conn, &key));
        let Some(prompt) = prompt else {
            return Err(Refusal::conflict(format!(
                "{}: no limit holds it now",
                pr.shown()
            )));
        };
        let Some(repo) = Settings::of(&runtime.state_dir)
            .watched()
            .into_iter()
            .find(|repo| repo.name.as_str() == name)
        else {
            return Err(Refusal::conflict(format!(
                "{name} is no repo PR Watch watches"
            )));
        };
        let folder = repo
            .your_folder_or_why()
            .map_err(|why| Refusal::conflict(why.to_string()))?;
        Mine::of(
            &runtime.state_dir,
            runtime.parts.sessions(),
            runtime.parts.programs(),
            &folder,
            &prompt,
        )
        .open(pr)
        .map(|_| {
            runtime.nudge();
            format!("Your session on {} is open", pr.shown())
        })
        .map_err(Refusal::conflict)
    }
}
