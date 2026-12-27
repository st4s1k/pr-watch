use super::ReposTool;
use crate::repostooltyped::ReposToolTyped;
use prw_answers::repostool::{
    Choice, Group, LegendKey, MoveDir, PresetEditor, ReposAct, ReposAnswer, ReposPress,
    ReposPressOutcome,
};
use prw_core::git::{Failed, MockGit};
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;

fn world(name: &str, config: &Value) -> StateDir {
    let folder = fresh_dir(&format!("prw-repostool-{name}"));
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

fn saved(state_dir: &StateDir) -> Value {
    serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).expect("config.json")
}

fn pressed(state_dir: &StateDir, stamp: Option<String>, act: ReposAct) -> ReposPressOutcome {
    ReposToolTyped(&ReposTool::of(state_dir, None, Err("no gh")))
        .press_typed(&ReposPress { stamp, act })
}

fn press(state_dir: &StateDir, act: ReposAct) -> ReposPressOutcome {
    pressed(state_dir, None, act)
}

fn answer(state_dir: &StateDir) -> ReposAnswer {
    ReposToolTyped(&ReposTool::of(state_dir, None, Err("no gh")))
        .answer_typed()
        .expect("repos answer")
}

fn view(outcome: &ReposPressOutcome) -> &ReposAnswer {
    outcome
        .view
        .as_ref()
        .unwrap_or_else(|| panic!("no view: {outcome:?}"))
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|one| (*one).to_string()).collect()
}

fn repo_set(repo: &str, key: &str, value: &str) -> ReposAct {
    ReposAct::RepoSet {
        repo: repo.into(),
        key: key.into(),
        value: value.into(),
    }
}

fn repo_stop(repo: &str) -> ReposAct {
    ReposAct::RepoStop { repo: repo.into() }
}

fn rule_save(n: Option<usize>, who: &str, level: &str) -> ReposAct {
    ReposAct::RuleSave {
        n,
        repo: String::new(),
        who: who.into(),
        level: level.into(),
        auto_approve: String::new(),
        suggest_conflicts: String::new(),
        investigate_checks: String::new(),
    }
}

fn rule_move(n: usize, dir: MoveDir) -> ReposAct {
    ReposAct::RuleMove { n, dir }
}

fn group_save(was: &str, name: &str, logins: &[&str], repos: &[&str], default: bool) -> ReposAct {
    ReposAct::GroupSave {
        was: was.into(),
        name: name.into(),
        logins: words(logins),
        repos: words(repos),
        default,
    }
}

fn group_drop(name: &str) -> ReposAct {
    ReposAct::GroupDrop { name: name.into() }
}

fn refs_add(folder: &str) -> ReposAct {
    ReposAct::RefsAdd {
        folder: folder.into(),
    }
}

fn refs_drop(folder: &str) -> ReposAct {
    ReposAct::RefsDrop {
        folder: folder.into(),
    }
}

