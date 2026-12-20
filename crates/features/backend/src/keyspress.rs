use std::collections::BTreeMap;

use prw_answers::refusal::Refusal;
use prw_answers::settings::KeysAnswer;
use prw_core::keymap::KeyMap;
use prw_store::memory::Memory;
use prw_store::store::{Db, Store};
use prw_store::DbChange;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::runtime::AppRuntime;

pub struct KeyRoutes;

impl KeyRoutes {
    pub fn read_typed(state_dir: &StateDir) -> Result<KeysAnswer, Refusal> {
        let kept = Store::open_read(&state_dir.db())
            .map_err(|why| why.to_string())
            .and_then(|conn| Memory::on(&conn).kept_keys().map_err(|why| why.line))
            .map_err(Refusal::failed)?;
        Ok(KeysAnswer {
            keys: kept.entries().clone(),
        })
    }

    pub fn keep_typed(
        runtime: &AppRuntime,
        keys: &BTreeMap<String, String>,
    ) -> Result<String, Refusal> {
        let parsed =
            KeyMap::parse_map(keys).map_err(|rule| Refusal::bad_input(rule.to_string()))?;
        match runtime.write_blocking(KeysKept { keys: parsed }) {
            Ok(Ok(())) => {
                runtime.nudge();
                Ok("Kept.".into())
            }
            Ok(Err(why)) => Err(Refusal::failed(why.line)),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }
}

struct KeysKept {
    keys: KeyMap,
}

impl DbChange for KeysKept {
    type Answer = Result<(), Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        Memory::on(db).keep_keys(&self.keys, clock::now())
    }
}
