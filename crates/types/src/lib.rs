pub mod accountid;
pub mod binary;
pub mod chatid;
pub mod claim;
pub mod clock;
pub mod clocks;
pub mod commitsha;
pub mod computer;
pub mod conversationid;
pub mod failure;
pub mod footer;
pub mod gitlogin;
pub mod inline;
pub mod leave;
pub mod loads;
pub mod optid;
pub mod paths;
pub mod prkey;
pub mod reponame;
pub mod reporef;
pub mod reposlug;
pub mod seen;
pub mod sessionid;
pub mod settings;
mod settingserror;
pub mod statedir;
pub mod ticketkey;
pub mod uncounted;
pub mod usagelimits;
pub mod version;
pub mod whole;
pub mod window;
pub mod worded;

pub use accountid::{AccountId, BadAccountId};
pub use commitsha::CommitSha;
pub use conversationid::ConversationId;
pub use gitlogin::{BadGitLogin, GitLogin};
pub use prkey::{PrKey, PrNumber};
pub use reponame::RepoName;
pub use reporef::RepoRef;
pub use reposlug::RepoSlug;
pub use sessionid::SessionId;
pub use settingserror::SettingsError;
pub use ticketkey::TicketKey;

#[cfg(test)]
#[path = "tests/random_texts.rs"]
mod random_texts;
