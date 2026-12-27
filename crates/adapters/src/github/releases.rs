use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use super::asseturl::AssetUrl;
use super::releaselist::ReleaseList;
use super::{GithubApi, LIMIT};
use prw_core::HostError as Error;
use prw_types::reposlug::RepoSlug;

const DOWNLOAD: Duration = Duration::from_mins(15);

pub(super) struct GithubReleases<'a> {
    pub(super) github: &'a GithubApi,
    pub(super) host: &'a str,
    pub(super) repo: &'a RepoSlug,
}

impl GithubReleases<'_> {
    pub(super) fn list(&self) -> Result<String, Error> {
        self.github
            .read_on(self.host, &ReleaseList::path(self.repo))
    }

    pub(super) fn latest(&self) -> Result<String, Error> {
        self.github
            .read_on(self.host, &format!("repos/{}/releases/latest", self.repo))
    }

    pub(super) fn list_since(&self, etag: Option<&str>) -> Result<(Option<String>, String), Error> {
        let path = ReleaseList::path(self.repo);
        let mut headers = Vec::new();
        if let Some(etag) = etag {
            headers.push(("If-None-Match", etag));
        }
        let answer = self
            .github
            .api
            .read_with(self.host, &path, &headers, LIMIT)
            .map_err(Error::from_failed)?;
        Ok((answer.etag(), answer.body))
    }

    pub(super) fn download(&self, tag: &str, name: &str, folder: &Path) -> Result<(), Error> {
        let out = self.github.read_on(
            self.host,
            &format!("repos/{}/releases/tags/{tag}", self.repo),
        )?;
        let release: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: format!("GitHub's release {tag} is no JSON"),
            why,
        })?;
        let url = release["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|asset| asset["name"].as_str() == Some(name))
            .and_then(|asset| asset["url"].as_str())
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .ok_or_else(|| Error::Said(format!("release {tag} has no asset {name}")))?;
        AssetUrl::check(self.host, url)?;
        let bytes = self
            .github
            .api
            .read_bytes(
                self.host,
                url,
                &[("Accept", "application/octet-stream")],
                DOWNLOAD,
            )
            .map_err(Error::from_failed)?;
        std::fs::create_dir_all(folder)
            .map_err(|why| Error::Said(format!("cannot create {}: {why}", folder.display())))?;
        let target = folder.join(name);
        std::fs::write(&target, bytes)
            .map_err(|why| Error::Said(format!("cannot write {}: {why}", target.display())))
    }
}