fn team() -> Value {
    json!({
        "me": "me",
        "repos": [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web", "auto_review": false}],
        "groups": {"core": ["ann", "bob"]},
        "rules": [
            {"repo": "acme/api", "review_level": "comments"},
            {"author": "carl", "review_level": "none"},
            {"author": "dora", "review_level": "full"},
        ],
    })
}

fn rows(view: &ReposAnswer, key: &str) -> Vec<(String, String)> {
    let group = view
        .rules
        .groups
        .iter()
        .find(|group| group.key == key)
        .unwrap_or_else(|| panic!("no group {key}: {:?}", view.rules));
    group
        .rows
        .iter()
        .map(|row| (row.who.clone(), row.level.clone()))
        .collect()
}

fn group(name: &str, logins: &[&str], repos: &[&str], default: bool) -> Group {
    Group {
        name: name.into(),
        logins: words(logins),
        repos: words(repos),
        default,
    }
}

#[test]
fn the_view_lists_the_repos_the_groups_and_the_rules_by_kind_with_the_highest_first() {
    let state_dir = world("view", &team());
    let view = answer(&state_dir);
    assert_eq!(view.host, "github.com");
    assert!(!view.review_off);
    let names: Vec<_> = view
        .repos
        .iter()
        .map(|row| (row.repo.as_str(), row.name.as_str(), row.on))
        .collect();
    assert_eq!(
        names,
        [("acme/api", "api", true), ("acme/web", "web", false)]
    );
    assert_eq!(view.groups, [group("core", &["ann", "bob"], &[], false)]);
    assert_eq!(
        rows(&view, "authors"),
        [
            ("dora".into(), "full".into()),
            ("carl".into(), "none".into())
        ],
        "the last of its kind is on top: it wins"
    );
    assert_eq!(rows(&view, "repo"), [(String::new(), "comments".into())]);
}

#[test]
fn a_rule_moves_only_beside_a_rule_of_its_kind() {
    let state_dir = world("flags", &team());
    let view = answer(&state_dir);
    let authors = &view.rules.groups[1].rows;
    assert_eq!((authors[0].up, authors[0].down), (false, true));
    assert_eq!((authors[1].up, authors[1].down), (true, false));
}

#[test]
fn the_grid_words_each_cell_and_its_tone() {
    let state_dir = world("grid", &team());
    let grid = answer(&state_dir).grid;
    let cell = &grid.cells[0][0];
    assert!(!cell.label.is_empty(), "{cell:?}");
    assert!(["full", "comments", "off"].contains(&cell.tone.as_str()));
    assert_eq!(
        grid.legend[0],
        LegendKey {
            tone: "full".into(),
            word: "Full review".into()
        }
    );
}

#[test]
fn a_repos_switch_is_saved_at_once_and_a_taken_short_name_is_refused_under_the_repo_that_clashes() {
    let state_dir = world("repo", &team());
    let outcome = press(&state_dir, repo_set("acme/api", "auto_review", "false"));
    assert_eq!((outcome.status, outcome.ok), (200, true), "{outcome:?}");
    assert_eq!(saved(&state_dir)["repos"][0]["auto_review"], json!(false));
    assert!(!view(&outcome).repos[0].on);
    let outcome = press(&state_dir, repo_set("acme/api", "name", "web"));
    assert_eq!(outcome.status, 400);
    assert!(
        outcome.errors.contains_key("repos.acme/web"),
        "the check names the repo that clashes: {outcome:?}"
    );
    assert_eq!(
        saved(&state_dir)["repos"][0]["name"],
        json!("api"),
        "nothing was saved"
    );
}

#[test]
fn stop_watching_takes_the_repo_out_and_keeps_the_others() {
    let state_dir = world("stop", &team());
    let outcome = press(&state_dir, repo_stop("acme/web"));
    assert_eq!(outcome.status, 200, "{outcome:?}");
    assert_eq!(outcome.message, "acme/web is no longer watched.");
    let repos: Vec<_> = saved(&state_dir)["repos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["repo"].clone())
        .collect();
    assert_eq!(repos, [json!("acme/api")]);
}

#[test]
fn a_new_rule_goes_on_top_of_its_kind_and_one_that_says_nothing_is_refused_under_its_row() {
    let state_dir = world("rule-new", &team());
    let outcome = press(&state_dir, rule_save(None, "erin", "comments"));
    assert_eq!((outcome.status, outcome.ok), (200, true), "{outcome:?}");
    assert_eq!(
        rows(view(&outcome), "authors")[0],
        ("erin".to_string(), "comments".to_string())
    );
    let outcome = press(&state_dir, rule_save(None, "frank", ""));
    assert_eq!(outcome.status, 400);
    assert!(
        outcome
            .errors
            .get("rules.0")
            .is_some_and(|why| why.contains("set what it changes")),
        "{outcome:?}"
    );
    let rules = saved(&state_dir)["rules"].as_array().unwrap().len();
    assert_eq!(rules, 4, "the refused one was not saved");
}

#[test]
fn a_blank_new_rule_is_nothing_to_save_yet() {
    let state_dir = world("rule-blank", &json!({"me": "me"}));
    let outcome = press(&state_dir, rule_save(None, "", ""));
    assert_eq!((outcome.status, outcome.ok), (200, true), "{outcome:?}");
    assert_eq!(outcome.message, "Nothing to save yet.");
    assert!(saved(&state_dir)
        .get("rules")
        .is_none_or(|r| r == &json!([])));
}

#[test]
fn a_rule_is_changed_where_it_stands_and_dropped() {
    let state_dir = world("rule-edit", &team());
    let outcome = press(&state_dir, rule_save(Some(0), "dora", "comments"));
    assert!(outcome.ok, "{outcome:?}");
    assert_eq!(
        rows(view(&outcome), "authors")[0],
        ("dora".into(), "comments".into())
    );
    let outcome = press(&state_dir, ReposAct::RuleDrop { n: 0 });
    assert_eq!(outcome.message, "The rule is removed.");
    assert_eq!(
        rows(view(&outcome), "authors"),
        [("carl".into(), "none".into())]
    );
}

#[test]
fn a_rule_moves_up_and_down_among_its_kind_and_never_past_it() {
    let state_dir = world("rule-move", &team());
    let outcome = press(&state_dir, rule_move(1, MoveDir::Up));
    assert_eq!(
        rows(view(&outcome), "authors"),
        [
            ("carl".into(), "none".into()),
            ("dora".into(), "full".into())
        ]
    );
    let outcome = press(&state_dir, rule_move(0, MoveDir::Up));
    assert_eq!(outcome.status, 400);
    assert_eq!(outcome.message, "it stands at the end of its kind");
}

#[test]
fn a_group_renamed_takes_its_rules_with_it_and_one_a_rule_names_cannot_be_dropped() {
    let mut config = team();
    config["rules"] = json!([{"group": "core", "review_level": "full"}]);
    let state_dir = world("group", &config);
    let outcome = press(
        &state_dir,
        group_save("core", "team", &["ann", "@bob", ""], &[], false),
    );
    assert_eq!(outcome.status, 200, "{outcome:?}");
    let now = saved(&state_dir);
    assert_eq!(now["groups"], json!({"team": ["ann", "bob"]}));
    assert_eq!(now["rules"][0]["group"], json!("team"));
    let outcome = press(&state_dir, group_drop("team"));
    assert_eq!(outcome.status, 400);
    assert!(
        outcome.message.contains("no group named team"),
        "{outcome:?}"
    );
    assert_eq!(saved(&state_dir)["groups"], json!({"team": ["ann", "bob"]}));
}

#[test]
fn a_group_no_rule_names_is_dropped_with_its_repos_and_the_default() {
    let mut config = team();
    config["repos"][1]["reviewer_group"] = json!("core");
    config["default_reviewer_group"] = json!("core");
    let state_dir = world("group-drop", &config);
    let outcome = press(&state_dir, group_drop("core"));
    assert_eq!((outcome.status, outcome.ok), (200, true), "{outcome:?}");
    assert_eq!(outcome.message, "core is removed.");
    let now = saved(&state_dir);
    assert!(now.get("groups").is_none_or(|g| g == &json!({})), "{now}");
    assert_eq!(now["repos"][1].get("reviewer_group"), None, "{now}");
    assert_eq!(now.get("default_reviewer_group"), None, "{now}");
    assert_eq!(view(&outcome).groups, []);
}

#[test]
fn a_group_with_a_name_a_login_cannot_be_is_refused_under_its_key() {
    let state_dir = world("group-bad", &team());
    let outcome = press(
        &state_dir,
        group_save("", "new", &["not a login!"], &[], false),
    );
    assert_eq!(outcome.status, 400);
    assert!(outcome.errors.contains_key("groups.new"), "{outcome:?}");
}

fn folders(name: &str, count: usize) -> (StateDir, Vec<String>) {
    let state_dir = world(name, &team());
    let folders: Vec<String> = (0..count)
        .map(|at| {
            let folder = state_dir.config().with_file_name(format!("docs{at}"));
            fs::create_dir_all(&folder).unwrap();
            folder.display().to_string()
        })
        .collect();
    (state_dir, folders)
}

fn referring(state_dir: &StateDir, folders: &[String]) {
    let mut config = team();
    config["reference_repos"] = json!(folders);
    fs::write(state_dir.config(), config.to_string()).unwrap();
}

#[test]
fn refs_add_keeps_the_others() {
    let (state_dir, folders) = folders("refs-add", 2);
    referring(&state_dir, &folders[..1]);
    let outcome = press(&state_dir, refs_add(&format!("  {} ", folders[1])));
    assert_eq!(outcome.status, 200, "{outcome:?}");
    assert_eq!(
        outcome.message,
        format!("{} is a reference now.", folders[1])
    );
    assert_eq!(saved(&state_dir)["reference_repos"], json!(folders));
    assert_eq!(view(&outcome).refs.rows.len(), 2);
}

#[test]
fn refs_drop_removes_only_that_one() {
    let (state_dir, folders) = folders("refs-drop", 3);
    referring(&state_dir, &folders);
    let outcome = press(&state_dir, refs_drop(&folders[1]));
    assert_eq!(outcome.status, 200, "{outcome:?}");
    assert_eq!(
        outcome.message,
        format!("{} is no longer a reference.", folders[1])
    );
    assert_eq!(
        saved(&state_dir)["reference_repos"],
        json!([folders[0], folders[2]])
    );
}

#[test]
fn refs_add_and_drop_from_the_same_read_keep_both_changes() {
    let (state_dir, folders) = folders("refs-both", 3);
    referring(&state_dir, &folders[..2]);
    let raw = saved(&state_dir);
    let tool = ReposTool::of(&state_dir, None, Err("no gh"));
    tool.refs_add_typed(&raw, &folders[2]).expect("added");
    tool.refs_drop_typed(&raw, &folders[0]).expect("dropped");
    assert_eq!(
        saved(&state_dir)["reference_repos"],
        json!([folders[1], folders[2]])
    );
}

#[test]
fn refs_drop_and_add_from_the_same_read_keep_both_changes() {
    let (state_dir, folders) = folders("refs-both-turned", 3);
    referring(&state_dir, &folders[..2]);
    let raw = saved(&state_dir);
    let tool = ReposTool::of(&state_dir, None, Err("no gh"));
    tool.refs_drop_typed(&raw, &folders[0]).expect("dropped");
    tool.refs_add_typed(&raw, &folders[2]).expect("added");
    assert_eq!(
        saved(&state_dir)["reference_repos"],
        json!([folders[1], folders[2]])
    );
}

#[test]
fn refs_add_of_a_missing_folder_is_refused() {
    let (state_dir, folders) = folders("refs-missing", 1);
    referring(&state_dir, &folders);
    let outcome = press(&state_dir, refs_add("/nowhere/at/all"));
    assert_eq!(outcome.status, 400, "{outcome:?}");
    assert!(
        outcome.errors.contains_key("reference_repos"),
        "{outcome:?}"
    );
    assert_eq!(saved(&state_dir)["reference_repos"], json!(folders));
}

fn preset_open(how: &str, title: &str) -> ReposAct {
    ReposAct::PresetOpen {
        how: how.into(),
        title: title.into(),
    }
}

#[test]
fn a_team_preset_is_opened_saved_listed_and_deleted() {
    let state_dir = world("preset", &team());
    let opened = press(&state_dir, preset_open("blank", ""));
    assert_eq!(opened.status, 200, "{opened:?}");
    let mut editor = opened.editor.clone().expect("an editor");
    assert_eq!(editor.heading, "New preset");
    editor.title = "Core".into();
    editor.repos = "acme/api | api".into();
    let outcome = press(&state_dir, ReposAct::PresetSave { editor });
    assert_eq!(outcome.status, 200, "{outcome:?}");
    let items = &view(&outcome).presets.items;
    assert_eq!(items[0].title, "Core");
    assert!(items[0].facts.starts_with("1 repo: api"), "{items:?}");
    let copy = press(&state_dir, preset_open("copy", "Core"));
    assert_eq!(copy.editor.expect("an editor").title, "Core copy");
    let refused = press(
        &state_dir,
        ReposAct::PresetSave {
            editor: PresetEditor {
                title: "Core".into(),
                repos: "acme/api".into(),
                ..PresetEditor::default()
            },
        },
    );
    assert_eq!(refused.status, 400);
    assert!(!refused.errors.is_empty(), "{refused:?}");
    assert_eq!(
        refused.editor.expect("an editor").title,
        "Core",
        "the editor keeps what was typed"
    );
    let outcome = press(
        &state_dir,
        ReposAct::PresetDelete {
            title: "Core".into(),
        },
    );
    assert_eq!(outcome.status, 200, "{outcome:?}");
    assert_eq!(view(&outcome).presets.items, []);
}

#[test]
fn opening_a_preset_that_is_not_kept_answers_404() {
    let state_dir = world("preset-none", &team());
    let outcome = press(&state_dir, preset_open("edit", "Nobody"));
    assert_eq!((outcome.status, outcome.ok), (404, false), "{outcome:?}");
    assert_eq!(outcome.message, "No such preset.");
    assert_eq!(outcome.editor, None);
}

#[test]
fn using_a_team_preset_without_github_is_refused_and_saves_nothing() {
    let state_dir = world("preset-use-no-gh", &json!({"me": "me"}));
    let opened = press(&state_dir, preset_open("blank", ""));
    let mut editor = opened.editor.expect("an editor");
    editor.title = "Core".into();
    editor.repos = "acme/api | api".into();
    assert_eq!(
        press(&state_dir, ReposAct::PresetSave { editor }).status,
        200
    );
    let outcome = press(
        &state_dir,
        ReposAct::PresetUse {
            title: "Core".into(),
        },
    );
    assert_eq!((outcome.status, outcome.ok), (400, false), "{outcome:?}");
    assert!(outcome.errors.contains_key("repos.0"), "{outcome:?}");
    assert_eq!(saved(&state_dir).get("repos"), None);
}

#[test]
fn a_rule_not_kept_yet_has_its_levels_and_switches_on_default() {
    let state_dir = world("blank", &team());
    let blank = answer(&state_dir).rules.blank;
    assert_eq!(
        blank.levels[0],
        Choice {
            v: String::new(),
            l: "default".into(),
            on: true
        }
    );
    assert_eq!(blank.levels[1].l, "Full review");
    assert_eq!(blank.switches[0].key, "auto_approve");
    assert_eq!(
        blank.switches[0].choices[1],
        Choice {
            v: "on".into(),
            l: "auto".into(),
            on: false
        }
    );
}

fn bare() -> Value {
    json!({"me": "me", "repos": [{"repo": "acme/api"}, {"repo": "acme/web"}]})
}

#[test]
fn a_detail_press_writes_only_that_key_of_that_repo() {
    let state_dir = world("detail", &bare());
    let outcome = press(
        &state_dir,
        repo_set("acme/web", "rebase_check", "make test"),
    );
    assert_eq!(outcome.status, 200, "{outcome:?}");
    let repos = saved(&state_dir)["repos"].clone();
    assert_eq!(repos[0], json!({"repo": "acme/api"}));
    assert_eq!(
        repos[1],
        json!({"repo": "acme/web", "auto_rebase": {"check": "make test"}})
    );
}

#[test]
fn a_press_after_the_sidebar_keeps_its_switch_and_writes_no_name() {
    let state_dir = world("sidebar", &bare());
    let sidebar = crate::actions::Press {
        state_dir: &state_dir,
        by: "test: sidebar".into(),
    };
    assert!(sidebar.switch("repo-auto-review-off", "acme/api").is_some());
    let outcome = press(&state_dir, repo_set("acme/api", "rebase_check", "make"));
    assert_eq!(outcome.status, 200, "{outcome:?}");
    let entry = saved(&state_dir)["repos"][0].clone();
    assert_eq!(entry["auto_review"], json!(false));
    assert!(entry.get("name").is_none(), "{entry}");
}

#[test]
fn stop_watching_leaves_the_other_entries_as_they_were() {
    let first = json!({"repo": "acme/api", "name": "api"});
    let last = json!({"repo": "acme/ops", "auto_rebase": {"check": "make"}});
    let config = json!({"me": "me", "repos": [first, {"repo": "acme/web"}, last]});
    let state_dir = world("stop-others", &config);
    let outcome = press(&state_dir, repo_stop("acme/web"));
    assert_eq!(outcome.status, 200, "{outcome:?}");
    assert_eq!(saved(&state_dir)["repos"], json!([first, last]));
}

#[test]
fn fetch_now_answers_500_with_the_failure_and_200_when_all_fetched() {
    let ref_world = crate::refworld::RefWorld::new("tool-fetch");
    let folder = ref_world.folder("platform");
    let config = json!({"me": "me", "repos": [{"repo": "acme/api"}], "reference_repos": [&folder]});
    fs::write(ref_world.state_dir.config(), config.to_string()).unwrap();
    let fetch = ReposPress {
        stamp: None,
        act: ReposAct::RefsFetch,
    };

    let mut failing = MockGit::new();
    failing.expect_prefix().returning(|_| Ok(String::new()));
    failing
        .expect_origin_symrefs()
        .returning(|_| Err(Failed::Said("timed out".into())));
    failing.expect_default_branch().returning(|_| "main".into());
    failing.expect_resolve().returning(|_, _| None);

    let outcome = ReposToolTyped(&ReposTool::of(
        &ref_world.state_dir,
        Some(&failing),
        Err("no gh"),
    ))
    .press_typed(&fetch);
    assert_eq!((outcome.status, outcome.ok), (500, false), "{outcome:?}");
    assert_eq!(outcome.message, "platform: fetch failed: timed out");

    let mut good = MockGit::new();
    good.expect_prefix().returning(|_| Ok(String::new()));
    good.expect_origin_symrefs()
        .returning(|_| Ok("ref: refs/heads/main\tHEAD\n".into()));
    good.expect_fetch_ref().times(1).returning(|_, _| Ok(()));
    good.expect_remote_url().returning(|_| None);
    good.expect_resolve()
        .returning(|_, _| "11111112222222".parse().ok());

    let outcome = ReposToolTyped(&ReposTool::of(
        &ref_world.state_dir,
        Some(&good),
        Err("no gh"),
    ))
    .press_typed(&fetch);
    assert_eq!((outcome.status, outcome.ok), (200, true), "{outcome:?}");
    assert_eq!(outcome.message, "fetched 1 reference repo");
}

#[test]
fn environments_lines_save_as_a_list_and_a_bad_line_is_refused() {
    let state_dir = world("environments", &bare());
    let lines = "dev | acme/deploys | shop/dev.yaml | tag: (\\S+)\n\nstage | acme/deploys | shop/stage.yaml | tag: (\\S+)";
    let outcome = press(&state_dir, repo_set("acme/web", "environments", lines));
    assert_eq!(outcome.status, 200, "{outcome:?}");
    let kept = saved(&state_dir)["repos"][1]["environments"].clone();
    assert_eq!(kept[0]["name"], "dev", "{kept}");
    assert_eq!(kept[1]["file"], "shop/stage.yaml", "{kept}");
    assert_eq!(
        view(&outcome).repos[1].environments,
        lines.replace("\n\n", "\n"),
        "{outcome:?}"
    );

    let outcome = press(
        &state_dir,
        repo_set(
            "acme/web",
            "environments",
            "dev | acme/deploys | f.yaml | tag: \\S+",
        ),
    );
    assert_eq!(outcome.status, 400, "{outcome:?}");
    assert!(outcome.message.starts_with("line 1"), "{outcome:?}");
    assert_eq!(saved(&state_dir)["repos"][1]["environments"], kept);

    let outcome = press(&state_dir, repo_set("acme/web", "environments", ""));
    assert_eq!(outcome.status, 200);
    assert!(saved(&state_dir)["repos"][1].get("environments").is_none());
}

#[test]
fn group_save_sets_repos_and_default() {
    let state_dir = world("group-repos", &team());
    let outcome = press(
        &state_dir,
        group_save("core", "team", &["ann"], &["acme/web"], true),
    );
    assert_eq!(outcome.status, 200, "{outcome:?}");
    let now = saved(&state_dir);
    assert_eq!(now["default_reviewer_group"], json!("team"));
    assert_eq!(now["repos"][1]["reviewer_group"], json!("team"));
    assert_eq!(
        view(&outcome).groups,
        [group("team", &["ann"], &["acme/web"], true)]
    );
    let outcome = press(&state_dir, group_save("team", "team", &["ann"], &[], false));
    assert_eq!(outcome.status, 200, "{outcome:?}");
    let now = saved(&state_dir);
    assert_eq!(now.get("default_reviewer_group"), None, "{now}");
    assert_eq!(now["repos"][1].get("reviewer_group"), None, "{now}");
}

#[test]
fn group_save_repo_in_one_group_only() {
    let state_dir = world("group-one", &team());
    for (was, name) in [("core", "core"), ("", "web")] {
        let outcome = press(
            &state_dir,
            group_save(was, name, &["ann"], &["acme/web"], false),
        );
        assert_eq!(outcome.status, 200, "{outcome:?}");
    }
    let view = answer(&state_dir);
    assert!(view.groups[0].repos.is_empty(), "{:?}", view.groups);
    assert_eq!(view.groups[1].repos, ["acme/web"], "{:?}", view.groups);
}

fn stamp(state_dir: &StateDir) -> String {
    crate::file::ConfigFile::of(state_dir).stamp()
}

fn two_rules_of_orders() -> Value {
    json!({
        "me": "me",
        "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing"}],
        "rules": [
            {"author": "carl", "review_level": "none"},
            {"author": "dora", "review_level": "full"},
        ],
    })
}

