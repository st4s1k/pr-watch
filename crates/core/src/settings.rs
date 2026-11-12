//! What `config.json` names besides its switches: the watched repos (`Repo`) and the working hours. The file itself, its
//! read and its write, is `config`.

/// One repo of the config's `repos`: `repo` is `owner/name`, `name` its short name, `host` the GitHub host.
#[derive(Clone, Debug)]
pub struct Repo {
    pub repo: String,
    pub name: String,
    pub host: String,
    pub me: String,
    /// Your own clone of it (the repo's `folder`); empty: none set.
    pub folder: String,
}

impl Repo {
    /// What `gh -R` takes: `host/owner/repo` on an Enterprise host, `owner/repo` on github.com.
    pub fn gh_arg(&self) -> String {
        if self.host.is_empty() || self.host == "github.com" {
            self.repo.clone()
        } else {
            format!("{}/{}", self.host, self.repo)
        }
    }

    /// Your folder of it: the one set with the repo (`~` is your home), else `~/Workspace/<name>`; none when it is not
    /// there.
    pub fn your_folder(&self) -> Option<std::path::PathBuf> {
        let home = crate::home::user_dir()?;
        let folder = match self.folder.strip_prefix("~/") {
            _ if self.folder.is_empty() => home
                .join("Workspace")
                .join(self.repo.rsplit('/').next().unwrap_or("")),
            Some(rest) => home.join(rest),
            None => std::path::PathBuf::from(&self.folder),
        };
        folder.is_dir().then_some(folder)
    }

    /// Your folder of it, or the line saying why there is none (not found, or gone since you set it).
    pub fn your_folder_or_why(&self) -> Result<std::path::PathBuf, String> {
        self.your_folder().ok_or_else(|| {
            if self.folder.is_empty() {
                format!(
                    "no folder of yours for {}: none at ~/Workspace/{}, and none set in the repo's card in Settings › Repos & rules",
                    self.name,
                    self.repo.rsplit('/').next().unwrap_or(&self.name)
                )
            } else {
                format!(
                    "your folder of {}, {}, is gone: set another in the repo's card in Settings › Repos & rules",
                    self.name, self.folder
                )
            }
        })
    }

    /// A repo known only by its host and its `owner/repo` (a link in a comment): its name is that, no login of yours, no folder.
    pub fn at(host: &str, repo: &str) -> Repo {
        Repo {
            repo: repo.into(),
            name: repo.into(),
            host: host.into(),
            me: String::new(),
            folder: String::new(),
        }
    }

    /// The GitHub host: the repo's own, else github.com.
    pub fn host_or_default(&self) -> &str {
        if self.host.is_empty() {
            "github.com"
        } else {
            &self.host
        }
    }

    /// The address of PR `number` on its host.
    pub fn pr_url(&self, number: u64) -> String {
        format!(
            "https://{}/{}/pull/{number}",
            self.host_or_default(),
            self.repo
        )
    }
}

/// The hours of one `working_hours` setting.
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

/// True inside `hours` at `minutes` since local midnight; hours that wrap past midnight hold at night.
pub fn within(hours: Option<(u32, u32)>, minutes: u32) -> bool {
    match hours {
        None => true,
        Some((from, to)) if from == to => true,
        Some((from, to)) if from < to => (from..to).contains(&minutes),
        Some((from, to)) => minutes >= from || minutes < to,
    }
}

#[cfg(test)]
mod tests {
    use super::Repo;

    #[test]
    fn gh_takes_the_enterprise_host_before_the_name_but_not_github_com() {
        assert_eq!(
            Repo::at("ghe.acme.test", "acme/orders").gh_arg(),
            "ghe.acme.test/acme/orders"
        );
        assert_eq!(
            Repo::at("github.com", "acme/orders").gh_arg(),
            "acme/orders"
        );
    }
}
