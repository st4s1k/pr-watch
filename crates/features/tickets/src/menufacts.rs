use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_sessions::record::Record;
use prw_store::store::Db;
use prw_types::statedir::StateDir;

use crate::Instructions;

pub struct MenuFacts {
    pub(crate) claude: bool,
    pub(crate) startable: bool,
    pub(crate) live: Vec<Record>,
}

impl MenuFacts {
    pub fn read(state_dir: &StateDir, conn: &Db) -> Self {
        Self {
            claude: Providers::new(state_dir).used_clis().contains(&Cli::Claude),
            startable: (Instructions { state_dir }).mine_usable().is_ok(),
            live: Record::live(conn).unwrap_or_default(),
        }
    }
}
