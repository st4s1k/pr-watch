use mockall::predicate::eq;
use prw_core::git::Files;
use prw_core::here::Here;
use prw_core::log;
use prw_core::HostError;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::reposlug::RepoSlug;
use serde_json::json;

use super::Look;
use crate::releases::Edition;
use crate::saved::Saved;
use crate::system::{System, UpdateSystem};
use crate::world::{World, LIST_UNREAD, NEWEST};

fn look<'a>(world: &'a World, here: &'a Here) -> Look<'a> {
    let mut look = Look::of(&world.state_dir, here, Some(&world.git), Some(&world.feed));
    look.system = System::Mac;
    look
}

fn releases() -> String {
    let assets: Vec<_> = ["dmg", "dmg.sha256", "zip", "zip.sha256"]
        .iter()
        .map(|kind| json!({"name": format!("PR-Watch-v1.1.0.{kind}")}))
        .collect();
    json!([{"tag_name": "v1.1.0", "draft": false, "prerelease": false, "assets": assets}])
        .to_string()
}

#[test]
fn a_release_with_its_zip_and_sha_is_offered_as_the_update() {
    let mut world = World::new("offered");
    let here = world.app("github.com/acme/pr-watch");
    world
        .feed
        .expect_list()
        .with(
            eq("github.com"),
            eq("acme/pr-watch".parse::<RepoSlug>().unwrap()),
        )
        .returning(|_, _| Ok(releases()));

    let said = look(&world, &here).look_now();

    assert_eq!(said["message"], "v1.1.0 is available");
    assert_eq!(said["update"]["newVersion"], "v1.1.0");
}

#[test]
fn a_release_whose_notes_are_its_changelog_file_shows_those_notes() {
    let mut world = World::new("notes-file");
    let here = world.app("github.com/acme/pr-watch");
    let mut entry: serde_json::Value = serde_json::from_str(&releases()).unwrap();
    entry[0]["published_at"] = json!("2026-12-17T00:00:00Z");
    entry[0]["body"] =
        json!("## v1.1.0 · 2026-12-17\n\n### Sharper cards\n- **Fixed** A card shows its repo.\n");
    let payload = entry.to_string();
    world
        .feed
        .expect_list()
        .returning(move |_, _| Ok(payload.clone()));

    let said = look(&world, &here).look_now();

    let first = &said["update"]["changes"][0];
    assert_eq!(
        first["parts"][0]["lines"][0], "- **Fixed** A card shows its repo.",
        "{first}"
    );
}

#[test]
fn with_auto_update_a_look_that_finds_a_release_says_to_install_it() {
    let mut world = World::new("install");
    world.config(r#"{"auto_update": true}"#);
    let here = world.checkout();
    world.one_release_behind(&[]);

    let said = look(&world, &here).look_now();

    assert_eq!(
        (&said["install"], &said["notNow"]),
        (&json!(true), &json!(null))
    );
}

#[test]
fn a_checkout_fetches_the_branch_the_setting_names() {
    for (setting, branch) in [("", "main"), ("next", "next"), ("origin/next", "next")] {
        let mut world = World::new("branch");
        world.config(&json!({ "update_branch": setting }).to_string());
        let here = world.checkout();
        world.tracks_main();
        world
            .feed
            .expect_list()
            .returning(|_, _| Err(HostError::NoProgram));
        let refs = [
            format!("+refs/heads/{branch}:refs/remotes/origin/{branch}"),
            "+refs/tags/v*:refs/tags/v*".to_string(),
        ];
        world
            .git
            .expect_fetch_from()
            .withf(move |_, remote, asked| remote == "origin" && asked == refs)
            .times(1)
            .returning(|_, _, _| Ok(()));

        assert!(look(&world, &here).fetch().is_ok(), "{setting}");
    }
}

#[test]
fn a_checkout_behind_its_newest_tag_counts_and_lists_the_titles() {
    let mut world = World::new("behind");
    let here = world.checkout();
    world.one_release_behind(&[]);

    let info = look(&world, &here)
        .local_state(&json!({}))
        .expect("a state");

    assert_eq!(info["version"], "v1.0.0");
    assert_eq!(info["newVersion"], "v1.1.0");
    assert_eq!(info["remote"], NEWEST);
    assert_eq!((&info["behind"], &info["ahead"]), (&json!(1), &json!(0)));
    assert_eq!(info["commits"][0]["title"], "second");
}

#[test]
fn a_tracked_change_outside_memory_notes_is_dirty() {
    let mut world = World::new("dirty");
    let here = world.checkout();
    world
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Tracked)
        .returning(|_, _| {
            Ok(vec![
                "skills/a/SKILL.md".into(),
                "skills-prw/prw-tests/SKILL.md".into(),
                "dev/memory/note.md".into(),
                "file.txt".into(),
            ])
        });
    world.one_release_behind(&[]);

    let info = look(&world, &here)
        .local_state(&json!({}))
        .expect("a state");

    assert_eq!(
        info["dirty"],
        json!([
            "skills/a/SKILL.md",
            "skills-prw/prw-tests/SKILL.md",
            "file.txt"
        ])
    );
}

