use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use prw_core::log;
use prw_core::process::Failed;
use prw_core::tokens::TokenPlace;
use prw_types::clock;
use prw_types::statedir::StateDir;

mod file;
pub mod jira;
pub mod slack;
mod store;

use file::PrivateFiles;
use jira::{JiraLoginData, KeptJira, ACCOUNT_JIRA, SERVICE_JIRA};
use slack::{KeptSlack, SlackTokenRecord, ACCOUNT_SLACK, SERVICE_SLACK};
use store::{SecretStore, SystemStore};

const SERVICE_GITHUB: &str = "pr-watch-github";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct CacheKey {
    tokens_dir: Option<PathBuf>,
    service: String,
    account: String,
}

#[derive(Clone)]
struct CachedToken {
    at: i64,
    value: String,
    place: TokenPlace,
}

#[derive(Clone, PartialEq, Eq)]
pub struct KeptToken {
    pub value: String,
    pub place: TokenPlace,
}

impl fmt::Debug for KeptToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeptToken")
            .field("value", &"<redacted>")
            .field("place", &self.place)
            .finish()
    }
}

impl CachedToken {
    fn kept(&self) -> KeptToken {
        KeptToken {
            value: self.value.clone(),
            place: self.place,
        }
    }
}

#[derive(Default)]
struct Cache {
    copies: HashMap<CacheKey, CachedToken>,
    failing: HashSet<CacheKey>,
}

fn global_cache() -> &'static Mutex<Cache> {
    static KEPT: OnceLock<Mutex<Cache>> = OnceLock::new();
    KEPT.get_or_init(Mutex::default)
}

enum CacheBacking {
    Global,
    #[cfg(test)]
    Local(Mutex<Cache>),
}

impl CacheBacking {
    fn with<R>(&self, f: impl FnOnce(&mut Cache) -> R) -> R {
        let mutex = match self {
            CacheBacking::Global => global_cache(),
            #[cfg(test)]
            CacheBacking::Local(local) => local,
        };
        let mut guard = mutex
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut guard)
    }
}

pub(crate) struct TokenStore<S: SecretStore> {
    store: S,
    tokens_dir: Option<PathBuf>,
    cache: CacheBacking,
}