fn changed_outside(state_dir: &StateDir) {
    let mut now = saved(state_dir);
    now["rules"] = json!([
        {"author": "ivy", "review_level": "full"},
        {"author": "carl", "review_level": "none"},
        {"author": "dora", "review_level": "full"},
    ]);
    now["reference_repos"] = json!(["/refs/billing"]);
    fs::write(state_dir.config(), now.to_string()).unwrap();
}

const CHANGED: &str = "Settings changed outside this window. Showing the new values; try again.";

#[test]
fn a_drop_made_on_an_old_page_is_refused_and_the_file_stays_as_the_outside_change_left_it() {
    let state_dir = world("stale-drop", &two_rules_of_orders());
    let page = answer(&state_dir);
    changed_outside(&state_dir);
    let before = fs::read(state_dir.config()).unwrap();
    let outcome = pressed(
        &state_dir,
        Some(page.stamp.clone()),
        ReposAct::RuleDrop { n: 1 },
    );
    assert_eq!((outcome.status, outcome.ok), (409, false), "{outcome:?}");
    assert_eq!(outcome.message, CHANGED);
    assert_eq!(fs::read(state_dir.config()).unwrap(), before);
    let now = view(&outcome);
    assert_eq!(now.stamp, stamp(&state_dir));
    assert_ne!(now.stamp, page.stamp);
    assert_eq!(
        rows(now, "authors").len(),
        3,
        "the view shows the new rules"
    );
}

