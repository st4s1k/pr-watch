use std::collections::HashMap;

use prw_core::githost::Unread;
use prw_core::log;
use prw_types::settings;
use prw_types::GitLogin;

#[derive(Default)]
pub struct Logins {
    pub repos: Vec<settings::Repo>,
    pub unread: HashMap<String, Unread>,
}

pub(super) enum Login {
    Read(GitLogin),
    Kept(GitLogin),
    Unread(Unread),
}

impl Login {
    pub(super) fn choose(
        host: &str,
        read: Result<GitLogin, Unread>,
        kept: impl FnOnce() -> Option<GitLogin>,
    ) -> Self {
        let why = match read {
            Ok(login) => return Login::Read(login),
            Err(why) => why,
        };
        match kept() {
            Some(kept) => {
                log::action(&format!(
                    "{host}: your GitHub login could not be read ({}); the name kept before, {kept}, is used",
                    why.why
                ));
                Login::Kept(kept)
            }
            None => Login::Unread(why),
        }
    }
}
