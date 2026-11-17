//! A look for a new release: what is known here (`local_state`), the full look that fetches (`check`: the saved state,
//! and the Errors panel when it fails), and what the page reads (`status`). An update is offered only for a release
//! newer than the one this copy runs, and installs exactly that release, never a branch head.

use prw_core::changelog::Changelog;
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::here::Here;
use prw_core::statedir::StateDir;
use prw_core::version::Version;
use prw_errors::Report;
use serde_json::{json, Value};

use crate::lock::Lock;
use crate::notes::Notes;
use crate::releases::Release;
use crate::saved::Saved;
use crate::Error;

pub const NO_UPSTREAM: &str = "this copy does not say where its releases are";
/// The saved keys a look keeps: each release is tried and told once, and a look while an update installs keeps its mark.
const KEEP: [&str; 6] = [
    "autoTried",
    "autoRetry",
    "autoResult",
    "autoWait",
    "notified",
    "installing",
];

pub struct Cfg {
    pub interval: i64,
    /// `update_branch`: the branch a checkout updates from; empty, the one it tracks.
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

/// A look for a new release in one state folder: its settings, and the look's steps.
pub struct Look<'a> {
    pub state_dir: &'a StateDir,
    pub cfg: Cfg,
}

impl<'a> Look<'a> {
    pub fn of(state_dir: &'a StateDir) -> Look<'a> {
        Look {
            state_dir,
            cfg: Cfg::of(state_dir),
        }
    }

    fn strings(list: &Value) -> Vec<String> {
        list.as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(String::from))
            .collect()
    }

    /// The network part of a look, what to keep of it: the app's releases, or a checkout's marks of its tags (nothing when
    /// the list cannot be read now: the last look's marks stay).
    pub fn fetch(&self, here: &Here, git: Option<&Git>) -> Result<Value, Error> {
        let upstream = here.upstream(git);
        if here.app.is_some() {
            let (host, repo) = upstream.ok_or(Error::NoUpstream)?;
            let found = Release::updates(&Release::list(&host, &repo)?);
            return Ok(json!({"releases": found.iter().map(Release::to_json).collect::<Vec<_>>()}));
        }
        let git = git.ok_or(Error::NoGit)?;
        // the branch and the release tags; a release tag moved upstream moves here too
        let (remote, branch, _) = here.track(git, &self.cfg.branch)?;
        let branch_ref = format!("+refs/heads/{branch}:refs/remotes/{remote}/{branch}");
        git.run(
            &here.dir,
            &[
                "fetch",
                "--quiet",
                "--no-tags",
                &remote,
                &branch_ref,
                "+refs/tags/v*:refs/tags/v*",
            ],
        )?;
        let marks = upstream
            .and_then(|(host, repo)| Release::list(&host, &repo).ok())
            .map(|list| Release::marks(&list));
        Ok(marks.map_or_else(
            || json!({}),
            |(betas, full)| json!({"betas": betas, "fullReleases": full}),
        ))
    }

    /// The sections of a changelog between `release` (not included) and `upto` (included).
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

