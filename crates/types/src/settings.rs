use std::fmt::Write as _;

use crate::gitlogin::GitLogin;
use crate::prkey::PrNumber;
use crate::reponame::RepoName;
use crate::reposlug::RepoSlug;
use crate::SettingsError;

#[derive(Clone, Debug)]
pub struct Repo {
    pub repo: RepoSlug,
    pub name: RepoName,
    pub host: String,
    pub me: Option<GitLogin>,
    pub folder: String,
}

impl Repo {
    pub fn gh_arg(&self) -> String {
        if self.host.is_empty() || self.host == "github.com" {
            self.repo.to_string()
        } else {
            format!("{}/{}", self.host, self.repo)
        }
    }

    pub fn your_folder(&self) -> Option<std::path::PathBuf> {
        let home = crate::computer::Computer::user_dir()?;
        let folder = match self.folder.strip_prefix("~/") {
            _ if self.folder.is_empty() => home.join("Workspace").join(self.repo.name()),
            Some(rest) => home.join(rest),
            None => std::path::PathBuf::from(&self.folder),
        };
        folder.is_dir().then_some(folder)
    }

    pub fn your_folder_or_why(&self) -> Result<std::path::PathBuf, SettingsError> {
        self.your_folder().ok_or_else(|| {
            if self.folder.is_empty() {
                SettingsError::NoFolder {
                    name: self.name.to_string(),
                    short: self.repo.name().to_string(),
                }
            } else {
                SettingsError::FolderGone {
                    name: self.name.to_string(),
                    folder: self.folder.clone(),
                }
            }
        })
    }

    pub fn at(host: &str, repo: RepoSlug) -> Repo {
        Repo {
            name: repo.short_name(),
            repo,
            host: host.into(),
            me: None,
            folder: String::new(),
        }
    }

    pub fn unwatched(host: &str, repo: RepoSlug) -> Repo {
        Repo {
            name: RepoName::from_known(format!("{}__{}", repo.owner(), repo.name())),
            repo,
            host: host.into(),
            me: None,
            folder: String::new(),
        }
    }

    pub fn pull_of(link: &str) -> Option<(Repo, PrNumber)> {
        let at = link.find("/pull/")?;
        let start = link[..at].rfind("://")? + 3;
        let mut path = link[start..at].split('/');
        let (host, owner, repo) = (path.next()?, path.next()?, path.next()?);
        let number: String = link[at + 6..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        let number = PrNumber::new(number.parse().ok()?);
        if path.next().is_some() {
            return None;
        }
        let slug: RepoSlug = format!("{owner}/{repo}").parse().ok()?;
        Some((Repo::at(host, slug), number))
    }

    pub fn host_or_default(&self) -> &str {
        if self.host.is_empty() {
            "github.com"
        } else {
            &self.host
        }
    }

    pub fn blob_url(&self, head: &str, file: &str, line: Option<u32>) -> String {
        let mut path = String::new();
        for byte in file.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
                path.push(char::from(byte));
            } else {
                let _ = write!(path, "%{byte:02X}");
            }
        }
        let at = line.map(|line| format!("#L{line}")).unwrap_or_default();
        format!(
            "https://{}/{}/blob/{head}/{path}{at}",
            self.host_or_default(),
            self.repo
        )
    }

    pub fn pr_url(&self, number: PrNumber) -> String {
        format!(
            "https://{}/{}/pull/{number}",
            self.host_or_default(),
            self.repo
        )
    }
}

pub fn hours_of(setting: &serde_json::Value) -> Option<(u32, u32)> {
    let on = setting["on"]
        .as_bool()
        .unwrap_or(setting["from"].is_string());
    let minutes = |key: &str| {
        let (hour, minute) = setting[key].as_str()?.split_once(':')?;
        Some(hour.parse::<u32>().ok()? * 60 + minute.parse::<u32>().ok()?)
    };
    on.then(|| Some((minutes("from")?, minutes("to")?)))?
}

pub fn within(hours: Option<(u32, u32)>, minutes: u32) -> bool {
    match hours {
        None => true,
        Some((from, to)) if from == to => true,
        Some((from, to)) if from < to => (from..to).contains(&minutes),
        Some((from, to)) => minutes >= from || minutes < to,
    }
}

#[cfg(test)]
#[path = "tests/settings.rs"]
mod tests;