#[test]
fn every_press_that_acts_on_the_page_is_refused_on_an_old_page() {
    let presses = [
        rule_move(1, MoveDir::Up),
        rule_save(Some(0), "zed", "none"),
        ReposAct::RuleDrop { n: 0 },
        refs_add("/refs/billing"),
        refs_drop("/refs/billing"),
        repo_stop("acme/billing"),
        repo_set("acme/billing", "name", "bills"),
        group_save("", "core", &["ann"], &[], false),
        group_drop("core"),
    ];
    for (at, act) in presses.into_iter().enumerate() {
        let state_dir = world(&format!("stale-each-{at}"), &two_rules_of_orders());
        let page = stamp(&state_dir);
        changed_outside(&state_dir);
        let before = fs::read(state_dir.config()).unwrap();
        let outcome = pressed(&state_dir, Some(page), act.clone());
        assert_eq!(outcome.status, 409, "{act:?}: {outcome:?}");
        assert_eq!(fs::read(state_dir.config()).unwrap(), before, "{act:?}");
    }
}

#[test]
fn a_press_with_the_current_stamp_or_none_is_applied_as_before() {
    let state_dir = world("stamp-now", &two_rules_of_orders());
    let outcome = pressed(
        &state_dir,
        Some(stamp(&state_dir)),
        ReposAct::RuleDrop { n: 0 },
    );
    assert_eq!(outcome.status, 200, "{outcome:?}");
    assert_eq!(rows(view(&outcome), "authors").len(), 1);
    let outcome = press(&state_dir, ReposAct::RuleDrop { n: 0 });
    assert_eq!(outcome.status, 200, "{outcome:?}");
}

