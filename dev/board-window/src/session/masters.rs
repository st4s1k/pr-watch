// Which master switches are on: the API credit's and Antigravity's (a resting credit or pool is `World::ready`'s, not a switch).

/// Which master switches are on
#[derive(Clone, Copy, Default)]
pub struct Masters {
    pub api: bool,
    pub agy: bool,
}

impl Masters {
    /// The switches in `state`: the flags api-key.on and antigravity.on
    pub fn of(state: &std::path::Path) -> Masters {
        Masters {
            api: state.join("api-key.on").exists(),
            agy: state.join("antigravity.on").exists(),
        }
    }
}
