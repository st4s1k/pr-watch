//! Update: install the newest release on one safe path, for the Update button, Check for updates and the automatic
//! update. The app swaps its archive in (appswap.rs); a git checkout fast-forwards to the release's tag, never
//! further and never anything but a fast-forward: local changes to tracked files, or local commits that are not in
//! the release, make it refuse with the reason. Either then merges the installed skills with the release's.
//! `DRY_RUN=1`: apply changes nothing and says what it would do.
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use prw_core::here::{self, Here};
use prw_core::power::Power;
use prw_core::statedir::StateDir;
use prw_core::{clock, log};
use prw_errors::Report;
use serde_json::{json, Value};

use crate::appswap::{self, Refusal};
use crate::releases::Release;
use crate::{lock, look, saved, skilledits};

/// An update swaps the code only between two checks: it waits this long for a running check.
const SWAP_WAIT: Duration = Duration::from_secs(300);

/// What to do about an app update that failed, by the step that failed (the Errors panel's fix hint).
fn hint(step: &str) -> &'static str {
    match step {
        "download" => "Nothing was changed. Check the network and the gh login, then press Update again; an automatic update tries again in 30 min.",
        "check" => "Nothing was changed. The release's build may still be replacing its files: press Update again later; an automatic update tries again in 30 min. If it stays, say so on the release page.",
        "copy" => "Nothing was changed. Check the free disk space and that you can change the folder of the app, then press Update again.",
        _ => "Nothing was changed: this app is as it was. Check that you can change the app's folder, then press Update again.",
    }
}

/// True once no check runs (at most `SWAP_WAIT` of waiting): the swap never happens under a running check.
#[allow(clippy::disallowed_methods)] // stray until app-root
pub fn between_checks(state_dir: &StateDir) -> bool {
    let began = Instant::now();
    let power = Power::of(state_dir);
    while power.checking(clock::now()) {
        if began.elapsed() >= SWAP_WAIT {
            return false;
        }
        sleep(Duration::from_secs(1));
    }
    true
}

fn failed(message: impl Into<String>) -> Value {
    json!({"ok": false, "message": message.into()})
}