#[test]
fn the_view_of_a_press_carries_the_stamp_of_the_saved_file_and_the_next_press_with_it_works() {
    let state_dir = world("stamp-chain", &two_rules_of_orders());
    let first = pressed(
        &state_dir,
        Some(stamp(&state_dir)),
        rule_move(1, MoveDir::Up),
    );
    assert_eq!(first.status, 200, "{first:?}");
    assert_eq!(view(&first).stamp, stamp(&state_dir));
    let second = pressed(
        &state_dir,
        Some(view(&first).stamp.clone()),
        ReposAct::RuleDrop { n: 0 },
    );
    assert_eq!(second.status, 200, "{second:?}");
}

#[test]
fn a_new_group_with_a_taken_name_never_replaces_the_group_that_has_it() {
    let state_dir = world("group-taken", &team());
    let outcome = press(&state_dir, group_save("", "core", &["eve"], &[], false));
    assert_eq!(
        saved(&state_dir)["groups"],
        json!({"core": ["ann", "bob"]}),
        "{} {}",
        outcome.status,
        outcome.message
    );
    assert_eq!(outcome.status, 400, "{outcome:?}");
    assert_eq!(
        outcome.errors.get("groups.core").map(String::as_str),
        Some("a group named core exists")
    );
}

#[test]
fn renaming_a_group_to_a_taken_name_is_refused_and_leaves_both_unchanged() {
    let mut cfg = team();
    cfg["groups"] = json!({"core": ["ann", "bob"], "ops": ["dan"]});
    let state_dir = world("group-rename-taken", &cfg);
    let outcome = press(&state_dir, group_save("ops", "core", &["dan"], &[], false));
    assert_eq!(outcome.status, 400, "{outcome:?}");
    assert_eq!(
        outcome.errors.get("groups.core").map(String::as_str),
        Some("a group named core exists")
    );
    assert_eq!(
        saved(&state_dir)["groups"],
        json!({"core": ["ann", "bob"], "ops": ["dan"]})
    );
}

