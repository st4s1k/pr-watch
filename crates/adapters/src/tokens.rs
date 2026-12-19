use prw_core::process::Failed;
use prw_core::tokens::Tokens;

use crate::jira;
use crate::keychain::Keychain;

pub struct HostTokens;

impl Tokens for HostTokens {
    fn forget_github(&self, host: &str) -> Result<(), Failed> {
        Keychain::forget(host)
    }

    fn forget_jira(&self) -> Result<(), Failed> {
        jira::forget().map_err(|why| Failed::Said(why.to_string()))
    }
}