#[test]
fn the_newest_release_comes_from_the_branch_the_setting_names() {
    for (setting, newest) in [("", "v1.0.0"), ("next", "v1.1.0")] {
        let mut world = World::new("merged");
        world.config(&json!({ "update_branch": setting }).to_string());
        let here = world.checkout();
        world.git.expect_tags_merged().returning(|_, into| {
            let mut tags = vec!["v1.0.0".to_string()];
            if into == "origin/next" {
                tags.push("v1.1.0".into());
            }
            Ok(tags)
        });
        world.one_release_behind(&[]);

        let info = look(&world, &here)
            .local_state(&json!({}))
            .expect("a state");

        assert_eq!(info["newVersion"], newest, "{setting}");
    }
}

#[test]
fn a_release_tag_git_cannot_resolve_is_the_looks_error() {
    let mut world = World::new("unresolved");
    let here = world.checkout();
    world.git.expect_resolve().returning(|_, _| None);
    world.one_release_behind(&[]);

    let said = look(&world, &here).look_now();

    assert_eq!(said["ok"], false);
    assert_eq!(said["message"], "the release v1.1.0 names no commit");
}

#[test]
fn linux_and_windows_offer_nothing_without_error_when_only_mac_files_exist() {
    for system in [System::Linux, System::Windows] {
        let mut world = World::new("no-archive");
        let here = world.app("github.com/acme/pr-watch");
        world.feed.expect_list().returning(|_, _| Ok(releases()));
        let mut look = Look::of(&world.state_dir, &here, None, Some(&world.feed));
        look.system = system;

        let said = look.look_now();

        assert_eq!(said["ok"], true, "{said}");
        assert!(said["update"]["newVersion"].is_null(), "{said}");
        assert_eq!(said["update"]["behind"], 0, "{said}");
        assert!(said["update"]["error"].is_null(), "{said}");
        let db = prw_store::store::open(&world.state_dir.db()).expect("a db");
        let errors = prw_errors::Record::list(&db, true).expect("error list");
        assert!(errors.is_empty(), "{errors:?}");
    }
}

#[test]
fn linux_and_windows_offer_own_archive_with_whats_new_and_no_error() {
    let mixed = json!([{
        "tag_name": "v1.1.0",
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-17T00:00:00Z",
        "body": "- **Fixed** Updates work on Linux and Windows.",
        "html_url": "https://github.com/acme/pr-watch/releases/tag/v1.1.0",
        "assets": [
            {"name": "PR-Watch-v1.1.0-linux-x86_64.tar.gz"},
            {"name": "PR-Watch-v1.1.0-linux-x86_64.tar.gz.sha256"},
            {"name": "PR-Watch-Plus-v1.1.0-linux-x86_64.tar.gz"},
            {"name": "PR-Watch-Plus-v1.1.0-linux-x86_64.tar.gz.sha256"},
            {"name": "PR-Watch-v1.1.0-windows-x86_64.zip"},
            {"name": "PR-Watch-v1.1.0-windows-x86_64.zip.sha256"},
            {"name": "PR-Watch-Plus-v1.1.0-windows-x86_64.zip"},
            {"name": "PR-Watch-Plus-v1.1.0-windows-x86_64.zip.sha256"}
        ]
    }])
    .to_string();

    for system in [System::Linux, System::Windows] {
        let mut world = World::new("own-archive");
        let here = match system {
            System::Linux => world.linux_app("github.com/acme/pr-watch"),
            System::Windows => world.windows_app("github.com/acme/pr-watch"),
            System::Mac => unreachable!(),
        };
        let payload = mixed.clone();
        world
            .feed
            .expect_list()
            .returning(move |_, _| Ok(payload.clone()));
        let mut look = Look::of(&world.state_dir, &here, None, Some(&world.feed));
        look.system = system;

        let said = look.look_now();

        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(said["message"], "v1.1.0 is available");
        assert_eq!(said["update"]["newVersion"], "v1.1.0");
        assert_eq!(said["update"]["behind"], 1);
        assert_eq!(said["update"]["changes"].as_array().map(Vec::len), Some(1));
        assert!(said["update"]["error"].is_null(), "{said}");
        let expected_archive = system.archive_name(Edition::for_app(here.app.as_deref()), "v1.1.0");
        assert_eq!(
            Saved(&world.state_dir).read()["releases"][0]["archive"],
            expected_archive
        );
    }
}