#[test]
fn a_group_name_matching_another_by_trim_and_case_is_refused() {
    let state_dir = world("group-taken-case", &team());
    let outcome = press(&state_dir, group_save("", "Core ", &["eve"], &[], false));
    assert_eq!(outcome.status, 400, "{outcome:?}");
    assert_eq!(
        outcome.errors.get("groups.Core").map(String::as_str),
        Some("a group named Core exists")
    );
    assert_eq!(saved(&state_dir)["groups"], json!({"core": ["ann", "bob"]}));
}

#[test]
fn editing_a_group_with_its_own_name_or_renaming_to_a_free_name_saves() {
    let state_dir = world("group-edit-and-rename", &team());
    let outcome = press(
        &state_dir,
        group_save("core", "core", &["ann", "eve"], &[], false),
    );
    assert_eq!(outcome.status, 200, "{outcome:?}");
    assert_eq!(saved(&state_dir)["groups"], json!({"core": ["ann", "eve"]}));

    let outcome = press(
        &state_dir,
        group_save("core", "platform", &["ann", "eve"], &[], false),
    );
    assert_eq!(outcome.status, 200, "{outcome:?}");
    assert_eq!(
        saved(&state_dir)["groups"],
        json!({"platform": ["ann", "eve"]})
    );
}

