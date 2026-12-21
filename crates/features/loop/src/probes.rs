use prw_core::githost::GitHost;

use crate::logins::Logins;

pub struct Probes<'a> {
    pub account: Option<&'a dyn GitHost>,
    pub probe_github: bool,
    pub logins: &'a dyn Logins,
}
