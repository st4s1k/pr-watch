use prw_firstrun::welcome::Missing;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::parts::BackendParts;

pub struct WelcomeRoutes;

impl WelcomeRoutes {
    pub fn welcome(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        (
            200,
            Missing::read_for(
                state_dir,
                parts.programs(),
                parts.host(),
                parts.board(),
                cfg!(feature = "plus"),
            )
            .answer(),
        )
    }
}
