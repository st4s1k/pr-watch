#![forbid(unsafe_code)]

use std::path::PathBuf;

pub struct AccountHome;

impl AccountHome {
    #[cfg(unix)]
    pub fn path() -> Option<PathBuf> {
        use uzers::os::unix::UserExt;

        let user = uzers::get_user_by_uid(uzers::get_current_uid())?;
        Some(user.home_dir().to_path_buf())
    }

    #[cfg(not(unix))]
    pub fn path() -> Option<PathBuf> {
        None
    }
}
