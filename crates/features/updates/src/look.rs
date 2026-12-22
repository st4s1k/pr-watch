use std::collections::BTreeMap;
use std::fmt::Display;

use crate::cause::Cause;
use prw_answers::updateline::UpdateCheckAnswer;
use prw_core::changelog::Changelog;
use prw_core::config::Settings;
use prw_core::git::{Files, Git};
use prw_core::here::Here;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::HostError;
use prw_errors::Report;
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::version::Version;
use serde_json::{json, Value};

use crate::lock::Lock;
use crate::notes::Notes;
use crate::quick::ETAG;
use crate::releases::{Edition, Release};
use crate::saved::Saved;
use crate::skilledits::SkillEdits;
use crate::system::{System, UpdateSystem};
use crate::Error;

pub const NO_UPSTREAM: &str = "this copy does not say where its releases are";
const KEEP: [&str; 7] = [
    ETAG,
    "autoTried",
    "autoRetry",
    "autoResult",
    "autoWait",
    "notified",
    "installing",
];

pub struct Cfg {
    pub interval: i64,
    pub branch: String,
    pub auto: bool,
    pub beta: bool,
    pub whats_new: bool,
}

impl Cfg {
    pub fn of(state_dir: &StateDir) -> Cfg {
        let settings = Settings::of(state_dir);
        let flag = |key: &str| settings.setting(key).as_bool().unwrap_or(false);
        Cfg {
            interval: settings
                .setting("update_check_interval")
                .as_i64()
                .unwrap_or(21_600),
            branch: settings
                .setting("update_branch")
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_string(),
            auto: flag("auto_update"),
            beta: flag("update_beta"),
            whats_new: settings.setting("update_show_whats_new").as_bool() != Some(false),
        }
    }
}

pub fn cut(why: &impl Display) -> String {
    why.to_string().chars().take(240).collect()
}

pub struct Checked {
    pub info: Value,
    pub kept: bool,
}

pub struct Look<'a> {
    pub state_dir: &'a StateDir,
    pub cfg: Cfg,
    pub here: &'a Here,
    pub git: Option<&'a dyn Git>,
    pub feed: Option<&'a dyn ReleaseFeed>,
    pub edition: Edition,
    pub system: System,
}