fn pressed_while_saved(state_dir: &StateDir, act: &ReposAct, other: (&str, &str)) {
    let (paused, paused_rx) = std::sync::mpsc::sync_channel(1);
    let (go, go_rx) = std::sync::mpsc::sync_channel(1);
    let folder = state_dir.to_path_buf();
    let act = act.clone();
    let waiter = std::thread::spawn(move || {
        let state_dir = StateDir::new(folder);
        crate::file::tests::on_next_lock(move || {
            paused.send(()).unwrap();
            go_rx.recv().unwrap();
        });
        press(&state_dir, act)
    });
    paused_rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .unwrap();
    let done = crate::apply::Apply::of(state_dir).set(other.0, &json!(other.1), "test: other");
    assert_eq!(done["ok"], json!(true), "{done}");
    go.send(()).unwrap();
    let outcome = waiter.join().unwrap();
    assert_eq!(outcome.status, 200, "{outcome:?}");
}

#[test]
fn a_group_saved_while_a_text_is_saved_at_the_same_moment_both_stay_saved() {
    let state_dir = world("race-group-text", &team());
    pressed_while_saved(
        &state_dir,
        &group_save("core", "team", &["ann"], &["acme/web"], true),
        ("jira_team", "platform"),
    );
    let now = saved(&state_dir);
    assert_eq!(now["repos"][1]["reviewer_group"], json!("team"), "{now}");
    assert_eq!(now["jira_team"], json!("platform"), "{now}");
}

