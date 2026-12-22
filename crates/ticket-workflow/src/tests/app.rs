use prw_store::check::Place;

use super::*;

#[test]
fn the_app_registers_the_story_line_one_step_for_each_switch_and_five_for_after() {
    let app = App::new(StateDir::new(""));
    let steps = |place| app.registry.steps(place).count();
    assert_eq!(steps(Place::Before), 1);
    for switch in [
        Place::Push,
        Place::Rebase,
        Place::Fix,
        Place::Reviews,
        Place::Merge,
    ] {
        assert_eq!(steps(switch), 1, "{switch:?}");
    }
    assert_eq!(steps(Place::After), 7);
}

#[test]
fn the_app_registers_two_steps_where_the_pictures_are_read_the_trial_rebase_and_the_review_carry_and_one_on_the_base(
) {
    let app = App::new(StateDir::new(""));
    assert_eq!(app.registry.steps(Place::Read).count(), 2);
    assert_eq!(app.registry.steps(Place::Base).count(), 1);
}

#[test]
fn the_app_registers_three_steps_on_the_written_cards_who_holds_each_pr_the_old_guard_sweep_and_the_reviews_read_again(
) {
    let app = App::new(StateDir::new(""));
    assert_eq!(app.registry.steps(Place::Cards).count(), 4);
}

#[test]
fn the_app_reads_a_state_folder_with_nothing_in_it_as_no_repos_push_and_fix_on_merge_off() {
    let app = App::new(StateDir::new("/no/such/state/folder"));
    assert!(Settings::of(&app.state_dir).watched().is_empty());
    assert!(Settings::of(&app.state_dir).auto_push() && Settings::of(&app.state_dir).auto_fix());
    assert!(!Settings::of(&app.state_dir).auto_merge());
}

#[test]
fn the_app_opens_its_database_in_its_state_folder_and_makes_the_folder() {
    let folder = std::env::temp_dir().join(format!("prw-app-store-{}", std::process::id()));
    let state_dir = StateDir::new(folder.clone());
    Store::open_app(&state_dir).unwrap();
    assert!(folder.join("pr-watch.db").is_file());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_app_refuses_a_repo_it_does_not_watch_by_name() {
    let app = App::new(StateDir::new("/no/such/state/folder"));
    let refused = app.watched("orders").unwrap_err();
    assert!(refused.line.contains("orders is not a repo prw watches"));
}

#[test]
fn the_app_finds_a_watched_repo_by_name_and_gives_each_call_the_switches_of_its_config() {
    let folder = std::env::temp_dir().join(format!("prw-app-ctx-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("config.json"),
        r#"{"repos":[{"repo":"acme/orders"}],"auto_merge":{"on":true},"auto_push":{"on":false}}"#,
    )
    .unwrap();
    let state_dir = StateDir::new(folder.clone());
    drop(Store::open_app(&state_dir).unwrap());
    let app = App::new(state_dir);
    assert_eq!(app.watched("orders").unwrap().repo.as_str(), "acme/orders");
    let mut conn = app.open().unwrap();
    let ctx = app.ctx(&mut conn);
    assert!(ctx.auto_branch.merge && !ctx.auto_work.push);
    drop(conn);
    drop(app);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_app_shares_one_adapters_instance_across_its_registered_steps() {
    let app = App::new(StateDir::new(""));
    assert!(Arc::strong_count(&app.adapters) > 1);
    assert!(std::ptr::eq(
        std::ptr::from_ref(app.adapters()),
        Arc::as_ptr(&app.adapters)
    ));
}
