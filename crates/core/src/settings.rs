use crate::prkey::PrNumber;
use crate::SettingsError;

#[derive(Clone, Debug)]
pub struct Repo {
    pub repo: String,
    pub name: String,
    pub host: String,
    pub me: String,
    pub folder: String,
}

impl Repo {
    pub fn gh_arg(&self) -> String {
        if self.host.is_empty() || self.host == "github.com" {
            self.repo.clone()
        } else {
            format!("{}/{}", self.host, self.repo)
        }
    }

    pub fn your_folder(&self) -> Option<std::path::PathBuf> {
        let home = crate::computer::Computer::user_dir()?;
        let folder = match self.folder.strip_prefix("~/") {
            _ if self.folder.is_empty() => home
                .join("Workspace")
                .join(self.repo.rsplit('/').next().unwrap_or("")),
            Some(rest) => home.join(rest),
            None => std::path::PathBuf::from(&self.folder),
        };
        folder.is_dir().then_some(folder)
    }

    pub fn your_folder_or_why(&self) -> Result<std::path::PathBuf, SettingsError> {
        self.your_folder().ok_or_else(|| {
            if self.folder.is_empty() {
                SettingsError::NoFolder {
                    name: self.name.clone(),
                    short: self
                        .repo
                        .rsplit('/')
                        .next()
                        .unwrap_or(&self.name)
                        .to_string(),
                }
            } else {
                SettingsError::FolderGone {
                    name: self.name.clone(),
                    folder: self.folder.clone(),
                }
            }
        })
    }

    pub fn at(host: &str, repo: &str) -> Repo {
        Repo {
            repo: repo.into(),
            name: repo.into(),
            host: host.into(),
            me: String::new(),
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
        path.next()
            .is_none()
            .then(|| (Repo::at(host, &format!("{owner}/{repo}")), number))
    }

    pub fn host_or_default(&self) -> &str {
        if self.host.is_empty() {
            "github.com"
        } else {
            &self.host
        }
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
