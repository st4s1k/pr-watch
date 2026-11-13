//! A look for a new release: what is known here (`local_state`), the full look that fetches (`check`: the saved state,
//! and the Errors panel when it fails), and what the page reads (`status`). An update is offered only for a release
//! newer than the one this copy runs, and installs exactly that release, never a branch head.

use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::here::{self, Here};
use prw_core::statedir::StateDir;
use prw_core::{clock, version};
use prw_errors::Report;
use serde_json::{json, Value};

use crate::releases::{self, Release};
use crate::{lock, notes, saved};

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

pub fn cfg(state_dir: &StateDir) -> Cfg {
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

fn strings(list: &Value) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one.as_str().map(String::from))
        .collect()
}

/// The network part of a look, what to keep of it: the app's releases, or a checkout's marks of its tags (nothing when
/// the list cannot be read now: the last look's marks stay).
pub fn fetch(here: &Here, git: Option<&Git>, cfg: &Cfg) -> Result<Value, String> {
    let upstream = here.upstream(git);
    if here.app.is_some() {
        let (host, repo) = upstream.ok_or(NO_UPSTREAM)?;
        let found = releases::updates(&releases::list(&host, &repo)?);
        return Ok(json!({"releases": found.iter().map(Release::to_json).collect::<Vec<_>>()}));
    }
    let git = git.ok_or("git is not installed")?;
    // the branch and the release tags; a release tag moved upstream moves here too
    let (remote, branch, _) = here.track(git, &cfg.branch)?;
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
    )
    .map_err(here::said)?;
    let marks = upstream
        .and_then(|(host, repo)| releases::list(&host, &repo).ok())
        .map(|list| releases::marks(&list));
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
                release.is_none_or(|here| version::newer(tag, here)) && !version::newer(tag, upto)
            })
        })
        .collect()
}

fn app_state(here: &Here, cfg: &Cfg, marks: &Value) -> Value {
    let running = here.version(None);
    let release = version::is_release(&running).then_some(running.as_str());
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
        .filter(|one| releases::wanted(&one.version, cfg.beta, &betas, None))
        .collect();
    let newer: Vec<&&Release> = offered
        .iter()
        .filter(|one| release.is_none_or(|here| version::newer(&one.version, here)))
        .collect();
    let sections = notes::sections(&here.changelog());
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
        "changes": newer.iter().map(|one| notes::of_release(&one.version, &one.date, &one.notes)).collect::<Vec<_>>(),
        "releaseUrl": newer.first().map(|one| &one.url), "error": place.is_none().then_some(NO_UPSTREAM)})
}

fn checkout_state(here: &Here, git: &Git, cfg: &Cfg, marks: &Value) -> Result<Value, String> {
    let run = |args: &[&str]| git.run(&here.dir, args).map_err(here::said);
    let running = here.version(Some(git));
    let (betas, full) = (
        strings(&marks["betas"]),
        marks["fullReleases"]
            .as_array()
            .map(|_| strings(&marks["fullReleases"])),
    );
    // the releases in the history of the branch it updates from
    let (_, _, upstream) = here.track(git, &cfg.branch)?;
    let tags = version::newest_first(
        run(&["tag", "--list", "v*", "--merged", &upstream])?
            .lines()
            .map(String::from),
    );
    let newest = tags
        .iter()
        .find(|tag| releases::wanted(tag, cfg.beta, &betas, full.as_deref()));
    let remote = newest
        .map(|tag| run(&["rev-parse", &format!("{tag}^{{commit}}")]))
        .transpose()?;
    let newer = newest.is_some_and(|tag| version::newer(tag, &running));
    let local = run(&["rev-parse", "HEAD"])?;
    let dirty: Vec<String> = git
        .read(
            &here.dir,
            &["status", "--porcelain", "--untracked-files=no"],
            &[],
        )
        .map_err(here::said)?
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
        let text = run(&["show", &format!("{tag}:CHANGELOG.md")]).unwrap_or_default();
        changes = between(
            notes::sections(&text),
            version::is_release(&running).then_some(running.as_str()),
            tag,
        );
    }
    Ok(
        json!({"app": false, "local": local, "localShort": local.chars().take(7).collect::<String>(),
        "version": running, "release": version::is_release(&running).then_some(&running), "dirty": dirty,
        "current": notes::sections(&here.changelog()).first(), "ref": "origin", "betas": betas,
        "betasOnly": !tags.is_empty() && newest.is_none(), "newVersion": newest, "remote": remote,
        "behind": behind, "ahead": ahead, "commits": commits, "changes": changes, "error": null}),
    )
}