#[test]
fn a_group_saved_while_a_usage_key_is_saved_at_the_same_moment_both_stay_saved() {
    let state_dir = world("race-group-usage", &team());
    pressed_while_saved(
        &state_dir,
        &group_save("core", "team", &["ann"], &[], false),
        ("usage.window", "5"),
    );
    let now = saved(&state_dir);
    assert_eq!(now["groups"], json!({"team": ["ann"]}), "{now}");
    assert_eq!(now["usage"]["window"], json!(5), "{now}");
}

#[test]
fn a_group_saved_from_a_page_read_before_another_save_keeps_that_save() {
    let state_dir = world("race-read-gap", &team());
    let (_, read) = crate::file::ConfigFile::of(&state_dir).read_or_empty_stamped();
    let done =
        crate::apply::Apply::of(&state_dir).set("jira_team", &json!("platform"), "test: other");
    assert_eq!(done["ok"], json!(true), "{done}");
    let done = ReposTool::of(&state_dir, None, Err("no gh")).group_save_typed(
        &read,
        "core",
        "team",
        &["ann".to_string()],
        None,
        None,
    );
    assert!(done.is_ok(), "{done:?}");
    let now = saved(&state_dir);
    assert_eq!(now["groups"], json!({"team": ["ann"]}), "{now}");
    assert_eq!(now["jira_team"], json!("platform"), "{now}");
}

#[test]
fn rules_sources_name_settings_reviews_and_never_automation() {
    let config = json!({
        "repos": [{"repo": "acme/api", "name": "api"}],
        "rules": [{"repo": "api", "review_level": "full"}]
    });
    let table = crate::effective::table(&config);
    assert_eq!(
        table["rules"][0]["defaults"]["auto_approve"]["from"],
        json!("Settings › Reviews")
    );
    assert!(
        !table.to_string().contains("Automation"),
        "effective::table must not name Automation: {table}"
    );
    let state_dir = world("rules-sources", &config);
    let fixed = answer(&state_dir).rules.fixed;
    assert_eq!(
        fixed.everyone.source,
        "Auto review switch · Settings › Reviews"
    );
    let words = serde_json::to_string(&fixed).unwrap();
    assert!(
        !words.contains("Automation"),
        "rulesview fixed must not name Automation: {words}"
    );
    let refused = crate::effective::refused(1, 0);
    assert!(refused.contains("Settings › Reviews"), "{refused}");
    assert!(!refused.contains("Automation"), "{refused}");
}

#[test]
fn a_repo_moved_to_a_host_not_signed_in_saves_with_a_sign_in_hint() {
    let state_dir = world("ghe-unsigned", &team());
    let mut account = prw_core::githost::MockGitHost::new();
    account.expect_quick_login().returning(|_| Ok(None));
    account.expect_unreadable().never();
    let press_with = |act| {
        ReposToolTyped(&ReposTool::of(&state_dir, None, Ok(&account)))
            .press_typed(&ReposPress { stamp: None, act })
    };

    let moved = press_with(repo_set("acme/api", "host", "ghe.example.com"));
    assert_eq!((moved.status, moved.ok), (200, true), "{moved:?}");
    assert!(
        moved.message.contains("not signed in on ghe.example.com"),
        "{moved:?}"
    );
    assert!(prw_core::config::Settings::from(saved(&state_dir))
        .hosts()
        .contains(&"ghe.example.com".to_string()));

    let opened = press_with(preset_open("blank", ""));
    let mut editor = opened.editor.expect("an editor");
    editor.title = "GheTeam".into();
    editor.host = "ghe.preset.example".into();
    editor.repos = "acme/web | web".into();
    assert_eq!(press_with(ReposAct::PresetSave { editor }).status, 200);

    let used = press_with(ReposAct::PresetUse {
        title: "GheTeam".into(),
    });
    assert_eq!((used.status, used.ok), (200, true), "{used:?}");
    assert!(
        used.message.contains("not signed in on ghe.preset.example"),
        "{used:?}"
    );
    assert!(prw_core::config::Settings::from(saved(&state_dir))
        .hosts()
        .contains(&"ghe.preset.example".to_string()));
}
