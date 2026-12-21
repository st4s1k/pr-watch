use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use crate::cause::Cause;
use prw_answers::updateline::UpdateApplyAnswer;
use prw_core::git::Git;
use prw_core::here::{self, Here};
use prw_core::notifier::Notifier;
use prw_core::process;
use prw_core::programs::Programs;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::session::Tool;
use prw_core::{
    log::{self, OrLog},
    HostError,
};
use prw_errors::Report;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::appswap::{AppSwap, Refusal};
use crate::between::Between;
use crate::how::How;
use crate::lock::Lock;
use crate::look::Look;
use crate::releases::{Edition, Release};
use crate::saved::Saved;
use crate::skilledits::SkillEdits;
use crate::swapops::SwapOps;
use crate::system::System;
use crate::system::UpdateSystem;

const SKILLS_LIMIT: Duration = Duration::from_secs(60);

pub struct Apply<'a> {
    pub state_dir: &'a StateDir,
    pub how: How,
    pub here: &'a Here,
    pub git: Option<&'a dyn Git>,
    pub feed: Option<&'a dyn ReleaseFeed>,
    pub programs: &'a dyn Programs,
    pub notifier: &'a dyn Notifier,
    pub system: System,
    pub ops: &'a dyn SwapOps,
}

impl Apply<'_> {
    pub fn failed(message: impl Into<String>) -> Value {
        json!({"ok": false, "message": message.into()})
    }

    fn failed_typed(message: impl Into<String>) -> UpdateApplyAnswer {
        UpdateApplyAnswer {
            ok: false,
            message: message.into(),
            ..UpdateApplyAnswer::default()
        }
    }

    fn retry_typed(message: impl Into<String>, busy: bool) -> UpdateApplyAnswer {
        let mut extra = BTreeMap::from([("retry".into(), json!(true))]);
        if busy {
            extra.insert("busy".into(), json!(true));
        }
        UpdateApplyAnswer {
            ok: false,
            message: message.into(),
            extra,
            ..UpdateApplyAnswer::default()
        }
    }

    fn no_update_typed(message: String, local: Value) -> UpdateApplyAnswer {
        UpdateApplyAnswer {
            ok: true,
            message,
            updated: false,
            extra: BTreeMap::from([
                ("steps".into(), json!([])),
                ("old".into(), local.clone()),
                ("new".into(), local),
            ]),
            ..UpdateApplyAnswer::default()
        }
    }

    pub fn run(&self) -> Value {
        self.run_for(None)
    }

    fn look(&self) -> Look<'_> {
        let mut look = Look::of(self.state_dir, self.here, self.git, self.feed);
        look.system = self.system;
        look
    }

    pub fn run_for(&self, requested: Option<Edition>) -> Value {
        serde_json::to_value(self.run_for_typed(requested)).unwrap_or(Value::Null)
    }

    fn dirty_refusal(info: &Value) -> Option<UpdateApplyAnswer> {
        let dirty: Vec<&str> = info["dirty"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if dirty.is_empty() {
            return None;
        }
        let shown = dirty.iter().take(5).copied().collect::<Vec<_>>().join(", ");
        Some(Self::failed_typed(format!(
            "not updated: {} Files: {shown}{}.",
            Cause::Dirty.words(),
            if dirty.len() > 5 { " …" } else { "" }
        )))
    }

    pub fn run_for_typed(&self, requested: Option<Edition>) -> UpdateApplyAnswer {
        let state_dir = self.state_dir;
        let dry = std::env::var("DRY_RUN").is_ok_and(|on| on == "1");
        let Some(_lock) = Lock::take(state_dir) else {
            return Self::retry_typed("an update is already running", true);
        };
        if !dry {
            Saved(state_dir).forget("installing");
            AppSwap::sweep(state_dir);
        }
        let mut look = self.look();
        if let Some(edition) = requested {
            look.edition = edition;
            look.migrate_to_plus =
                edition == Edition::Plus && Edition::is_bridge(self.here.app.as_deref());
        }
        let found = match look.fetch() {
            Ok(found) => found,
            Err(why) => {
                return Self::retry_typed(format!("could not fetch the update: {why}"), false)
            }
        };
        let info = match look.local_state(Some(&found)) {
            Ok(info) => info,
            Err(why) => return Self::failed_typed(why.to_string()),
        };
        if let Some(error) = info["error"].as_str() {
            return Self::failed_typed(error);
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
            return Self::no_update_typed(none, local);
        };
        if let Some(refused) = Self::dirty_refusal(&info) {
            return refused;
        }
        let (behind, ahead) = (
            info["behind"].as_u64().unwrap_or(0),
            info["ahead"].as_u64().unwrap_or(0),
        );
        if ahead > 0 && behind > 0 {
            let cause = Cause::Ahead {
                count: ahead,
                release: release.to_string(),
            };
            return Self::failed_typed(format!("not updated: {}", cause.words()));
        }
        if behind == 0 {
            let newest = if version == release {
                String::new()
            } else {
                format!(" (the newest release is {release})")
            };
            return Self::no_update_typed(
                format!("already up to date at {version}{newest}"),
                local,
            );
        }
        if dry {
            return Self::no_update_typed(
                format!("dry run: would install {version} -> {release} ({behind} release(s))"),
                local,
            );
        }
        let done = match &self.here.app {
            Some(app) => {
                let beside_plus = look.migrate_to_plus
                    || (requested == Some(Edition::Plus)
                        && app
                            .file_name()
                            .is_some_and(|name| name != "PR Watch Plus.app"));
                if beside_plus {
                    self.install_plus_entry(&found, release, version)
                } else {
                    self.install_app(&found, &info)
                }
            }
            None => self.fast_forward(&info),
        };
        Saved(state_dir).forget("installing");
        if requested == Some(Edition::App) && done.ok {
            if let Ok(db) = prw_store::store::open(&state_dir.db()) {
                crate::migration::Migration::dismiss(&db).or_log("dismiss migration");
            }
        }
        done
    }

    #[cfg(test)]
    pub fn install_plus(&self) -> Value {
        serde_json::to_value(self.install_plus_typed()).unwrap_or(Value::Null)
    }

    pub fn install_plus_typed(&self) -> UpdateApplyAnswer {
        if self.here.app.is_none() {
            return Self::failed_typed("Install PR Watch Plus requires the macOS app bundle.");
        }
        let state_dir = self.state_dir;
        let Some(_lock) = Lock::take(state_dir) else {
            return Self::retry_typed("an update is already running", true);
        };
        Saved(state_dir).forget("installing");
        AppSwap::sweep(state_dir);
        let mut look = self.look();
        look.edition = Edition::Plus;
        look.migrate_to_plus = false;
        let found = match look.fetch() {
            Ok(found) => found,
            Err(why) => {
                return Self::retry_typed(format!("could not fetch the update: {why}"), false)
            }
        };
        let entry = found["releases"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Release::from_json)
            .find(|one| !one.beta || look.cfg.beta);
        let Some(entry) = entry else {
            return Self::failed_typed("no PR Watch Plus release is available yet");
        };
        let from = self.here.version(self.git);
        let done = self.install_plus_release(&entry, &from);
        Saved(state_dir).forget("installing");
        done
    }

    fn install_plus_entry(&self, found: &Value, release: &str, from: &str) -> UpdateApplyAnswer {
        let Some(entry) = found["releases"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Release::from_json)
            .find(|one| one.version == release)
        else {
            return Self::failed_typed(format!(
                "not updated: {release} is no longer listed with its archive"
            ));
        };
        self.install_plus_release(&entry, from)
    }

    fn install_plus_release(&self, entry: &Release, from: &str) -> UpdateApplyAnswer {
        let (state_dir, how, here) = (self.state_dir, self.how, self.here);
        let release = &entry.version;
        let installed = match self
            .feed
            .ok_or_else(|| Refusal::new("download", HostError::NoProgram.to_string()))
            .and_then(|feed| {
                AppSwap {
                    state_dir,
                    here,
                    feed,
                    programs: self.programs,
                    system: self.system,
                    ops: self.ops,
                }
                .install_beside(entry, "PR Watch Plus.app")
            }) {
            Ok(path) => path,
            Err(refusal) => return self.refused_report(entry, release, &refusal),
        };
        let steps = vec![
            "downloaded, SHA-256 and signature checked".to_string(),
            format!("installed {}", installed.display()),
        ];
        log::action(&format!(
            "{} {from} -> {release} (plus): {}",
            how.word(),
            steps.join("; ")
        ));
        UpdateApplyAnswer {
            ok: true,
            message: format!(
                "Installed PR Watch Plus {release} at {}. Switching to PR Watch Plus\u{2026}",
                installed.display()
            ),
            installed_app: Some(installed.display().to_string()),
            restarting: false,
            updated: true,
            extra: BTreeMap::from([
                ("steps".into(), json!(steps)),
                ("from".into(), json!(from)),
                ("to".into(), json!(release)),
            ]),
        }
    }

    fn refused_report(
        &self,
        entry: &Release,
        release: &str,
        refusal: &Refusal,
    ) -> UpdateApplyAnswer {
        let Refusal { step, why, retry } = refusal;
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
        report.quiet = self.how.quiet();
        report.send(self.state_dir);
        let message = if !retry && !entry.url.is_empty() {
            format!("not updated: {why} ({})", entry.url)
        } else {
            format!("not updated: {why}")
        };
        let extra = BTreeMap::from([
            ("retry".into(), json!(retry)),
            (
                "link".into(),
                json!((!entry.url.is_empty()).then_some(&entry.url)),
            ),
        ]);
        UpdateApplyAnswer {
            ok: false,
            message,
            extra,
            ..UpdateApplyAnswer::default()
        }
    }

    fn install_app(&self, found: &Value, info: &Value) -> UpdateApplyAnswer {
        let (state_dir, here) = (self.state_dir, self.here);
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
            return Self::failed_typed(format!(
                "not updated: {release} is no longer listed with its archive"
            ));
        };
        let swapped = self
            .feed
            .ok_or_else(|| Refusal::new("download", HostError::NoProgram.to_string()))
            .and_then(|feed| {
                AppSwap {
                    state_dir,
                    here,
                    feed,
                    programs: self.programs,
                    system: self.system,
                    ops: self.ops,
                }
                .install(&entry)
            });
        let old = match swapped {
            Ok(old) => old,
            Err(refusal) => return self.refused_report(&entry, release, &refusal),
        };
        let mut steps = vec![
            self.system.checked_step().to_string(),
            format!(
                "{} swapped",
                here.app
                    .as_deref()
                    .and_then(Path::file_name)
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
        ];
        steps.push(self.skills_by_new_app(release));
        match old {
            Some(old) => {
                let _ = std::fs::remove_dir_all(old);
            }
            None => {
                if let Some(app) = here.app.as_deref() {
                    AppSwap::sweep_old(app);
                }
            }
        }
        self.finished("app", from, release, &steps)
    }

    fn fast_forward(&self, info: &Value) -> UpdateApplyAnswer {
        let (state_dir, here) = (self.state_dir, self.here);
        let (release, from) = (
            info["newVersion"].as_str().unwrap_or_default(),
            info["version"].as_str().unwrap_or_default(),
        );
        let remote = info["remote"].as_str().unwrap_or_default();
        let Some(git) = self.git else {
            return Self::failed_typed("not updated: git is not installed");
        };
        if !(Between { state_dir }).wait() {
            return Self::retry_typed(
                "not updated: a PR check still ran after 5 min; nothing was changed",
                false,
            );
        }
        Saved(state_dir).remember(
            json!({"installing": {"version": release, "app": false, "at": clock::stamp(clock::now())}}),
        );
        let local = info["local"].as_str().unwrap_or_default();
        let edits = SkillEdits {
            state_dir,
            git,
            notifier: self.notifier,
            dir: &here.dir,
        };
        let mut steps = match edits.keep(local, remote) {
            Ok(steps) => steps,
            Err(why) => {
                return Self::failed_typed(format!(
                    "not updated: your edits to the skills could not be kept ({why})"
                ))
            }
        };
        if let Err(failed_git) = git.merge_ff(&here.dir, remote) {
            return Self::failed_typed(format!(
                "not updated: {}",
                here::said(failed_git).chars().take(240).collect::<String>()
            ));
        }
        steps.push(format!("fast-forwarded to {release}"));
        steps.push(Self::merge_skills(state_dir, self.git, &here.dir, release));
        self.finished("checkout", from, release, &steps)
    }

    fn skills_by_new_app(&self, release: &str) -> String {
        self.skills_by_new_app_with(release, SKILLS_LIMIT)
    }

    fn skills_by_new_app_with(&self, release: &str, limit: Duration) -> String {
        let args = [
            "update".to_string(),
            "skills".to_string(),
            "--state-dir".to_string(),
            self.state_dir.to_string_lossy().into_owned(),
        ];
        let waited = self
            .programs
            .prw(Tool::TicketWorkflow, &args)
            .map_err(|why| why.to_string())
            .and_then(|child| {
                process::wait_child(child, "update skills", limit).map_err(|why| why.to_string())
            });
        match waited {
            Ok(done) if done.success() => format!("skills: merged by {release}"),
            Ok(done) => format!("skills: not merged by {release} ({done})"),
            Err(why) => format!("skills: not merged by {release} ({why})"),
        }
    }

    pub fn merge_installed(state_dir: &StateDir, git: Option<&dyn Git>) -> Value {
        let release = match prw_install::release::Release::folder() {
            Ok(dir) => dir,
            Err(why) => return Self::failed(format!("skills: not merged ({why})")),
        };
        let step = Self::merge_skills(state_dir, git, &release, &Here::running_version(git));
        log::action(&format!("update skills: {step}"));
        json!({"ok": !step.starts_with("skills: not"), "message": step, "steps": [step]})
    }

    fn merge_skills(
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        release_dir: &Path,
        release: &str,
    ) -> String {
        let removed = match prw_install::skills::Skills::new(state_dir).retire_installed() {
            Ok(count) => count,
            Err(why) => return format!("skills: not merged ({why})"),
        };
        match prw_install::merge::Merge::new(state_dir, git).update(release_dir) {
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
                    report.send(state_dir);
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

    fn finished(&self, what: &str, from: &str, to: &str, steps: &[String]) -> UpdateApplyAnswer {
        let how = self.how.word();
        log::action(&format!(
            "{how} {from} -> {to} ({what}): {}",
            steps.join("; ")
        ));
        UpdateApplyAnswer {
            ok: true,
            message: format!("updated {from} -> {to}"),
            updated: true,
            extra: BTreeMap::from([
                ("steps".into(), json!(steps)),
                ("from".into(), json!(from)),
                ("to".into(), json!(to)),
            ]),
            ..UpdateApplyAnswer::default()
        }
    }
}

#[cfg(test)]
#[path = "tests/apply.rs"]
mod tests;