/// Installs the newest release. Returns `{ok, message, steps, from, to, updated}`, and `retry` with a failure that may
/// pass by itself (a fetch, a download). `how` starts the actions.log line ("update", or "auto-update").
pub fn apply(state_dir: &StateDir, how: &str) -> Value {
    let dry = std::env::var("DRY_RUN").is_ok_and(|on| on == "1");
    let Some(_lock) = lock::take(state_dir) else {
        return json!({"ok": false, "retry": true, "busy": true, "message": "an update is already running"});
    };
    if !dry {
        saved::forget(state_dir, "installing");
        appswap::sweep(state_dir);
    }
    let here = match Here::find() {
        Ok(here) => here,
        Err(why) => return failed(why.to_string()),
    };
    let git = here.git().ok();
    let found = match look::fetch(&here, git.as_ref(), &look::cfg(state_dir)) {
        Ok(found) => found,
        Err(why) => {
            return json!({"ok": false, "retry": true, "message": format!("could not fetch the update: {why}")})
        }
    };
    let info = match look::local_state(
        state_dir,
        &here,
        git.as_ref(),
        &look::cfg(state_dir),
        Some(&found),
    ) {
        Ok(info) => info,
        Err(why) => return failed(why.to_string()),
    };
    if let Some(error) = info["error"].as_str() {
        return failed(error);
    }
    if !dry {
        saved::remember(state_dir, found.clone());
    }
    let (version, local) = (
        info["version"].as_str().unwrap_or("unknown"),
        info["local"].clone(),
    );
    let Some(release) = info["newVersion"].as_str() else {
        let none = if info["betasOnly"] == true {
            format!("already up to date at {version}: newer versions are betas")
        } else {
            format!(
                "no release on {} yet",
                info["ref"].as_str().unwrap_or("its upstream")
            )
        };
        return json!({"ok": true, "message": none, "steps": [], "old": local, "new": local, "updated": false});
    };
    let dirty: Vec<&str> = info["dirty"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !dirty.is_empty() {
        let shown = dirty.iter().take(5).copied().collect::<Vec<_>>().join(", ");
        return failed(format!("not updated: local changes to tracked files ({shown}{}). Commit or revert them, then update.",
            if dirty.len() > 5 { " …" } else { "" }));
    }
    let (behind, ahead) = (
        info["behind"].as_u64().unwrap_or(0),
        info["ahead"].as_u64().unwrap_or(0),
    );
    if ahead > 0 && behind > 0 {
        return failed(format!("not updated: this copy and {release} have diverged ({ahead} local commit(s) not in {release}). \
            Only a fast-forward is safe; rebase or reset the local commits first."));
    }
    if behind == 0 {
        let newest = if version == release {
            String::new()
        } else {
            format!(" (the newest release is {release})")
        };
        return json!({"ok": true, "message": format!("already up to date at {version}{newest}"), "steps": [],
            "old": local, "new": local, "updated": false});
    }
    if dry {
        return json!({"ok": true, "message": format!("dry run: would install {version} -> {release} ({behind} release(s))"),
            "steps": [], "old": local, "new": local, "updated": false});
    }
    let done = match &here.app {
        Some(_) => install_app(state_dir, &here, &found, &info, how),
        None => fast_forward(state_dir, &here, &info, how),
    };
    saved::forget(state_dir, "installing");
    done
}

fn install_app(state_dir: &StateDir, here: &Here, found: &Value, info: &Value, how: &str) -> Value {
    let (release, from) = (
        info["newVersion"].as_str().unwrap_or_default(),
        info["version"].as_str().unwrap_or_default(),
    );
    let Some(entry) = found["releases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Release::from_json)
        .find(|one| one.version == release)
    else {
        return failed(format!(
            "not updated: {release} is no longer listed with its archive"
        ));
    };
    let place = here.upstream(None).unwrap_or_default();
    let refused = |Refusal { step, why }: Refusal| {
        let mut report = Report::new(
            "updates",
            if step == "download" {
                "warning"
            } else {
                "error"
            },
            &format!("Update to {release} not installed: {why}"),
        );
        report.detail = Some(format!("{step}: {why}"));
        report.fix_hint = Some(hint(step).into());
        report.link = Some(entry.url.clone()).filter(|url| !url.is_empty());
        report.quiet = how == "auto-update";
        prw_errors::report(state_dir, &report);
        json!({"ok": false, "retry": true, "message": format!("not updated: {why}")})
    };
    let old = match appswap::install(state_dir, here, (&place.0, &place.1), &entry) {
        Ok(old) => old,
        Err(refusal) => return refused(refusal),
    };
    let inside = here
        .dir
        .strip_prefix(here.app.as_deref().unwrap_or(&here.dir))
        .unwrap_or(&here.dir);
    let new_dir = here
        .app
        .as_deref()
        .map_or(here.dir.clone(), |app| app.join(inside));
    let mut steps = vec![
        "downloaded, SHA-256 and signature checked".to_string(),
        format!(
            "{} swapped",
            here.app
                .as_deref()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        ),
    ];
    steps.push(merge_skills(state_dir, &new_dir, release));
    let _ = std::fs::remove_dir_all(old);
    finished(how, "app", (from, release), steps)
}

fn fast_forward(state_dir: &StateDir, here: &Here, info: &Value, how: &str) -> Value {
    let (release, from) = (
        info["newVersion"].as_str().unwrap_or_default(),
        info["version"].as_str().unwrap_or_default(),
    );
    let remote = info["remote"].as_str().unwrap_or_default();
    let Ok(git) = here.git() else {
        return failed("not updated: git is not installed");
    };
    if !between_checks(state_dir) {
        return json!({"ok": false, "retry": true, "message": "not updated: a PR check still ran after 5 min; nothing was changed"});
    }
    saved::remember(
        state_dir,
        json!({"installing": {"version": release, "app": false, "at": clock::stamp(clock::now())}}),
    );
    let local = info["local"].as_str().unwrap_or_default();
    let mut steps = match skilledits::keep(state_dir, &git, &here.dir, (local, remote)) {
        Ok(steps) => steps,
        Err(why) => {
            return failed(format!(
                "not updated: your edits to the skills could not be kept ({why})"
            ))
        }
    };
    if let Err(failed_git) = git.run(&here.dir, &["merge", "--ff-only", "--quiet", remote]) {
        return failed(format!(
            "not updated: {}",
            here::said(failed_git).chars().take(240).collect::<String>()
        ));
    }
    steps.push(format!("fast-forwarded to {release}"));
    steps.push(merge_skills(state_dir, &here.dir, release));
    finished(how, "checkout", (from, release), steps)
}

/// `prw update skills`: the update's skills step on its own, against the release this copy came with. For a merge an
/// update skipped or did not know to do; the same step, so it counts and says the same.
pub fn merge_installed(state_dir: &StateDir) -> Value {
    let release = match prw_install::release::folder() {
        Ok(dir) => dir,
        Err(why) => return failed(format!("skills: not merged ({why})")),
    };
    let step = merge_skills(state_dir, &release, &Here::running_version());
    log::action(&format!("update skills: {step}"));
    json!({"ok": !step.starts_with("skills: not"), "message": step, "steps": [step]})
}

/// The installed skills merged with the release's, one step line; a clash goes to Errors, once per file and release.
fn merge_skills(state_dir: &StateDir, release_dir: &Path, release: &str) -> String {
    let removed = match prw_install::skills::retire_installed(state_dir) {
        Ok(count) => count,
        Err(why) => return format!("skills: not merged ({why})"),
    };
    match prw_install::merge::update(state_dir, release_dir) {
        Err(why) => format!("skills: not merged ({why})"),
        Ok(done) => {
            let installed = match prw_install::skills::install_new(state_dir, release_dir) {
                Ok(count) => count,
                Err(why) => return format!("skills: not installed ({why})"),
            };
            for clash in &done.clashes {
                let mut report = Report::new(
                    "skills",
                    "warning",
                    &format!(
                        "Skill {}: your edits and {release}'s clash in {}",
                        clash.skill, clash.file
                    ),
                );
                report.detail = Some(format!("Yours stays active. The release's text is next to it as {}.new; delete that file when you are done with it.", clash.file));
                prw_errors::report(state_dir, &report);
            }
            let kept = if done.kept.is_empty() {
                String::new()
            } else {
                format!(" ({} has no base, not merged)", done.kept.join(", "))
            };
            format!(
                "skills: {} merged, {} installed, {} removed, {} kept as yours{kept}",
                done.merged,
                installed,
                removed,
                done.clashes.len() + done.kept.len()
            )
        }
    }
}

fn finished(how: &str, what: &str, (from, to): (&str, &str), steps: Vec<String>) -> Value {
    log::action(&format!(
        "{how} {from} -> {to} ({what}): {}",
        steps.join("; ")
    ));
    json!({"ok": true, "message": format!("updated {from} -> {to}"), "steps": steps, "from": from, "to": to, "updated": true})
}
