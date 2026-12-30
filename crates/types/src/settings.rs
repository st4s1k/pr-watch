use crate::clock;
use crate::computer::Computer;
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
        let folder = if self.folder.is_empty() {
            Computer::user_dir()?
                .join("Workspace")
                .join(self.repo.name())
        } else {
            Computer::expand_home(&self.folder)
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
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        let mut path = String::new();
        for byte in file.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
                path.push(char::from(byte));
            } else {
                path.push('%');
                path.push(char::from(HEX[usize::from(byte >> 4)]));
                path.push(char::from(HEX[usize::from(byte & 0x0F)]));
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

pub const HOURS_FROM: &str = "08:00";
pub const HOURS_TO: &str = "19:00";

pub fn minutes_of(time: &str) -> Option<u32> {
    let (hour, minute) = time.trim().split_once(':')?;
    let digits = |part: &str, len: std::ops::RangeInclusive<usize>| {
        len.contains(&part.len()) && part.chars().all(|c| c.is_ascii_digit())
    };
    if !(digits(hour, 1..=2) && digits(minute, 2..=2)) {
        return None;
    }
    let (hour, minute) = (hour.parse::<u32>().ok()?, minute.parse::<u32>().ok()?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

pub fn hhmm(time: &str) -> Option<String> {
    minutes_of(time).map(|minutes| format!("{:02}:{:02}", minutes / 60, minutes % 60))
}

pub fn hours_in(config: &serde_json::Value) -> &serde_json::Value {
    [&config["working_hours"], &config["auto_review"]["hours"]]
        .into_iter()
        .find(|hours| hours.as_object().is_some_and(|map| !map.is_empty()))
        .unwrap_or(&config["working_hours"])
}

pub fn hours_on(setting: &serde_json::Value) -> bool {
    setting["on"].as_bool().unwrap_or_else(|| {
        ["from", "to"].iter().any(|end| {
            setting[end]
                .as_str()
                .is_some_and(|text| !text.trim().is_empty())
        })
    })
}

pub fn hours_from(setting: &serde_json::Value) -> String {
    hours_end(setting, "from", HOURS_FROM)
}

pub fn hours_to(setting: &serde_json::Value) -> String {
    hours_end(setting, "to", HOURS_TO)
}

fn hours_end(setting: &serde_json::Value, key: &str, default: &str) -> String {
    setting[key]
        .as_str()
        .and_then(hhmm)
        .unwrap_or_else(|| default.into())
}

pub fn hours_of(setting: &serde_json::Value) -> Option<(u32, u32)> {
    let minutes = |time: String| minutes_of(&time).unwrap_or_default();
    hours_on(setting).then(|| (minutes(hours_from(setting)), minutes(hours_to(setting))))
}

pub fn within(hours: Option<(u32, u32)>, minutes: u32) -> bool {
    match hours {
        None => true,
        Some((from, to)) if from == to => true,
        Some((from, to)) if from < to => (from..to).contains(&minutes),
        Some((from, to)) => minutes >= from || minutes < to,
    }
}

pub fn hours_began(hours: Option<(u32, u32)>, now: i64) -> Option<i64> {
    let (from, _) = hours.filter(|(from, to)| from != to)?;
    let minutes = clock::local_minutes(now);
    if !within(hours, minutes) {
        return None;
    }
    let ago = (i64::from(minutes) - i64::from(from)).rem_euclid(clock::DAY / 60);
    Some(now - now.rem_euclid(60) - ago * 60)
}

#[cfg(test)]
#[path = "tests/settings.rs"]
mod tests;
