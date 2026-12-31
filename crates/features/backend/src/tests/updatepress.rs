use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use prw_answers::look::Look;
use prw_answers::refusal::Refusal;
use prw_core::log::{Logs, ACTIONS};
use prw_store::applock::AppLock;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;

use crate::cards::tests::{EnvGuard, FakeParts};
use crate::lookpress::tests::stored_as;
use crate::lookpress::LookPress;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

use super::UpdatePress;

#[test]
fn follow_turn_duration_scales_with_prw_time_scale() {
    let _scaled = EnvGuard::set("PRW_TIME_SCALE", std::path::Path::new("1000"));
    assert!(UpdatePress::turn_duration() < Duration::from_secs(1));
}

struct Updated {
    dir: PathBuf,
    runtime: Arc<AppRuntime>,
    _release_dir: EnvGuard,
}

impl Updated {
    async fn to(running: &str, config: &str) -> Self {
        let dir = fresh_dir("prw-news-since-seen");
        let app = dir.join("app");
        fs::create_dir_all(app.join("changelog")).unwrap();
        fs::write(app.join("VERSION"), running).unwrap();
        let mut index = vec!["# Changelog\n\n## Unreleased\n".to_string()];
        for version in ["v1.4.0", "v1.3.0", "v1.2.0", "v1.1.0"] {
            index.push(format!(
                "- [{version}](changelog/{version}.md) · 2026-01-02 · A lamp"
            ));
            let text = format!("## {version} · 2026-01-02\n\n### A lamp\n\n- **Added** A lamp.\n");
            fs::write(app.join(format!("changelog/{version}.md")), text).unwrap();
        }
        fs::write(app.join("CHANGELOG.md"), index.join("\n")).unwrap();
        let release_dir = EnvGuard::set("PRW_RELEASE_DIR", &app);
        let state_dir = StateDir::new(dir.join("state"));
        fs::create_dir_all(dir.join("state")).unwrap();
        fs::write(state_dir.config(), config).unwrap();
        let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
        let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
        let runtime = AppRuntime::start_idle(state_dir, parts, lock)
            .await
            .unwrap();
        Updated {
            dir,
            runtime,
            _release_dir: release_dir,
        }
    }

    async fn on_thread<T: Send + 'static>(
        &self,
        ask: impl FnOnce(&Arc<AppRuntime>) -> T + Send + 'static,
    ) -> T {
        let runtime = Arc::clone(&self.runtime);
        tokio::task::spawn_blocking(move || ask(&runtime))
            .await
            .unwrap()
    }

    async fn keep(&self, seen: &str) {
        let look = Look {
            dark_theme: Some("cosmic".into()),
            whats_new_seen: Some(seen.into()),
            ..Look::default()
        };
        self.on_thread(move |rt| LookPress::save_typed(rt, &look).unwrap())
            .await;
    }

    fn logged(&self, line: &str) {
        Logs::new(&self.runtime.state_dir).line(ACTIONS, line);
    }

    async fn asked(&self) -> Result<Option<Vec<String>>, Refusal> {
        let news = self.on_thread(UpdatePress::news_since_seen).await?;
        Ok(news.map(|news| {
            news.entries
                .into_iter()
                .filter_map(|note| note.version)
                .collect()
        }))
    }

    async fn news(&self) -> Option<Vec<String>> {
        self.asked().await.unwrap()
    }

    fn look(&self) -> Look {
        LookPress::look_typed(&self.runtime.state_dir)
    }

    fn seen(&self) -> Option<String> {
        self.look().whats_new_seen
    }

    async fn end(self) {
        let Updated {
            dir,
            runtime,
            _release_dir,
        } = self;
        runtime.shutdown("test").await;
        drop(runtime);
        let _ = fs::remove_dir_all(&dir);
    }
}

fn versions(all: &[&str]) -> Vec<String> {
    all.iter().map(ToString::to_string).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn news_holds_every_release_since_the_kept_one_until_it_is_marked_seen() {
    let updated = Updated::to("v1.4.0", "{}").await;
    updated.keep("v1.2.0").await;

    assert_eq!(updated.news().await, Some(versions(&["v1.4.0", "v1.3.0"])));
    assert_eq!(updated.seen().as_deref(), Some("v1.2.0"));

    updated
        .on_thread(|rt| UpdatePress::news_seen(rt).unwrap())
        .await;
    assert_eq!(updated.seen().as_deref(), Some("v1.4.0"));
    assert_eq!(updated.look().dark_theme.as_deref(), Some("cosmic"));
    assert_eq!(updated.news().await, None);
    updated.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_the_setting_off_nothing_shows_and_the_new_version_counts_as_seen() {
    let updated = Updated::to("v1.4.0", r#"{"update_show_whats_new": false}"#).await;
    updated.keep("v1.2.0").await;

    assert_eq!(updated.news().await, None);
    assert_eq!(updated.seen().as_deref(), Some("v1.4.0"));
    updated.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_install_shows_nothing_and_keeps_its_version_as_the_start() {
    let updated = Updated::to("v1.4.0", "{}").await;

    assert_eq!(updated.news().await, None);
    assert_eq!(updated.seen().as_deref(), Some("v1.4.0"));
    updated.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_kept_release_the_last_update_in_the_log_is_the_start() {
    for how in ["update", "auto-update"] {
        let updated = Updated::to("v1.4.0", "{}").await;
        updated.logged("update v1.1.0 -> v1.3.0 (the app): swapped");
        updated.logged(&format!("{how} v1.3.0 -> v1.4.0 (the app): swapped"));
        updated.logged("auto-update of v1.5.0 not now: a PR check runs");

        assert_eq!(updated.news().await, Some(versions(&["v1.4.0"])), "{how}");
        assert_eq!(updated.seen(), None, "{how}");
        updated.end().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_version_shows_nothing_and_keeps_nothing() {
    let updated = Updated::to("", "{}").await;

    assert_eq!(updated.news().await, None);
    assert_eq!(updated.seen(), None);
    updated.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_kept_look_that_cannot_be_read_opens_nothing_and_keeps_its_mark() {
    for line in [None, Some("update v1.3.0 -> v1.4.0 (the app): swapped")] {
        let updated = Updated::to("v1.4.0", "{}").await;
        updated.keep("v1.2.0").await;
        if let Some(line) = line {
            updated.logged(line);
        }
        stored_as(&updated.runtime, "BLOB").await;

        let answer = updated.asked().await;

        stored_as(&updated.runtime, "TEXT").await;
        assert!(answer.is_err(), "{line:?}: {answer:?}");
        assert_eq!(updated.seen().as_deref(), Some("v1.2.0"), "{line:?}");
        updated.end().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_actions_log_that_cannot_be_read_opens_nothing_and_marks_nothing() {
    let updated = Updated::to("v1.4.0", "{}").await;
    let log = updated.runtime.state_dir.log(ACTIONS);
    let _ = fs::remove_file(&log);
    fs::create_dir_all(&log).unwrap();

    let answer = updated.asked().await;

    assert!(answer.is_err(), "{answer:?}");
    assert_eq!(updated.seen(), None);
    updated.end().await;
}
