use crate::process::Failed;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenPlace {
    Store,
    File,
    #[default]
    None,
}

impl TokenPlace {
    pub fn store_name() -> &'static str {
        #[cfg(target_os = "macos")]
        {
            "the Keychain"
        }
        #[cfg(target_os = "windows")]
        {
            "Credential Manager"
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            "the system's password store"
        }
    }

    pub fn note(self) -> Option<String> {
        match self {
            TokenPlace::Store => Some(format!("Kept in {}", Self::store_name())),
            TokenPlace::File => {
                Some("Kept in a private file: no password store on this system".into())
            }
            TokenPlace::None => None,
        }
    }

    pub fn saved_line(self) -> String {
        match self {
            TokenPlace::Store => format!("Saved. Kept in {}.", Self::store_name()),
            TokenPlace::File => {
                "Saved. Kept in a private file: no password store on this system.".into()
            }
            TokenPlace::None => "Saved.".into(),
        }
    }
}

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Tokens: Send + Sync {
    fn forget_github(&self, host: &str) -> Result<(), Failed>;
    fn forget_jira(&self) -> Result<(), Failed>;
}
