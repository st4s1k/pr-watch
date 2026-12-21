use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{Connection, Result as SqlResult};

static TEMPLATE: OnceLock<Mutex<Connection>> = OnceLock::new();

pub(crate) struct Template;

impl Template {
    pub(crate) fn copy_into(
        conn: &mut Connection,
        migrated: impl FnOnce() -> SqlResult<Connection>,
    ) -> SqlResult<()> {
        let template = Self::shared(migrated)?;
        let backup = Backup::new(&template, conn)?;
        backup.run_to_completion(i32::MAX, Duration::ZERO, None)
    }

    fn shared(
        migrated: impl FnOnce() -> SqlResult<Connection>,
    ) -> SqlResult<MutexGuard<'static, Connection>> {
        let template = match TEMPLATE.get() {
            Some(template) => template,
            None => {
                let made = migrated()?;
                TEMPLATE.get_or_init(|| Mutex::new(made))
            }
        };
        Ok(template.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
#[path = "tests/template.rs"]
mod tests;