impl<S: SecretStore> TokenStore<S> {
    pub(crate) fn global(store: S, tokens_dir: Option<PathBuf>) -> Self {
        Self {
            store,
            tokens_dir,
            cache: CacheBacking::Global,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_local_cache(store: S, tokens_dir: Option<PathBuf>) -> Self {
        Self {
            store,
            tokens_dir,
            cache: CacheBacking::Local(Mutex::default()),
        }
    }

    fn cache_key(&self, service: &str, account: &str) -> CacheKey {
        CacheKey {
            tokens_dir: self.tokens_dir.clone(),
            service: service.to_string(),
            account: account.to_string(),
        }
    }

    fn keep(&self, service: &str, account: &str, value: &str, place: TokenPlace) {
        let key = self.cache_key(service, account);
        self.cache.with(|cache| {
            if value.is_empty() {
                cache.copies.remove(&key);
            } else {
                cache.copies.insert(
                    key,
                    CachedToken {
                        at: clock::now(),
                        value: value.to_string(),
                        place,
                    },
                );
            }
        });
    }

    fn drop_cached(&self, service: &str, account: &str) {
        let key = self.cache_key(service, account);
        self.cache.with(|cache| {
            cache.copies.remove(&key);
        });
    }

    fn fresh(&self, service: &str, account: &str) -> Option<KeptToken> {
        let key = self.cache_key(service, account);
        self.cache.with(|cache| {
            cache
                .copies
                .get(&key)
                .filter(|copy| clock::now() - copy.at < Keychain::TTL)
                .map(CachedToken::kept)
        })
    }

    fn last_copy(&self, service: &str, account: &str) -> Option<KeptToken> {
        let key = self.cache_key(service, account);
        self.cache.with(|cache| {
            let copy = cache.copies.get_mut(&key)?;
            copy.at = clock::now();
            Some(copy.kept())
        })
    }

    fn note_failed(&self, service: &str, account: &str, why: &Failed) {
        if matches!(why, Failed::Halted(_)) {
            return;
        }
        let key = self.cache_key(service, account);
        if self.cache.with(|cache| cache.failing.insert(key)) {
            log::action(&format!(
                "keychain: {service} for {account} cannot be read: {why}"
            ));
        }
    }

    fn note_read(&self, service: &str, account: &str) {
        let key = self.cache_key(service, account);
        if self.cache.with(|cache| cache.failing.remove(&key)) {
            log::action(&format!("keychain: {service} for {account} is read again"));
        }
    }

    pub(crate) fn get_item(
        &self,
        service: &str,
        account: &str,
        file_key: &str,
    ) -> Result<Option<KeptToken>, Failed> {
        if let Some(kept) = self.fresh(service, account) {
            return Ok(Some(kept));
        }
        match self.store.get(service, account) {
            Ok(Some(value)) if !value.is_empty() => {
                self.note_read(service, account);
                self.keep(service, account, &value, TokenPlace::Store);
                Ok(Some(KeptToken {
                    value,
                    place: TokenPlace::Store,
                }))
            }
            Ok(_) => {
                self.note_read(service, account);
                if let Some(kept) = self.file_item(service, account, file_key) {
                    return Ok(Some(kept));
                }
                self.keep(service, account, "", TokenPlace::Store);
                Ok(None)
            }
            Err(why) => {
                self.note_failed(service, account, &why);
                if let Some(kept) = self.file_item(service, account, file_key) {
                    return Ok(Some(kept));
                }
                self.last_copy(service, account).map(Some).ok_or(why)
            }
        }
    }

    fn file_item(&self, service: &str, account: &str, file_key: &str) -> Option<KeptToken> {
        let dir = self.tokens_dir.as_deref()?;
        let value = PrivateFiles::in_dir(dir).read(file_key)?;
        self.keep(service, account, &value, TokenPlace::File);
        Some(KeptToken {
            value,
            place: TokenPlace::File,
        })
    }

    pub(crate) fn put_item(
        &self,
        service: &str,
        account: &str,
        file_key: &str,
        value: &str,
    ) -> Result<TokenPlace, Failed> {
        self.drop_cached(service, account);
        let store_err = match self.store.put(service, account, value) {
            Ok(()) => match self.store.get(service, account) {
                Ok(Some(read_back)) if read_back == value => {
                    if let Some(dir) = self.tokens_dir.as_deref() {
                        if let Err(why) = PrivateFiles::in_dir(dir).remove(file_key) {
                            return Err(Failed::Said(format!(
                                "cannot remove the private token file: {why}"
                            )));
                        }
                    }
                    self.keep(service, account, value, TokenPlace::Store);
                    return Ok(TokenPlace::Store);
                }
                Ok(_) => Failed::Said("the password store did not keep the token".into()),
                Err(why) => why,
            },
            Err(why) => why,
        };
        let Some(dir) = self.tokens_dir.as_deref() else {
            return Err(store_err);
        };
        PrivateFiles::in_dir(dir)
            .write(file_key, value)
            .map_err(|file_err| {
                Failed::Said(format!(
                    "{store_err}; private token file also failed: {file_err}"
                ))
            })?;
        self.keep(service, account, value, TokenPlace::File);
        Ok(TokenPlace::File)
    }

    pub(crate) fn place_of(&self, service: &str, account: &str, file_key: &str) -> TokenPlace {
        self.get_item(service, account, file_key)
            .ok()
            .flatten()
            .map_or(TokenPlace::None, |kept| kept.place)
    }

    pub(crate) fn forget_item(
        &self,
        service: &str,
        account: &str,
        file_key: &str,
    ) -> Result<(), Failed> {
        self.drop_cached(service, account);
        let (had_file, file_err) = match self.tokens_dir.as_deref() {
            Some(dir) => {
                let files = PrivateFiles::in_dir(dir);
                let existed = files.read_entry(file_key).is_some();
                (existed, files.remove(file_key).err())
            }
            None => (false, None),
        };
        let store_err = self.store.delete(service, account).err();
        match (store_err, file_err) {
            (None, None) => Ok(()),
            (Some(_), None) if had_file => Ok(()),
            (Some(err), None) => Err(err),
            (None, Some(err)) => Err(Failed::Said(format!(
                "cannot remove the private token file: {err}"
            ))),
            (Some(store_err), Some(file_err)) => {
                Err(Failed::Said(format!("{store_err}; {file_err}")))
            }
        }
    }

    pub(crate) fn promote_private_files(&self) {
        let Some(dir) = self.tokens_dir.as_deref() else {
            return;
        };
        let files = PrivateFiles::in_dir(dir);
        for name in files.list() {
            let Some(entry) = files.read_entry(&name) else {
                continue;
            };
            if name == ACCOUNT_JIRA || entry.account == ACCOUNT_JIRA {
                if let Ok(data) = serde_json::from_str::<JiraLoginData>(&entry.value) {
                    if !data.email.is_empty() && !data.token.is_empty() {
                        if let Err(why) = self.put_jira(&data.email, &data.token) {
                            tracing::warn!(%why, "could not promote Jira login from private file");
                        }
                    }
                }
                continue;
            }
            if name == ACCOUNT_SLACK || entry.account == ACCOUNT_SLACK {
                if let Err(why) =
                    self.put_item(SERVICE_SLACK, ACCOUNT_SLACK, ACCOUNT_SLACK, &entry.value)
                {
                    tracing::warn!(%why, "could not promote Slack token from private file");
                }
                continue;
            }
            if let Err(why) =
                self.put_item(SERVICE_GITHUB, &entry.account, &entry.account, &entry.value)
            {
                tracing::warn!(account = %entry.account, %why, "could not promote token from private file");
            }
        }
    }

    pub(crate) fn put_slack(&self, token: &str) -> Result<TokenPlace, Failed> {
        self.put_item(SERVICE_SLACK, ACCOUNT_SLACK, ACCOUNT_SLACK, token.trim())
    }

    pub(crate) fn put_slack_record(&self, record: &SlackTokenRecord) -> Result<TokenPlace, Failed> {
        let body = record.encode()?;
        self.put_item(SERVICE_SLACK, ACCOUNT_SLACK, ACCOUNT_SLACK, &body)
    }

    pub(crate) fn get_slack_record(&self) -> Result<Option<KeptSlack>, Failed> {
        let kept = self.get_item(SERVICE_SLACK, ACCOUNT_SLACK, ACCOUNT_SLACK)?;
        Ok(kept.and_then(|kept| {
            SlackTokenRecord::parse(&kept.value).map(|record| KeptSlack {
                record,
                place: kept.place,
            })
        }))
    }

    pub(crate) fn slack_place(&self) -> TokenPlace {
        self.place_of(SERVICE_SLACK, ACCOUNT_SLACK, ACCOUNT_SLACK)
    }

    pub(crate) fn forget_slack(&self) -> Result<(), Failed> {
        self.forget_item(SERVICE_SLACK, ACCOUNT_SLACK, ACCOUNT_SLACK)
    }

    pub(crate) fn put_jira(&self, email: &str, token: &str) -> Result<TokenPlace, Failed> {
        let body = serde_json::to_string(&JiraLoginData {
            email: email.to_string(),
            token: token.to_string(),
        })
        .map_err(|why| Failed::Said(format!("cannot encode Jira login: {why}")))?;
        self.put_item(SERVICE_JIRA, ACCOUNT_JIRA, ACCOUNT_JIRA, &body)
    }

    pub(crate) fn get_jira_owner_only(&self) -> Result<Option<KeptJira>, Failed> {
        let kept = self.get_item(SERVICE_JIRA, ACCOUNT_JIRA, ACCOUNT_JIRA)?;
        Ok(kept.and_then(|kept| {
            let login: JiraLoginData = serde_json::from_str(&kept.value).ok()?;
            (!login.email.is_empty() && !login.token.is_empty()).then_some(KeptJira {
                login,
                place: kept.place,
            })
        }))
    }

    pub(crate) fn get_jira_with_old(
        &self,
        old_file: Option<&Path>,
    ) -> Result<Option<KeptJira>, Failed> {
        if let Some(kept) = self.get_jira_owner_only()? {
            return Ok(Some(kept));
        }
        let old = old_file.and_then(jira::parse_old_credentials);
        Ok(old.map(|login| KeptJira {
            login,
            place: TokenPlace::File,
        }))
    }

    pub(crate) fn forget_jira_with_old(&self, old_file: Option<&Path>) -> Result<(), Failed> {
        let owner_err = self
            .forget_item(SERVICE_JIRA, ACCOUNT_JIRA, ACCOUNT_JIRA)
            .err();
        let old_err = old_file.and_then(|path| jira::remove_old_file(path).err());
        match (owner_err, old_err) {
            (None, None) => Ok(()),
            (Some(err), None) => Err(err),
            (None, Some(err)) => Err(Failed::Said(format!(
                "cannot remove old Jira login file: {err}"
            ))),
            (Some(owner_err), Some(old_err)) => {
                Err(Failed::Said(format!("{owner_err}; {old_err}")))
            }
        }
    }

    pub(crate) fn migrate_old_jira_from(&self, old_file: &Path) {
        let Some(old) = jira::parse_old_credentials(old_file) else {
            return;
        };
        let Ok(saved) = self.get_jira_owner_only() else {
            return;
        };
        if let Some(existing) = saved {
            if existing.login == old {
                if let Err(why) = jira::remove_old_file(old_file) {
                    tracing::warn!(path = %old_file.display(), %why, "could not remove old Jira credentials file");
                }
            } else {
                tracing::warn!(
                    "old Jira credentials file differs from saved login; leaving file untouched"
                );
            }
            return;
        }
        if self.put_jira(&old.email, &old.token).is_err() {
            return;
        }
        self.drop_cached(SERVICE_JIRA, ACCOUNT_JIRA);
        if self
            .get_jira_owner_only()
            .is_ok_and(|kept| kept.is_some_and(|kept| kept.login == old))
        {
            if let Err(why) = jira::remove_old_file(old_file) {
                tracing::warn!(path = %old_file.display(), %why, "could not remove old Jira credentials file");
            }
        }
    }
}

pub struct Keychain {
    state_dir: Option<StateDir>,
}

impl Keychain {
    pub const TTL: i64 = 60;

    pub fn in_dir(state_dir: &StateDir) -> Keychain {
        Keychain {
            state_dir: Some(state_dir.clone()),
        }
    }

    pub fn for_optional(state_dir: Option<&StateDir>) -> Keychain {
        match state_dir {
            Some(dir) => Self::in_dir(dir),
            None => Self::default_location(),
        }
    }

    fn default_location() -> Keychain {
        Keychain {
            state_dir: StateDir::find(None).ok(),
        }
    }

    fn account(host: &str) -> &str {
        if host.is_empty() {
            "github.com"
        } else {
            host
        }
    }

    fn store(&self) -> TokenStore<SystemStore> {
        TokenStore::global(SystemStore, self.state_dir.as_ref().map(StateDir::tokens))
    }

    pub fn get_github(&self, host: &str) -> Result<Option<String>, Failed> {
        let account = Self::account(host);
        let kept = self.store().get_item(SERVICE_GITHUB, account, account)?;
        Ok(kept.map(|kept| kept.value))
    }

    pub fn put_github(&self, host: &str, token: &str) -> Result<TokenPlace, Failed> {
        let account = Self::account(host);
        self.store()
            .put_item(SERVICE_GITHUB, account, account, token)
    }

    pub fn github_place(&self, host: &str) -> TokenPlace {
        let account = Self::account(host);
        self.store().place_of(SERVICE_GITHUB, account, account)
    }

    pub fn forget_github(&self, host: &str) -> Result<(), Failed> {
        let account = Self::account(host);
        self.store().forget_item(SERVICE_GITHUB, account, account)
    }

    pub fn on_start(&self) {
        let store = self.store();
        if let Some(old_file) = jira::old_credentials_file() {
            store.migrate_old_jira_from(&old_file);
        }
        store.promote_private_files();
    }

    pub fn get_jira(&self) -> Result<Option<KeptJira>, Failed> {
        self.store()
            .get_jira_with_old(jira::old_credentials_file().as_deref())
    }

    pub fn put_jira(&self, email: &str, token: &str) -> Result<TokenPlace, Failed> {
        self.store().put_jira(email, token)
    }

    pub fn forget_jira(&self) -> Result<(), Failed> {
        self.store()
            .forget_jira_with_old(jira::old_credentials_file().as_deref())
    }

    pub fn get_slack(&self) -> Result<Option<String>, Failed> {
        Ok(self
            .get_slack_record()?
            .map(|kept| kept.record.access_token))
    }

    pub fn get_slack_record(&self) -> Result<Option<KeptSlack>, Failed> {
        self.store().get_slack_record()
    }

    pub fn put_slack(&self, token: &str) -> Result<TokenPlace, Failed> {
        self.store().put_slack(token)
    }

    pub fn put_slack_record(&self, record: &SlackTokenRecord) -> Result<TokenPlace, Failed> {
        self.store().put_slack_record(record)
    }

    pub fn slack_place(&self) -> TokenPlace {
        self.store().slack_place()
    }

    pub fn forget_slack(&self) -> Result<(), Failed> {
        self.store().forget_slack()
    }

    pub fn get(host: &str) -> Result<Option<String>, Failed> {
        Self::default_location().get_github(host)
    }

    pub fn put(host: &str, token: &str) -> Result<TokenPlace, Failed> {
        Self::default_location().put_github(host, token)
    }

    pub fn forget(host: &str) -> Result<(), Failed> {
        Self::default_location().forget_github(host)
    }
}

#[cfg(test)]
#[path = "tests/keychain.rs"]
mod tests;