#[test]
fn linux_and_windows_ignore_releases_for_the_other_edition() {
    for (edition, wrong) in [(Edition::App, Edition::Plus), (Edition::Plus, Edition::App)] {
        for system in [System::Linux, System::Windows] {
            let mut world = World::new("wrong-edition-archive");
            let here = match system {
                System::Linux => world.linux_app("github.com/acme/pr-watch"),
                System::Windows => world.windows_app("github.com/acme/pr-watch"),
                System::Mac => unreachable!(),
            };
            let wrong_archive = system.archive_name(wrong, "v1.1.0");
            let wrong_sha = format!("{wrong_archive}.sha256");
            let payload = json!([{
                "tag_name": "v1.1.0",
                "draft": false,
                "prerelease": false,
                "published_at": "2026-12-17T00:00:00Z",
                "body": "Notes",
                "html_url": "https://github.com/acme/pr-watch/releases/tag/v1.1.0",
                "assets": [
                    {"name": wrong_archive},
                    {"name": wrong_sha}
                ]
            }])
            .to_string();
            world
                .feed
                .expect_list()
                .returning(move |_, _| Ok(payload.clone()));
            let mut look = Look::of(&world.state_dir, &here, None, Some(&world.feed));
            look.edition = edition;
            look.system = system;

            let said = look.look_now();

            assert_eq!(said["ok"], true, "{said}");
            assert!(said["update"]["newVersion"].is_null(), "{said}");
            assert_eq!(said["update"]["behind"], 0, "{said}");
        }
    }
}

#[test]
fn a_good_look_keeps_the_quick_looks_saved_mark() {
    let mut world = World::new("keeps-etag");
    let here = world.app("github.com/acme/pr-watch");
    world.feed.expect_list().returning(|_, _| Ok(releases()));
    Saved(&world.state_dir).remember(json!({"etag": "W/\"abc\""}));

    let info = look(&world, &here).check(false).info;

    assert!(info["error"].is_null(), "{info}");
    assert_eq!(Saved(&world.state_dir).read()["etag"], "W/\"abc\"");
}

#[test]
fn a_failed_look_keeps_the_quick_looks_saved_mark() {
    let mut world = World::new("failed-keeps-etag");
    let here = world.app("github.com/acme/pr-watch");
    world
        .feed
        .expect_list()
        .returning(|_, _| Err(HostError::NoProgram));
    Saved(&world.state_dir).remember(json!({"etag": "W/\"abc\"", "releases": []}));

    let info = look(&world, &here).check(false).info;

    assert!(!info["error"].is_null(), "{info}");
    assert_eq!(Saved(&world.state_dir).read()["etag"], "W/\"abc\"");
}

#[test]
fn a_checkouts_good_look_keeps_the_quick_looks_saved_mark() {
    for list in [releases(), "[]".to_string()] {
        let mut world = World::new("checkout-keeps-etag");
        let here = world.checkout();
        world
            .feed
            .expect_list()
            .returning(move |_, _| Ok(list.clone()));
        world.one_release_behind(&[]);
        Saved(&world.state_dir).remember(json!({"etag": "W/\"abc\""}));

        let info = look(&world, &here).check(false).info;

        assert!(info["error"].is_null(), "{info}");
        assert_eq!(Saved(&world.state_dir).read()["etag"], "W/\"abc\"");
    }
}

#[test]
fn a_checkouts_look_whose_release_list_read_fails_drops_the_saved_mark() {
    let mut world = World::new("checkout-drops-etag");
    let here = world.checkout();
    world.one_release_behind(&[]);
    Saved(&world.state_dir).remember(json!({"etag": "W/\"abc\""}));

    let info = look(&world, &here).check(false).info;

    assert!(info["error"].is_null(), "{info}");
    assert!(
        Saved(&world.state_dir).read()["etag"].is_null(),
        "{}",
        Saved(&world.state_dir).read()
    );
}

#[test]
fn a_look_while_the_saved_state_cannot_be_read_answers_what_it_found_and_writes_nothing() {
    let mut world = World::new("look-unread");
    let here = world.app("github.com/acme/pr-watch");
    world.feed.expect_list().returning(|_, _| Ok(releases()));
    let before = json!({"autoTried": "v1.1.0", "notified": "v1.1.0",
        "installing": {"version": "v1.1.0"}, "error": "no answer"});
    Saved(&world.state_dir).write(&before);
    prw_errors::Report::new("updates", "warning", "Update check failed").send(&world.state_dir);

    let conn = store::open(&world.state_dir.db()).unwrap();
    TestDb::hide_serve(&conn, "update").unwrap();
    let (checked, lines) = log::captured(|| look(&world, &here).check(true));
    TestDb::show_serve(&conn, "update").unwrap();

    assert_eq!(checked.info["newVersion"], "v1.1.0", "{}", checked.info);
    assert!(!checked.kept, "the quick look asks again");
    assert_eq!(Saved(&world.state_dir).read(), before);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let open = prw_errors::Record::list(&conn, false).unwrap();
    assert_eq!(open.len(), 1, "the failed look is still in Errors");
}