    fn app_state(&self, here: &Here, marks: &Value) -> Value {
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

    fn checkout_state(&self, here: &Here, git: &Git, marks: &Value) -> Result<Value, Error> {
        let run = |args: &[&str]| git.run(&here.dir, args);
        let running = here.version(Some(git));
        let (betas, full) = (
            Self::strings(&marks["betas"]),
            marks["fullReleases"]
                .as_array()
                .map(|_| Self::strings(&marks["fullReleases"])),
        );
        // the releases in the history of the branch it updates from
        let (_, _, upstream) = here.track(git, &self.cfg.branch)?;
        let tags = Version::newest_first(
            run(&["tag", "--list", "v*", "--merged", &upstream])?
                .lines()
                .map(String::from),
        );
        let newest = tags
            .iter()
            .find(|tag| Release::wanted(tag, self.cfg.beta, &betas, full.as_deref()));
        let remote = newest
            .map(|tag| run(&["rev-parse", &format!("{tag}^{{commit}}")]))
            .transpose()?;
        let newer = newest.is_some_and(|tag| Version::newer(tag, &running));
        let local = run(&["rev-parse", "HEAD"])?;
        let dirty: Vec<String> = git
            .read(
                &here.dir,
                &["status", "--porcelain", "--untracked-files=no"],
                &[],
            )?
            .1
            .lines()
            .filter_map(|line| line.get(3..).map(String::from))
            .filter(|path| !path.starts_with("skills/"))
            .collect();
        let (mut behind, mut ahead, mut commits, mut changes) = (0, 0, Vec::new(), Vec::new());
        if let (true, Some(tag), Some(remote)) = (newer, newest, &remote) {
            let count = |range: String| {
                run(&["rev-list", "--count", &range]).map(|n| n.parse::<u64>().unwrap_or(0))
            };
            behind = count(format!("HEAD..{remote}"))?;
            ahead = count(format!("{remote}..HEAD"))?;
            let listed = run(&[
                "log",
                "--max-count=10",
                "--format=%h%x09%s",
                &format!("HEAD..{remote}"),
            ])?;
            commits = listed
                .lines()
                .filter_map(|line| line.split_once('\t'))
                .map(|(sha, title)| json!({"sha": sha, "title": title}))
                .collect();
            let index = run(&["show", &format!("{tag}:CHANGELOG.md")]).unwrap_or_default();
            let release = Version::is_release(&running).then_some(running.as_str());
            // A tag from before the split holds every section in its CHANGELOG.md; later ones, a file per release in
            // changelog/, read at that tag back to the running release.
            let text = Changelog(&index).text(release, |name| {
                run(&["show", &format!("{tag}:changelog/{name}.md")]).ok()
            });
            changes = Self::between(Notes(&text).sections(), release, tag);
        }
        Ok(
            json!({"app": false, "local": local, "localShort": local.chars().take(7).collect::<String>(),
            "version": running, "release": Version::is_release(&running).then_some(&running), "dirty": dirty,
            "current": Notes(&here.changelog()).sections().first(), "ref": "origin", "betas": betas,
            "betasOnly": !tags.is_empty() && newest.is_none(), "newVersion": newest, "remote": remote,
            "behind": behind, "ahead": ahead, "commits": commits, "changes": changes, "error": null}),
        )
    }

    /// Everything that needs no network: the version here and the newest release an update may take, by the marks of
    /// this look (`found`) or the last one's.
    pub fn local_state(
        &self,
        here: &Here,
        git: Option<&Git>,
        found: Option<&Value>,
    ) -> Result<Value, Error> {
        let kept = Saved(self.state_dir).read();
        let marks = found.unwrap_or(&kept);
        match (&here.app, git) {
            (Some(_), _) => Ok(self.app_state(here, marks)),
            (None, Some(git)) => self.checkout_state(here, git, marks),
            (None, None) => Err(Error::NoGitCheckout),
        }
    }

    /// The full look: fetches, saves the result and returns it. `seen`: the person asked (Check for updates) and saw the
    /// answer, so a new release found now needs no notification.
    pub fn check(&self, seen: bool) -> Value {
        let previous = Saved(self.state_dir).read();
        let here = match Here::find() {
            Ok(here) => here,
            // Not the app or a checkout: only said, never saved as the shared status the page shows.
            Err(why) => {
                return json!({"error": why.to_string().chars().take(240).collect::<String>()})
            }
        };
        let outcome: Result<Value, Error> = (|| {
            let git = here.git().ok();
            let found = self.fetch(&here, git.as_ref())?;
            let mut info = self.local_state(&here, git.as_ref(), Some(&found))?;
            info.as_object_mut()
                .into_iter()
                .for_each(|map| map.extend(found.as_object().cloned().unwrap_or_default()));
            Ok(info)
        })();
        let (mut info, failure) = match outcome {
            Ok(info) => (info, None),
            Err(why) => (previous.clone(), Some(why.to_string())),
        };
        if let Some(why) = &failure {
            info["error"] = json!(why.chars().take(240).collect::<String>());
        }
        info["checkedAt"] = json!(clock::stamp(clock::now()));
        for key in KEEP {
            if info[key].is_null() && !previous[key].is_null() {
                info[key] = previous[key].clone();
            }
        }
        if seen && info["behind"].as_u64().unwrap_or(0) > 0 {
            info["notified"] = info["newVersion"].clone();
        }
        Saved(self.state_dir).write(&info);
        self.report(&info, &previous, failure.as_deref());
        info
    }

    /// A look in the Errors panel: a failed one, tried again in 30 min at most, marked recovered once a look works.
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

    /// What the page reads: the saved look, what is known here now, and the jobs a wait names as they are now. None when
    /// this copy is neither the app nor a checkout.
    pub fn status(&self) -> Value {
        let (kept, cfg, state_dir) = (Saved(self.state_dir).read(), &self.cfg, self.state_dir);
        let local = Here::find()
            .map_err(Error::from)
            .and_then(|here| self.local_state(&here, here.git().ok().as_ref(), None));
        let mut info = match local {
            Ok(info) => info,
            Err(why) => json!({"error": why.to_string().chars().take(240).collect::<String>()}),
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

    /// What Health says of the last look: only a look that was made and failed is a warning; a copy that is neither the
    /// app nor a checkout made none.
    pub fn failure(&self) -> Option<String> {
        let status = self.status();
        status["error"]
            .as_str()
            .filter(|_| status["checkedAt"].is_string())
            .map(|why| format!("the last look failed: {why}"))
    }

    /// Why a release that Check for updates found (auto-update on) cannot install at once, or None.
    fn not_now(&self, info: &Value) -> Option<String> {
        if Lock::held(self.state_dir) {
            return Some("an update is already running".into());
        }
        if info["dirty"]
            .as_array()
            .is_some_and(|list| !list.is_empty())
        {
            return Some("this copy has local changes".into());
        }
        (info["ahead"].as_u64().unwrap_or(0) > 0).then(|| {
            format!(
                "this copy and {} have diverged",
                info["newVersion"].as_str().unwrap_or("the release")
            )
        })
    }

    /// POST /api/update/check: a look now, and with auto-update on and a newer release whether the page installs it at
    /// once (`install`) or why not now (`notNow`). `broken`: a config.json that does not read.
    pub fn look_now(&self) -> Value {
        let info = self.check(true);
        let (cfg, release) = (&self.cfg, info["newVersion"].as_str().map(String::from));
        let behind = info["behind"].as_u64().unwrap_or(0) > 0;
        let ok = info["error"].is_null();
        let mut message = if !ok {
            info["error"].as_str().unwrap_or_default().to_string()
        } else if behind {
            format!("{} is available", release.clone().unwrap_or_default())
        } else if release.is_some() || info["betasOnly"] == true {
            "up to date".into()
        } else {
            format!(
                "no release on {} yet",
                info["ref"].as_str().unwrap_or("its upstream")
            )
        };
        let (mut later, mut install) = (None, false);
        if ok && behind && cfg.auto {
            later = self.not_now(&info);
            message += &later.as_ref().map_or("; installing it now".into(), |why| {
                format!("; not installed now: {why}")
            });
            install = later.is_none();
        }
        json!({"ok": ok, "message": message, "install": install, "notNow": later, "update": self.status()})
    }

    /// Where this copy's docs are read: `https://<host>/<owner>/<repo>/blob/main/docs`, from the app's own `UPSTREAM` or the
    /// checkout's remote; empty when this copy is on no GitHub, so a page links to no docs rather than to a dead address.
    pub fn docs_base() -> String {
        let git = Git::find().ok();
        Here::find()
            .ok()
            .and_then(|here| here.upstream(git.as_ref()))
            .map_or_else(String::new, |(host, repo)| {
                format!("https://{host}/{repo}/blob/main/docs")
            })
    }
}

#[cfg(test)]
#[path = "tests/look.rs"]
mod tests;
