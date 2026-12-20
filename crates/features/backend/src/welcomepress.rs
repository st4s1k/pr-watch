use prw_answers::refusal::Refusal;
use prw_answers::welcome::Welcome;
use prw_firstrun::welcome::Missing;
use prw_types::statedir::StateDir;

use crate::parts::BackendParts;

pub struct WelcomeRoutes;

impl WelcomeRoutes {
    pub fn welcome_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
    ) -> Result<Welcome, Refusal> {
        let raw = Missing::read_for(
            state_dir,
            parts.programs(),
            parts.host(),
            parts.board(),
            cfg!(feature = "plus"),
        )
        .answer();
        Refusal::from_json(raw)
    }
}
