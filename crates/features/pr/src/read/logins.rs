use std::collections::HashMap;

use prw_core::githost::Unread;
use prw_types::settings;

#[derive(Default)]
pub struct Logins {
    pub repos: Vec<settings::Repo>,
    pub unread: HashMap<String, Unread>,
}
