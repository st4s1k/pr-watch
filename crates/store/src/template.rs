use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{Connection, Result as SqlResult};

static TEMPLATE: OnceLock<Mutex<Connection>> = OnceLock::new();

pub(crate) struct Template;

impl Template {
    pub(crate) fn lay(
        path: &Path,
        conn: &mut Connection,
        migrate: fn(&mut Connection) -> SqlResult<()>,
    ) -> SqlResult<()> {
        if path != Path::new(":memory:") {
            return migrate(conn);
        }
        let template = Self::shared(migrate)?;
        let backup = Backup::new(&template, conn)?;
        backup.run_to_completion(i32::MAX, Duration::ZERO, None)
    }

    fn shared(
        migrate: fn(&mut Connection) -> SqlResult<()>,
    ) -> SqlResult<MutexGuard<'static, Connection>> {
        let template = if let Some(template) = TEMPLATE.get() {
            template
        } else {
            let mut made = Connection::open_in_memory()?;
            migrate(&mut made)?;
            TEMPLATE.get_or_init(|| Mutex::new(made))
        };
        Ok(template.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
#[path = "tests/template.rs"]
mod tests;