/// Everything that needs no network: the version here and the newest release an update may take, by the marks of
/// this look (`found`) or the last one's.
pub fn local_state(
    state_dir: &StateDir,
    here: &Here,
    git: Option<&Git>,
    cfg: &Cfg,
    found: Option<&Value>,
) -> Result<Value, String> {
    let kept = saved::read(state_dir);
    let marks = found.unwrap_or(&kept);
    match (&here.app, git) {
        (Some(_), _) => Ok(app_state(here, cfg, marks)),
        (None, Some(git)) => checkout_state(here, git, cfg, marks),
        (None, None) => Err("git is not installed: a checkout updates through it".into()),
    }
}

/// The full look: fetches, saves the result and returns it. `seen`: the person asked (Check for updates) and saw the
/// answer, so a new release found now needs no notification.
pub fn check(state_dir: &StateDir, seen: bool) -> Value {
    let cfg = cfg(state_dir);
    let previous = saved::read(state_dir);
    let here = match Here::find() {
        Ok(here) => here,
        // Not the app or a checkout: only said, never saved as the shared status the page shows.
        Err(why) => return json!({"error": why.chars().take(240).collect::<String>()}),
    };
    let outcome: Result<Value, String> = (|| {
        let git = here.git().ok();
        let found = fetch(&here, git.as_ref(), &cfg)?;
        let mut info = local_state(state_dir, &here, git.as_ref(), &cfg, Some(&found))?;
        info.as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(found.as_object().cloned().unwrap_or_default()));
        Ok(info)
    })();
    let (mut info, failure) = match outcome {
        Ok(info) => (info, None),
        Err(why) => (previous.clone(), Some(why)),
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
    saved::write(state_dir, &info);
    report(state_dir, &info, &previous, failure.as_deref());
    info
}

/// A look in the Errors panel: a failed one, tried again in 30 min at most, marked recovered once a look works.
fn report(state_dir: &StateDir, info: &Value, previous: &Value, failure: Option<&str>) {
    if let Some(why) = failure {
        prw_errors::report(
            state_dir,
            &Report {
                detail: Some(why.into()),
                fix_hint: Some("It is tried again in 30 min at most. Check for updates on the dashboard tries now.".into()),
                ..Report::new("updates", "warning", &format!("Update check failed: {why}"))
            },
        );
    } else if !previous["error"].is_null() && info["error"].is_null() {
        prw_errors::recovered(state_dir, "updates");
    }
}

/// What the page reads: the saved look, what is known here now, and the jobs a wait names as they are now. None when
/// this copy is neither the app nor a checkout.
pub fn status(state_dir: &StateDir) -> Value {
    let (kept, cfg) = (saved::read(state_dir), cfg(state_dir));
    let local = Here::find()
        .and_then(|here| local_state(state_dir, &here, here.git().ok().as_ref(), &cfg, None));
    let mut info = match local {
        Ok(info) => info,
        Err(why) => json!({"error": why.chars().take(240).collect::<String>()}),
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
    info["installing"] = if lock::held(state_dir) {
        kept["installing"].clone()
    } else {
        Value::Null
    };
    info
}

/// The state folder's saved look, as Health reads it.
pub struct Saved<'a>(pub &'a StateDir);

impl Saved<'_> {
    /// What Health says of the last look: only a look that was made and failed is a warning; a copy that is neither the
    /// app nor a checkout made none.
    pub fn failure(&self) -> Option<String> {
        let status = status(self.0);
        status["error"]
            .as_str()
            .filter(|_| status["checkedAt"].is_string())
            .map(|why| format!("the last look failed: {why}"))
    }
}

/// Why a release that Check for updates found (auto-update on) cannot install at once, or None.
fn not_now(state_dir: &StateDir, info: &Value) -> Option<String> {
    if lock::held(state_dir) {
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
pub fn look_now(state_dir: &StateDir) -> Value {
    let info = check(state_dir, true);
    let (cfg, release) = (
        cfg(state_dir),
        info["newVersion"].as_str().map(String::from),
    );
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
        later = not_now(state_dir, &info);
        message += &later.as_ref().map_or("; installing it now".into(), |why| {
            format!("; not installed now: {why}")
        });
        install = later.is_none();
    }
    json!({"ok": ok, "message": message, "install": install, "notNow": later, "update": status(state_dir)})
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    #[test]
    fn a_look_refused_here_leaves_the_saved_status_as_it_was() {
        let state = StateDir::new(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../target")
                .join(format!("look-refused-{}", std::process::id())),
        );
        let _ = fs::remove_dir_all(&state);
        fs::create_dir_all(&state).unwrap();
        let before = json!({"checkedAt": "2026-11-01T12:00:00Z", "newVersion": "v1.0.0"});
        saved::write(&state, &before);
        std::env::set_var("PRW_RELEASE_DIR", "/prw-no-such-release-folder");
        let said = look_now(&state);
        let after = saved::read(&state);
        let _ = fs::remove_dir_all(&state);
        assert_eq!(said["ok"], false);
        assert!(said["message"]
            .as_str()
            .unwrap()
            .contains("neither the app"));
        assert_eq!(after, before);
    }
}
