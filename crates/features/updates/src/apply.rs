//! Update: install the newest release on one safe path, for the Update button, Check for updates and the automatic
//! update. The app swaps its archive in (appswap.rs); a git checkout fast-forwards to the release's tag, never
//! further and never anything but a fast-forward: local changes to tracked files, or local commits that are not in
//! the release, make it refuse with the reason. Either then merges the installed skills with the release's.
//! `DRY_RUN=1`: apply changes nothing and says what it would do.
use std::path::Path;

use prw_core::here::{self, Here};
use prw_core::statedir::StateDir;
use prw_core::{clock, log};
use prw_errors::Report;
use serde_json::{json, Value};

use crate::appswap::{AppSwap, Refusal};
use crate::between::Between;
use crate::how::How;
use crate::lock::Lock;
use crate::look::Look;
use crate::releases::Release;
use crate::saved::Saved;
use crate::skilledits::SkillEdits;

/// One update of the state folder's copy: `how` starts the actions.log line ("update", or "auto-update").
pub struct Apply<'a> {
    pub state_dir: &'a StateDir,
    pub how: How,
}

impl<'a> Apply<'a> {
    pub fn new(state_dir: &'a StateDir, how: How) -> Apply<'a> {
        Apply { state_dir, how }
    }

    fn failed(message: impl Into<String>) -> Value {
        json!({"ok": false, "message": message.into()})
    }

    /// Installs the newest release. Returns `{ok, message, steps, from, to, updated}`, and `retry` with a failure that may
    /// pass by itself (a fetch, a download). `how` starts the actions.log line ("update", or "auto-update").
    pub fn run(&self) -> Value {
        let state_dir = self.state_dir;
        let dry = std::env::var("DRY_RUN").is_ok_and(|on| on == "1");
        let Some(_lock) = Lock::take(state_dir) else {
            return json!({"ok": false, "retry": true, "busy": true, "message": "an update is already running"});
        };
        if !dry {
            Saved(state_dir).forget("installing");
            AppSwap::sweep(state_dir);
        }
        let here = match Here::find() {
            Ok(here) => here,
            Err(why) => return Self::failed(why.to_string()),
        };
        let git = here.git().ok();
        let look = Look::of(state_dir);
        let found = match look.fetch(&here, git.as_ref()) {
            Ok(found) => found,
            Err(why) => {
                return json!({"ok": false, "retry": true, "message": format!("could not fetch the update: {why}")})
            }
        };
        let info = match look.local_state(&here, git.as_ref(), Some(&found)) {
            Ok(info) => info,
            Err(why) => return Self::failed(why.to_string()),
        };
        if let Some(error) = info["error"].as_str() {
            return Self::failed(error);
        }
        if !dry {
            Saved(state_dir).remember(found.clone());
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
            return Self::failed(format!("not updated: local changes to tracked files ({shown}{}). Commit or revert them, then update.",
                if dirty.len() > 5 { " …" } else { "" }));
        }
        let (behind, ahead) = (
            info["behind"].as_u64().unwrap_or(0),
            info["ahead"].as_u64().unwrap_or(0),
        );
        if ahead > 0 && behind > 0 {
            return Self::failed(format!("not updated: this copy and {release} have diverged ({ahead} local commit(s) not in {release}). \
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
            Some(_) => self.install_app(&here, &found, &info),
            None => self.fast_forward(&here, &info),
        };
        Saved(state_dir).forget("installing");
        done
    }

    fn install_app(&self, here: &Here, found: &Value, info: &Value) -> Value {
        let (state_dir, how) = (self.state_dir, self.how);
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
            return Self::failed(format!(
                "not updated: {release} is no longer listed with its archive"
            ));
        };
        let refused = |refusal: Refusal| {
            let Refusal { step, why } = &refusal;
            let mut report = Report::new(
                "updates",
                if *step == "download" {
                    "warning"
                } else {
                    "error"
                },
                &format!("Update to {release} not installed: {why}"),
            );
            report.detail = Some(format!("{step}: {why}"));
            report.fix_hint = Some(refusal.hint().into());
            report.link = Some(entry.url.clone()).filter(|url| !url.is_empty());
            report.quiet = how.quiet();
            prw_errors::report(state_dir, &report);
            json!({"ok": false, "retry": true, "message": format!("not updated: {why}")})
        };
        let old = match AppSwap::new(state_dir, here).install(&entry) {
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
        steps.push(self.merge_skills(&new_dir, release));
        let _ = std::fs::remove_dir_all(old);
        self.finished("app", from, release, steps)
    }

    fn fast_forward(&self, here: &Here, info: &Value) -> Value {
        let state_dir = self.state_dir;
        let (release, from) = (
            info["newVersion"].as_str().unwrap_or_default(),
            info["version"].as_str().unwrap_or_default(),
        );
        let remote = info["remote"].as_str().unwrap_or_default();
        let Ok(git) = here.git() else {
            return Self::failed("not updated: git is not installed");
        };
        if !(Between { state_dir }).wait() {
            return json!({"ok": false, "retry": true, "message": "not updated: a PR check still ran after 5 min; nothing was changed"});
        }
        Saved(state_dir).remember(
            json!({"installing": {"version": release, "app": false, "at": clock::stamp(clock::now())}}),
        );
        let local = info["local"].as_str().unwrap_or_default();
        let edits = SkillEdits {
            state_dir,
            git: &git,
            dir: &here.dir,
        };
        let mut steps = match edits.keep(local, remote) {
            Ok(steps) => steps,
            Err(why) => {
                return Self::failed(format!(
                    "not updated: your edits to the skills could not be kept ({why})"
                ))
            }
        };
        if let Err(failed_git) = git.run(&here.dir, &["merge", "--ff-only", "--quiet", remote]) {
            return Self::failed(format!(
                "not updated: {}",
                here::said(failed_git).chars().take(240).collect::<String>()
            ));
        }
        steps.push(format!("fast-forwarded to {release}"));
        steps.push(self.merge_skills(&here.dir, release));
        self.finished("checkout", from, release, steps)
    }

    /// `prw update skills`: the update's skills step on its own, against the release this copy came with. For a merge an
    /// update skipped or did not know to do; the same step, so it counts and says the same.
    pub fn merge_installed(&self) -> Value {
        let release = match prw_install::release::Release::folder() {
            Ok(dir) => dir,
            Err(why) => return Self::failed(format!("skills: not merged ({why})")),
        };
        let step = self.merge_skills(&release, &Here::running_version());
        log::action(&format!("update skills: {step}"));
        json!({"ok": !step.starts_with("skills: not"), "message": step, "steps": [step]})
    }

    /// The installed skills merged with the release's, one step line; a clash goes to Errors, once per file and release.
    fn merge_skills(&self, release_dir: &Path, release: &str) -> String {
        let state_dir = self.state_dir;
        let removed = match prw_install::skills::Skills::new(state_dir).retire_installed() {
            Ok(count) => count,
            Err(why) => return format!("skills: not merged ({why})"),
        };
        match prw_install::merge::Merge::new(state_dir).update(release_dir) {
            Err(why) => format!("skills: not merged ({why})"),
            Ok(done) => {
                let installed =
                    match prw_install::skills::Skills::new(state_dir).install_new(release_dir) {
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

    fn finished(&self, what: &str, from: &str, to: &str, steps: Vec<String>) -> Value {
        let how = self.how.word();
        log::action(&format!(
            "{how} {from} -> {to} ({what}): {}",
            steps.join("; ")
        ));
        json!({"ok": true, "message": format!("updated {from} -> {to}"), "steps": steps, "from": from, "to": to, "updated": true})
    }
}