fn one_full_release_and_a_beta() -> serde_json::Value {
    json!({"betas": ["v1.1.0"], "fullReleases": ["v1.0.0"]})
}

#[test]
fn a_checkouts_looks_that_cannot_read_the_release_list_keep_the_last_ones_marks() {
    let mut world = World::new("keeps-marks");
    let here = world.checkout();
    world.one_release_behind(&[]);
    Saved(&world.state_dir).remember(one_full_release_and_a_beta());

    for nth in ["first", "second"] {
        let info = look(&world, &here).check(false).info;

        assert_eq!(
            (&info["newVersion"], &info["behind"]),
            (&json!("v1.0.0"), &json!(0)),
            "{nth}"
        );
        assert!(!Look::has_release_list(&info), "{nth}: {info}");
        let saved = Saved(&world.state_dir).read();
        assert_eq!(saved["betas"], json!(["v1.1.0"]), "{nth}");
        assert_eq!(saved["fullReleases"], json!(["v1.0.0"]), "{nth}");
    }
}

#[test]
fn with_beta_updates_on_a_checkout_that_cannot_read_the_release_list_is_offered_the_beta() {
    let mut world = World::new("beta-on");
    world.config(r#"{"update_beta": true}"#);
    let here = world.checkout();
    world.one_release_behind(&[]);
    Saved(&world.state_dir).remember(one_full_release_and_a_beta());

    let info = look(&world, &here).check(false).info;

    assert_eq!(info["newVersion"], "v1.1.0");
}

#[test]
fn a_full_release_the_last_read_list_did_not_know_is_offered_once_the_list_reads_again() {
    let mut world = World::new("unread-list");
    let here = world.checkout();
    world
        .feed
        .expect_list()
        .times(1)
        .returning(|_, _| Err(HostError::NoProgram));
    world.feed.expect_list().returning(|_, _| Ok(releases()));
    world.one_release_behind(&[]);
    Saved(&world.state_dir).remember(json!({"betas": [], "fullReleases": ["v1.0.0"]}));

    let unread = look(&world, &here).look_now();

    assert_eq!(unread["ok"], true, "{unread}");
    assert_eq!(unread["message"], LIST_UNREAD);
    assert_eq!(unread["update"]["behind"], 0, "{unread}");
    let db = store::open(&world.state_dir.db()).unwrap();
    let errors = prw_errors::Record::list(&db, true).unwrap();
    assert!(errors.is_empty(), "{errors:?}");

    let read = look(&world, &here).look_now();

    assert_eq!(read["message"], "v1.1.0 is available");
    assert!(Saved(&world.state_dir).read()["listUnread"].is_null());
}

#[test]
fn a_newer_release_the_kept_marks_know_is_offered_while_the_list_cannot_be_read() {
    let mut world = World::new("unread-known");
    let here = world.checkout();
    world.one_release_behind(&[]);
    Saved(&world.state_dir).remember(json!({"betas": [], "fullReleases": ["v1.1.0", "v1.0.0"]}));

    let said = look(&world, &here).look_now();

    assert_eq!(said["message"], "v1.1.0 is available");
}

fn already_on_the_newest_tag(world: &mut World) {
    world
        .git
        .expect_newest_tag()
        .returning(|_| Some("v1.1.0".into()));
    world.one_release_behind(&[]);
}

#[test]
fn a_list_that_is_read_and_holds_nothing_newer_is_up_to_date() {
    let mut world = World::new("read-nothing-newer");
    let here = world.checkout();
    world.feed.expect_list().returning(|_, _| Ok(releases()));
    already_on_the_newest_tag(&mut world);

    assert_eq!(look(&world, &here).look_now()["message"], "up to date");
}

#[test]
fn an_unread_list_changes_no_words_where_every_tag_counts() {
    for (case, config, kept) in [
        ("no list was ever read", "{}", json!({})),
        (
            "Beta updates is on",
            r#"{"update_beta": true}"#,
            one_full_release_and_a_beta(),
        ),
    ] {
        let mut world = World::new("every-tag-counts");
        world.config(config);
        let here = world.checkout();
        already_on_the_newest_tag(&mut world);
        Saved(&world.state_dir).remember(kept);

        let said = look(&world, &here).look_now();

        assert_eq!(said["message"], "up to date", "{case}");
    }
}
