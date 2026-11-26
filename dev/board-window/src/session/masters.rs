#[derive(Clone, Copy, Default)]
pub struct Masters {
    pub api: bool,
    pub agy: bool,
}

impl Masters {
    pub fn of(state: &std::path::Path) -> Masters {
        Masters {
            api: state.join("api-key.on").exists(),
            agy: state.join("antigravity.on").exists(),
        }
    }
}