impl<'a> Look<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        here: &'a Here,
        git: Option<&'a dyn Git>,
        feed: Option<&'a dyn ReleaseFeed>,
    ) -> Look<'a> {
        Look {
            state_dir,
            cfg: Cfg::of(state_dir),
            here,
            git,
            feed,
            edition: Edition::for_app(here.app.as_deref()),
            system: System::for_app(here.app.as_deref()),
        }
    }

    fn strings(list: &Value) -> Vec<String> {
        list.as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(String::from))
            .collect()
    }

    pub fn fetch(&self) -> Result<Value, Error> {
        let (here, upstream) = (self.here, self.here.upstream(self.git));
        if here.app.is_some() {
            let (host, repo) = upstream.ok_or(Error::NoUpstream)?;
            let feed = self.feed.ok_or(HostError::NoProgram)?;
            let found = Release::updates(
                &Release::list(feed, &host, &repo)?,
                self.edition,
                self.system,
            );
            return Ok(json!({"releases": found.iter().map(Release::to_json).collect::<Vec<_>>()}));
        }
        let git = self.git.ok_or(Error::NoGit)?;
        let (remote, branch, _) = here.track(git, &self.cfg.branch)?;
        let refs = [
            format!("+refs/heads/{branch}:refs/remotes/{remote}/{branch}"),
            "+refs/tags/v*:refs/tags/v*".to_string(),
        ];
        git.fetch_from(&here.dir, &remote, &refs)?;
        let Some(((host, repo), feed)) = upstream.zip(self.feed) else {
            return Ok(json!({}));
        };
        Ok(match Release::list(feed, &host, &repo) {
            Ok(list) => {
                let (betas, full) = Release::marks(&list);
                json!({"betas": betas, "fullReleases": full, "listUnread": null})
            }
            Err(why) => json!({"listUnread": cut(&why)}),
        })
    }

    fn between(sections: Vec<Value>, release: Option<&str>, upto: &str) -> Vec<Value> {
        sections
            .into_iter()
            .filter(|one| {
                one["version"].as_str().is_some_and(|tag| {
                    release.is_none_or(|here| Version::newer(tag, here))
                        && !Version::newer(tag, upto)
                })
            })
            .collect()
    }

    fn app_state(&self, marks: &Value) -> Value {
        let here = self.here;
        let running = here.version(None);
        let release = Version::is_release(&running).then_some(running.as_str());
        let listed: Vec<Release> = marks["releases"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Release::from_json)
            .collect();
        let betas: Vec<String> = listed
            .iter()
            .filter(|one| one.beta)
            .map(|one| one.version.clone())
            .collect();
        let offered: Vec<&Release> = listed
            .iter()
            .filter(|one| Release::wanted(&one.version, self.cfg.beta, &betas, None))
            .collect();
        let newer: Vec<&&Release> = offered
            .iter()
            .filter(|one| release.is_none_or(|here| Version::newer(&one.version, here)))
            .collect();
        let sections = Notes(&here.changelog()).sections();
        let current = sections
            .iter()
            .find(|one| one["version"] == running)
            .or(sections.first())
            .cloned();
        let place = here
            .upstream(None)
            .map(|(host, repo)| format!("{host}/{repo}"));
        json!({"app": true, "local": running, "localShort": running, "version": running, "release": release,
            "dirty": [], "current": current, "ref": place, "betas": betas, "betasOnly": !listed.is_empty() && offered.is_empty(),
            "newVersion": offered.first().map(|one| &one.version), "remote": offered.first().map(|one| &one.version),
            "behind": newer.len(), "ahead": 0, "commits": [],
            "changes": newer.iter().map(|one| Notes::of_release(&one.version, &one.date, &one.notes)).collect::<Vec<_>>(),
            "releaseUrl": newer.first().map(|one| &one.url), "error": place.is_none().then_some(NO_UPSTREAM)})
    }

    fn checkout_state(&self, git: &dyn Git, marks: &Value) -> Result<Value, Error> {
        let (here, dir) = (self.here, self.here.dir.as_path());
        let running = here.version(Some(git));
        let (betas, full) = (
            Self::strings(&marks["betas"]),
            marks["fullReleases"]
                .as_array()
                .map(|_| Self::strings(&marks["fullReleases"])),
        );
        let newer_unknown = marks["listUnread"]
            .as_str()
            .filter(|_| full.is_some() && !self.cfg.beta);
        let (_, _, upstream) = here.track(git, &self.cfg.branch)?;
        let tags = Version::newest_first(git.tags_merged(dir, &upstream)?);
        let newest = tags
            .iter()
            .find(|tag| Release::wanted(tag, self.cfg.beta, &betas, full.as_deref()));
        let remote = newest
            .map(|tag| {
                git.resolve(dir, &format!("{tag}^{{commit}}"))
                    .ok_or_else(|| Error::NoCommit(tag.clone()))
            })
            .transpose()?;
        let newer = newest.is_some_and(|tag| Version::newer(tag, &running));
        let local = git.head(dir)?;
        let dirty: Vec<String> = git
            .files(dir, Files::Tracked)?
            .into_iter()
            .filter(|path| !SkillEdits::is_session_file(path))
            .collect();
        let (mut behind, mut ahead, mut commits, mut changes) = (0, 0, Vec::new(), Vec::new());
        if let (true, Some(tag), Some(remote)) = (newer, newest, &remote) {
            behind = u64::from(git.count(dir, "HEAD", remote.as_str())?);
            ahead = u64::from(git.count(dir, remote.as_str(), "HEAD")?);
            commits = git
                .titles(dir, "HEAD", remote.as_str(), 10)?
                .into_iter()
                .map(|(sha, title)| json!({"sha": sha, "title": title}))
                .collect();
            let index = git.show(dir, tag, "CHANGELOG.md").unwrap_or_default();
            let release = Version::is_release(&running).then_some(running.as_str());
            let text = Changelog(&index).text(release, |name| {
                git.show(dir, tag, &format!("changelog/{name}.md")).ok()
            });
            changes = Self::between(Notes(&text).sections(), release, tag);
        }
        Ok(
            json!({"app": false, "local": local, "localShort": local.short(),
            "version": running, "release": Version::is_release(&running).then_some(&running), "dirty": dirty,
            "current": Notes(&here.changelog()).sections().first(), "ref": "origin", "betas": betas,
            "betasOnly": !tags.is_empty() && newest.is_none(), "newVersion": newest, "remote": remote,
            "behind": behind, "ahead": ahead, "commits": commits, "changes": changes,
            "newerUnknown": newer_unknown, "error": null}),
        )
    }

    pub fn local_state(&self, marks: &Value) -> Result<Value, Error> {
        match (&self.here.app, self.git) {
            (Some(_), _) => Ok(self.app_state(marks)),
            (None, Some(git)) => self.checkout_state(git, marks),
            (None, None) => Err(Error::NoGitCheckout),
        }
    }

    pub fn state_found(&self, found: &Value) -> Result<Value, Error> {
        if Self::has_release_list(found) {
            return self.local_state(found);
        }
        let mut kept = Saved(self.state_dir)
            .read_or_log()
            .ok_or(Error::StateUnread)?;
        kept["listUnread"] = found["listUnread"].clone();
        self.local_state(&kept)
    }

    fn found(&self) -> Result<Value, Error> {
        let found = self.fetch()?;
        let mut info = self.state_found(&found)?;
        info.as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(found.as_object().cloned().unwrap_or_default()));
        Ok(info)
    }

    pub fn check(&self, seen: bool) -> Checked {
        let previous = Saved(self.state_dir).read_or_log();
        let (mut info, failure) = match self.found() {
            Ok(info) => (info, None),
            Err(why) => (
                previous.clone().unwrap_or_else(|| json!({})),
                Some(why.to_string()),
            ),
        };
        if let Some(why) = &failure {
            info["error"] = json!(cut(why));
        }
        info["checkedAt"] = json!(clock::stamp(clock::now()));
        let Some(previous) = previous else {
            return Checked { info, kept: false };
        };
        for key in KEEP {
            if info[key].is_null() && !previous[key].is_null() {
                info[key] = previous[key].clone();
            }
        }
        if seen && info["behind"].as_u64().unwrap_or(0) > 0 {
            info["notified"] = info["newVersion"].clone();
        }
        let mut saved = info.clone();
        if !Self::has_release_list(&info) {
            if let Some(map) = saved.as_object_mut() {
                map.remove(ETAG);
                if let Some(full) = previous.get("fullReleases") {
                    map.insert("fullReleases".into(), full.clone());
                }
            }
        }
        Saved(self.state_dir).write(&saved);
        self.report(&info, &previous, failure.as_deref());
        Checked { info, kept: true }
    }

    pub fn has_release_list(info: &Value) -> bool {
        info.as_object()
            .is_some_and(|map| map.contains_key("releases") || map.contains_key("fullReleases"))
    }

    pub fn no_release(info: &Value) -> String {
        format!(
            "no release on {} yet",
            info["ref"].as_str().unwrap_or("its upstream")
        )
    }

    pub fn nothing_newer(info: &Value, known: impl Into<String>) -> String {
        info["newerUnknown"].as_str().map_or_else(
            || known.into(),
            |why| {
                format!("no newer release known: GitHub's release list could not be read ({why})")
            },
        )
    }

    fn report(&self, info: &Value, previous: &Value, failure: Option<&str>) {
        let state_dir = self.state_dir;
        if let Some(why) = failure {
            Report {
                detail: Some(why.into()),
                fix_hint: Some("It is tried again in 30 min at most. Check for updates on the dashboard tries now.".into()),
                ..Report::new("updates", "warning", &format!("Update check failed: {why}"))
            }
            .send(state_dir);
        } else if !previous["error"].is_null() && info["error"].is_null() {
            prw_errors::Record::recovered(state_dir, "updates");
        }
    }

    pub fn status(&self) -> Value {
        Self::shown(
            self.state_dir,
            &self.cfg,
            self.local_state(&Saved(self.state_dir).read()),
        )
    }

    pub fn shown(state_dir: &StateDir, cfg: &Cfg, local: Result<Value, Error>) -> Value {
        let kept = Saved(state_dir).read();
        let mut info = match local {
            Ok(info) => info,
            Err(why) => json!({"error": cut(&why)}),
        };
        info["checkedAt"] = kept["checkedAt"].clone();
        if !kept["error"].is_null() && info["error"].is_null() {
            info["error"] = kept["error"].clone();
        }
        info["checkInterval"] = json!(cfg.interval);
        info["autoUpdate"] = json!(cfg.auto);
        info["showWhatsNew"] = json!(cfg.whats_new);
        for key in ["autoResult", "autoTried", "notified"] {
            info[key] = kept[key].clone();
        }
        let wait = &kept["autoWait"];
        let shown = cfg.auto
            && info["behind"].as_u64().unwrap_or(0) > 0
            && wait["release"] == info["newVersion"];
        info["autoWait"] = if shown { wait.clone() } else { Value::Null };
        info["installing"] = if Lock::held(state_dir) {
            kept["installing"].clone()
        } else {
            Value::Null
        };
        info
    }

    fn not_now(&self, info: &Value) -> Option<String> {
        if Lock::held(self.state_dir) {
            return Some("an update is already running".into());
        }
        Cause::of(info).first().map(Cause::words)
    }

    pub fn look_now_typed(&self) -> UpdateCheckAnswer {
        let info = self.check(true).info;
        let (cfg, release) = (&self.cfg, info["newVersion"].as_str().map(String::from));
        let behind = info["behind"].as_u64().unwrap_or(0) > 0;
        let ok = info["error"].is_null();
        let mut message = if !ok {
            info["error"].as_str().unwrap_or_default().to_string()
        } else if behind {
            format!("{} is available", release.clone().unwrap_or_default())
        } else if release.is_some() || info["betasOnly"] == true {
            Self::nothing_newer(&info, "up to date")
        } else {
            Self::nothing_newer(&info, Self::no_release(&info))
        };
        let (mut later, mut install) = (None, false);
        if ok && behind && cfg.auto {
            later = self.not_now(&info);
            message += &later.as_ref().map_or("; installing it now".into(), |why| {
                format!("; not installed now: {why}")
            });
            install = later.is_none();
        }
        UpdateCheckAnswer {
            ok,
            message,
            extra: BTreeMap::from([
                ("install".into(), json!(install)),
                ("notNow".into(), json!(later)),
                ("update".into(), self.status()),
            ]),
        }
    }

    #[cfg(test)]
    pub fn look_now(&self) -> Value {
        serde_json::to_value(self.look_now_typed()).unwrap_or(Value::Null)
    }
}

#[cfg(test)]
#[path = "tests/look.rs"]
mod tests;
