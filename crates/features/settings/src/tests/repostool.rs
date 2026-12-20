use super::ReposTool;
use prw_core::git::{Failed, MockGit};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;

fn world(name: &str, config: &Value) -> StateDir {
    let folder = std::env::temp_dir().join(format!("prw-repostool-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

fn saved(state_dir: &StateDir) -> Value {
    serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).expect("config.json")
}

fn press(state_dir: &StateDir, request: &Value) -> (u16, Value) {
    ReposTool::of(state_dir, None, Err("no gh")).press(request)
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

fn rows(view: &Value, key: &str) -> Vec<(String, String)> {
    let group = view["rules"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["key"] == json!(key))
        .unwrap_or_else(|| panic!("no group {key}: {}", view["rules"]));
    group["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["who"].as_str().unwrap().to_string(),
                r["level"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn the_view_lists_the_repos_the_groups_and_the_rules_by_kind_with_the_highest_first() {
    let state_dir = world("view", &team());
    let view = ReposTool::of(&state_dir, None, Err("no gh")).answer();
    assert_eq!(view["host"], json!("github.com"));
    assert_eq!(view["review_off"], json!(false));
    let names: Vec<_> = view["repos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["repo"].clone(), r["name"].clone(), r["on"].clone()))
        .collect();
    assert_eq!(
        names,
        [
            (json!("acme/api"), json!("api"), json!(true)),
            (json!("acme/web"), json!("web"), json!(false))
        ]
    );
    assert_eq!(
        view["groups"],
        json!([{"name": "core", "logins": ["ann", "bob"], "repos": [], "default": false}])
    );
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
    let view = ReposTool::of(&state_dir, None, Err("no gh")).answer();
    let authors = view["rules"]["groups"][1]["rows"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(
        (authors[0]["up"].clone(), authors[0]["down"].clone()),
        (json!(false), json!(true))
    );
    assert_eq!(
        (authors[1]["up"].clone(), authors[1]["down"].clone()),
        (json!(true), json!(false))
    );
}

#[test]
fn the_grid_words_each_cell_and_its_tone() {
    let state_dir = world("grid", &team());
    let grid = ReposTool::of(&state_dir, None, Err("no gh")).answer()["grid"].clone();
    let cell = &grid["cells"][0][0];
    assert!(
        cell["label"].as_str().is_some_and(|l| !l.is_empty()),
        "{cell}"
    );
    assert!(["full", "comments", "off"].contains(&cell["tone"].as_str().unwrap()));
    assert_eq!(
        grid["legend"][0],
        json!({"tone": "full", "word": "Full review"})
    );
}

#[test]
fn a_repos_switch_is_saved_at_once_and_a_taken_short_name_is_refused_under_the_repo_that_clashes() {
    let state_dir = world("repo", &team());
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "repo.set", "repo": "acme/api", "key": "auto_review", "value": "false"}),
    );
    assert_eq!((code, answer["ok"].clone()), (200, json!(true)), "{answer}");
    assert_eq!(saved(&state_dir)["repos"][0]["auto_review"], json!(false));
    assert_eq!(answer["view"]["repos"][0]["on"], json!(false));
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "repo.set", "repo": "acme/api", "key": "name", "value": "web"}),
    );
    assert_eq!(code, 400);
    assert!(
        answer["errors"]["repos.acme/web"].is_string(),
        "the check names the repo that clashes: {answer}"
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
    let (code, answer) = press(&state_dir, &json!({"do": "repo.stop", "repo": "acme/web"}));
    assert_eq!(code, 200, "{answer}");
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
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "rule.save", "who": "erin", "level": "comments"}),
    );
    assert_eq!((code, answer["ok"].clone()), (200, json!(true)), "{answer}");
    assert_eq!(
        rows(&answer["view"], "authors")[0],
        ("erin".to_string(), "comments".to_string())
    );
    let (code, answer) = press(&state_dir, &json!({"do": "rule.save", "who": "frank"}));
    assert_eq!(code, 400);
    assert!(
        answer["errors"]["rules.0"]
            .as_str()
            .is_some_and(|why| why.contains("set what it changes")),
        "{answer}"
    );
    let rules = saved(&state_dir)["rules"].as_array().unwrap().len();
    assert_eq!(rules, 4, "the refused one was not saved");
}

#[test]
fn a_blank_new_rule_is_nothing_to_save_yet() {
    let state_dir = world("rule-blank", &json!({"me": "me"}));
    let (code, answer) = press(&state_dir, &json!({"do": "rule.save"}));
    assert_eq!((code, answer["ok"].clone()), (200, json!(true)), "{answer}");
    assert!(saved(&state_dir)
        .get("rules")
        .is_none_or(|r| r == &json!([])));
}

#[test]
fn a_rule_is_changed_where_it_stands_and_dropped() {
    let state_dir = world("rule-edit", &team());
    let (_, answer) = press(
        &state_dir,
        &json!({"do": "rule.save", "n": 0, "who": "dora", "level": "comments"}),
    );
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(
        rows(&answer["view"], "authors")[0],
        ("dora".into(), "comments".into())
    );
    let (_, answer) = press(&state_dir, &json!({"do": "rule.drop", "n": 0}));
    assert_eq!(
        rows(&answer["view"], "authors"),
        [("carl".into(), "none".into())]
    );
}

#[test]
fn a_rule_moves_up_and_down_among_its_kind_and_never_past_it() {
    let state_dir = world("rule-move", &team());
    let (_, answer) = press(&state_dir, &json!({"do": "rule.move", "n": 1, "dir": "up"}));
    assert_eq!(
        rows(&answer["view"], "authors"),
        [
            ("carl".into(), "none".into()),
            ("dora".into(), "full".into())
        ]
    );
    let (code, answer) = press(&state_dir, &json!({"do": "rule.move", "n": 0, "dir": "up"}));
    assert_eq!(code, 400);
    assert_eq!(answer["message"], json!("it stands at the end of its kind"));
}

#[test]
fn a_group_renamed_takes_its_rules_with_it_and_one_a_rule_names_cannot_be_dropped() {
    let mut config = team();
    config["rules"] = json!([{"group": "core", "review_level": "full"}]);
    let state_dir = world("group", &config);
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "group.save", "was": "core", "name": "team", "logins": ["ann", "@bob", ""]}),
    );
    assert_eq!(code, 200, "{answer}");
    let now = saved(&state_dir);
    assert_eq!(now["groups"], json!({"team": ["ann", "bob"]}));
    assert_eq!(now["rules"][0]["group"], json!("team"));
    let (code, answer) = press(&state_dir, &json!({"do": "group.drop", "name": "team"}));
    assert_eq!(code, 400);
    assert!(
        answer["message"]
            .as_str()
            .unwrap()
            .contains("no group named team"),
        "{answer}"
    );
    assert_eq!(saved(&state_dir)["groups"], json!({"team": ["ann", "bob"]}));
}

#[test]
fn a_group_with_a_name_a_login_cannot_be_is_refused_under_its_key() {
    let state_dir = world("group-bad", &team());
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "group.save", "was": "", "name": "new", "logins": ["not a login!"]}),
    );
    assert_eq!(code, 400);
    assert!(answer["errors"]["groups.new"].is_string(), "{answer}");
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
    let (status, answer) = press(
        &state_dir,
        &json!({"do": "refs.add", "folder": format!("  {} ", folders[1])}),
    );
    assert_eq!(status, 200, "{answer}");
    assert_eq!(saved(&state_dir)["reference_repos"], json!(folders));
    assert_eq!(answer["view"]["refs"]["rows"].as_array().unwrap().len(), 2);
}

#[test]
fn refs_drop_removes_only_that_one() {
    let (state_dir, folders) = folders("refs-drop", 3);
    referring(&state_dir, &folders);
    let (status, answer) = press(
        &state_dir,
        &json!({"do": "refs.drop", "folder": folders[1]}),
    );
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        saved(&state_dir)["reference_repos"],
        json!([folders[0], folders[2]])
    );
}

#[test]
fn refs_add_of_a_missing_folder_is_refused() {
    let (state_dir, folders) = folders("refs-missing", 1);
    referring(&state_dir, &folders);
    let (status, answer) = press(
        &state_dir,
        &json!({"do": "refs.add", "folder": "/nowhere/at/all"}),
    );
    assert_eq!(status, 400, "{answer}");
    assert!(answer["errors"]["reference_repos"].is_string(), "{answer}");
    assert_eq!(saved(&state_dir)["reference_repos"], json!(folders));
}

#[test]
fn a_team_preset_is_opened_saved_listed_and_deleted() {
    let state_dir = world("preset", &team());
    let (code, opened) = press(&state_dir, &json!({"do": "preset.open", "how": "blank"}));
    assert_eq!(code, 200, "{opened}");
    let mut editor = opened["editor"].clone();
    assert_eq!(editor["heading"], json!("New preset"));
    editor["title"] = json!("Core");
    editor["repos"] = json!("acme/api | api");
    let (code, answer) = press(&state_dir, &json!({"do": "preset.save", "editor": editor}));
    assert_eq!(code, 200, "{answer}");
    assert_eq!(
        answer["view"]["presets"]["items"][0]["title"],
        json!("Core")
    );
    assert!(answer["view"]["presets"]["items"][0]["facts"]
        .as_str()
        .unwrap()
        .starts_with("1 repo: api"));
    let (_, copy) = press(
        &state_dir,
        &json!({"do": "preset.open", "how": "copy", "title": "Core"}),
    );
    assert_eq!(copy["editor"]["title"], json!("Core copy"));
    let (code, refused) = press(
        &state_dir,
        &json!({"do": "preset.save", "editor": {"title": "Core", "repos": "acme/api"}}),
    );
    assert_eq!(code, 400);
    assert!(
        refused["errors"].as_object().is_some_and(|e| !e.is_empty()),
        "{refused}"
    );
    assert_eq!(
        refused["editor"]["title"],
        json!("Core"),
        "the editor keeps what was typed"
    );
    let (code, answer) = press(&state_dir, &json!({"do": "preset.delete", "title": "Core"}));
    assert_eq!(code, 200, "{answer}");
    assert_eq!(answer["view"]["presets"]["items"], json!([]));
}

#[test]
fn a_press_that_is_not_one_is_refused() {
    let state_dir = world("nope", &team());
    let (code, answer) = press(&state_dir, &json!({"do": "repo.fly"}));
    assert_eq!((code, answer["ok"].clone()), (400, json!(false)));
}

#[test]
fn a_rule_not_kept_yet_has_its_levels_and_switches_on_default() {
    let state_dir = world("blank", &team());
    let blank = ReposTool::of(&state_dir, None, Err("no gh")).answer()["rules"]["blank"].clone();
    assert_eq!(
        blank["levels"][0],
        json!({"v": "", "l": "default", "on": true})
    );
    assert_eq!(blank["levels"][1]["l"], "Full review");
    assert_eq!(blank["switches"][0]["key"], "auto_approve");
    assert_eq!(
        blank["switches"][0]["choices"][1],
        json!({"v": "on", "l": "auto", "on": false})
    );
}

fn bare() -> Value {
    json!({"me": "me", "repos": [{"repo": "acme/api"}, {"repo": "acme/web"}]})
}

#[test]
fn a_detail_press_writes_only_that_key_of_that_repo() {
    let state_dir = world("detail", &bare());
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "repo.set", "repo": "acme/web", "key": "rebase_check", "value": "make test"}),
    );
    assert_eq!(code, 200, "{answer}");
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
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "repo.set", "repo": "acme/api", "key": "rebase_check", "value": "make"}),
    );
    assert_eq!(code, 200, "{answer}");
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
    let (code, answer) = press(&state_dir, &json!({"do": "repo.stop", "repo": "acme/web"}));
    assert_eq!(code, 200, "{answer}");
    assert_eq!(saved(&state_dir)["repos"], json!([first, last]));
}

#[test]
fn fetch_now_answers_500_with_the_failure_and_200_when_all_fetched() {
    let ref_world = crate::refworld::RefWorld::new("tool-fetch");
    let folder = ref_world.folder("platform");
    let config = json!({"me": "me", "repos": [{"repo": "acme/api"}], "reference_repos": [&folder]});
    fs::write(ref_world.state_dir.config(), config.to_string()).unwrap();

    let mut failing = MockGit::new();
    failing.expect_prefix().returning(|_| Ok(String::new()));
    failing
        .expect_origin_symrefs()
        .returning(|_| Err(Failed::Said("timed out".into())));
    failing.expect_default_branch().returning(|_| "main".into());
    failing.expect_resolve().returning(|_, _| None);

    let (code, answer) = ReposTool::of(&ref_world.state_dir, Some(&failing), Err("no gh"))
        .press(&json!({"do": "refs.fetch"}));
    assert_eq!(code, 500, "{answer}");
    assert_eq!(answer["ok"], json!(false));
    assert_eq!(
        answer["message"],
        json!("platform: fetch failed: timed out")
    );

    let mut good = MockGit::new();
    good.expect_prefix().returning(|_| Ok(String::new()));
    good.expect_origin_symrefs()
        .returning(|_| Ok("ref: refs/heads/main\tHEAD\n".into()));
    good.expect_fetch_ref().times(1).returning(|_, _| Ok(()));
    good.expect_remote_url().returning(|_| None);
    good.expect_resolve()
        .returning(|_, _| "11111112222222".parse().ok());

    let (code, answer) = ReposTool::of(&ref_world.state_dir, Some(&good), Err("no gh"))
        .press(&json!({"do": "refs.fetch"}));
    assert_eq!(code, 200, "{answer}");
    assert_eq!(answer["ok"], json!(true));
    assert_eq!(answer["message"], json!("fetched 1 reference repo"));
}

#[test]
fn environments_lines_save_as_a_list_and_a_bad_line_is_refused() {
    let state_dir = world("environments", &bare());
    let lines = "dev | acme/deploys | shop/dev.yaml | tag: (\\S+)\n\nstage | acme/deploys | shop/stage.yaml | tag: (\\S+)";
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "repo.set", "repo": "acme/web", "key": "environments", "value": lines}),
    );
    assert_eq!(code, 200, "{answer}");
    let kept = saved(&state_dir)["repos"][1]["environments"].clone();
    assert_eq!(kept[0]["name"], "dev", "{kept}");
    assert_eq!(kept[1]["file"], "shop/stage.yaml", "{kept}");
    assert_eq!(
        answer["view"]["repos"][1]["environments"],
        lines.replace("\n\n", "\n"),
        "{answer}"
    );

    let (code, answer) = press(
        &state_dir,
        &json!({"do": "repo.set", "repo": "acme/web", "key": "environments", "value": "dev | acme/deploys | f.yaml | tag: \\S+"}),
    );
    assert_eq!(code, 400, "{answer}");
    assert!(answer.to_string().contains("line 1"), "{answer}");
    assert_eq!(saved(&state_dir)["repos"][1]["environments"], kept);

    let (code, _) = press(
        &state_dir,
        &json!({"do": "repo.set", "repo": "acme/web", "key": "environments", "value": ""}),
    );
    assert_eq!(code, 200);
    assert!(saved(&state_dir)["repos"][1].get("environments").is_none());
}

#[test]
fn group_save_sets_repos_and_default() {
    let state_dir = world("group-repos", &team());
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "group.save", "was": "core", "name": "team", "logins": ["ann"],
            "repos": ["acme/web"], "default": true}),
    );
    assert_eq!(code, 200, "{answer}");
    let now = saved(&state_dir);
    assert_eq!(now["default_reviewer_group"], json!("team"));
    assert_eq!(now["repos"][1]["reviewer_group"], json!("team"));
    assert_eq!(
        answer["view"]["groups"],
        json!([{"name": "team", "logins": ["ann"], "repos": ["acme/web"], "default": true}])
    );
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "group.save", "was": "team", "name": "team", "logins": ["ann"],
            "repos": [], "default": false}),
    );
    assert_eq!(code, 200, "{answer}");
    let now = saved(&state_dir);
    assert_eq!(now.get("default_reviewer_group"), None, "{now}");
    assert_eq!(now["repos"][1].get("reviewer_group"), None, "{now}");
}

#[test]
fn group_save_repo_in_one_group_only() {
    let state_dir = world("group-one", &team());
    for (was, name) in [("core", "core"), ("", "web")] {
        let (code, answer) = press(
            &state_dir,
            &json!({"do": "group.save", "was": was, "name": name, "logins": ["ann"],
                "repos": ["acme/web"]}),
        );
        assert_eq!(code, 200, "{answer}");
    }
    let view = ReposTool::of(&state_dir, None, Err("no gh")).answer();
    assert_eq!(view["groups"][0]["repos"], json!([]), "{view}");
    assert_eq!(view["groups"][1]["repos"], json!(["acme/web"]), "{view}");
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
    let page = ReposTool::of(&state_dir, None, Err("no gh")).answer();
    changed_outside(&state_dir);
    let before = fs::read(state_dir.config()).unwrap();
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "rule.drop", "n": 1, "stamp": page["stamp"]}),
    );
    assert_eq!(code, 409, "{answer}");
    assert_eq!(answer["ok"], json!(false));
    assert_eq!(answer["message"], json!(CHANGED));
    assert_eq!(fs::read(state_dir.config()).unwrap(), before);
    assert_eq!(answer["view"]["stamp"], json!(stamp(&state_dir)));
    assert_ne!(answer["view"]["stamp"], page["stamp"]);
    assert_eq!(
        rows(&answer["view"], "authors").len(),
        3,
        "the view shows the new rules"
    );
}

#[test]
fn every_press_that_acts_on_the_page_is_refused_on_an_old_page() {
    let presses = [
        json!({"do": "rule.move", "n": 1, "dir": "up"}),
        json!({"do": "rule.save", "n": 0, "who": "zed", "level": "none"}),
        json!({"do": "refs.add", "folder": "/refs/billing"}),
        json!({"do": "refs.drop", "folder": "/refs/billing"}),
        json!({"do": "repo.stop", "repo": "acme/billing"}),
        json!({"do": "repo.set", "repo": "acme/billing", "key": "name", "value": "bills"}),
        json!({"do": "group.save", "was": "", "name": "core", "logins": ["ann"]}),
        json!({"do": "group.drop", "name": "core"}),
    ];
    for (at, mut press_body) in presses.into_iter().enumerate() {
        let state_dir = world(&format!("stale-each-{at}"), &two_rules_of_orders());
        let page = stamp(&state_dir);
        changed_outside(&state_dir);
        let before = fs::read(state_dir.config()).unwrap();
        press_body["stamp"] = json!(page);
        let (code, answer) = press(&state_dir, &press_body);
        assert_eq!(code, 409, "{press_body}: {answer}");
        assert_eq!(
            fs::read(state_dir.config()).unwrap(),
            before,
            "{press_body}"
        );
    }
}

#[test]
fn a_press_with_the_current_stamp_or_none_is_applied_as_before() {
    let state_dir = world("stamp-now", &two_rules_of_orders());
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "rule.drop", "n": 0, "stamp": stamp(&state_dir)}),
    );
    assert_eq!(code, 200, "{answer}");
    assert_eq!(rows(&answer["view"], "authors").len(), 1);
    let (code, answer) = press(&state_dir, &json!({"do": "rule.drop", "n": 0}));
    assert_eq!(code, 200, "{answer}");
}

#[test]
fn the_view_of_a_press_carries_the_stamp_of_the_saved_file_and_the_next_press_with_it_works() {
    let state_dir = world("stamp-chain", &two_rules_of_orders());
    let (code, first) = press(
        &state_dir,
        &json!({"do": "rule.move", "n": 1, "dir": "up", "stamp": stamp(&state_dir)}),
    );
    assert_eq!(code, 200, "{first}");
    assert_eq!(first["view"]["stamp"], json!(stamp(&state_dir)));
    let (code, second) = press(
        &state_dir,
        &json!({"do": "rule.drop", "n": 0, "stamp": first["view"]["stamp"]}),
    );
    assert_eq!(code, 200, "{second}");
}

#[test]
fn a_new_group_with_a_taken_name_never_replaces_the_group_that_has_it() {
    let state_dir = world("group-taken", &team());
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "group.save", "was": "", "name": "core", "logins": ["eve"]}),
    );
    assert_eq!(
        saved(&state_dir)["groups"],
        json!({"core": ["ann", "bob"]}),
        "{code} {}",
        answer["message"]
    );
    assert_eq!(code, 400, "{answer}");
    assert_eq!(
        answer["errors"]["groups.core"],
        json!("a group named core exists")
    );
}

#[test]
fn renaming_a_group_to_a_taken_name_is_refused_and_leaves_both_unchanged() {
    let mut cfg = team();
    cfg["groups"] = json!({"core": ["ann", "bob"], "ops": ["dan"]});
    let state_dir = world("group-rename-taken", &cfg);
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "group.save", "was": "ops", "name": "core", "logins": ["dan"]}),
    );
    assert_eq!(code, 400, "{answer}");
    assert_eq!(
        answer["errors"]["groups.core"],
        json!("a group named core exists")
    );
    assert_eq!(
        saved(&state_dir)["groups"],
        json!({"core": ["ann", "bob"], "ops": ["dan"]})
    );
}

#[test]
fn a_group_name_matching_another_by_trim_and_case_is_refused() {
    let state_dir = world("group-taken-case", &team());
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "group.save", "was": "", "name": "Core ", "logins": ["eve"]}),
    );
    assert_eq!(code, 400, "{answer}");
    assert_eq!(
        answer["errors"]["groups.Core"],
        json!("a group named Core exists")
    );
    assert_eq!(saved(&state_dir)["groups"], json!({"core": ["ann", "bob"]}));
}

#[test]
fn editing_a_group_with_its_own_name_or_renaming_to_a_free_name_saves() {
    let state_dir = world("group-edit-and-rename", &team());
    let (code, answer) = press(
        &state_dir,
        &json!({"do": "group.save", "was": "core", "name": "core", "logins": ["ann", "eve"]}),
    );
    assert_eq!(code, 200, "{answer}");
    assert_eq!(saved(&state_dir)["groups"], json!({"core": ["ann", "eve"]}));

    let (code, answer) = press(
        &state_dir,
        &json!({"do": "group.save", "was": "core", "name": "platform", "logins": ["ann", "eve"]}),
    );
    assert_eq!(code, 200, "{answer}");
    assert_eq!(
        saved(&state_dir)["groups"],
        json!({"platform": ["ann", "eve"]})
    );
}

fn pressed_while_saved(state_dir: &StateDir, request: &Value, other: (&str, &str)) {
    let (paused, paused_rx) = std::sync::mpsc::sync_channel(1);
    let (go, go_rx) = std::sync::mpsc::sync_channel(1);
    let folder = state_dir.to_path_buf();
    let request = request.clone();
    let waiter = std::thread::spawn(move || {
        let state_dir = StateDir::new(folder);
        crate::file::tests::on_next_lock(move || {
            paused.send(()).unwrap();
            go_rx.recv().unwrap();
        });
        press(&state_dir, &request)
    });
    paused_rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .unwrap();
    let done = crate::apply::Apply::of(state_dir).set(other.0, &json!(other.1), "test: other");
    assert_eq!(done["ok"], json!(true), "{done}");
    go.send(()).unwrap();
    let (code, answer) = waiter.join().unwrap();
    assert_eq!(code, 200, "{answer}");
}

#[test]
fn a_group_saved_while_a_text_is_saved_at_the_same_moment_both_stay_saved() {
    let state_dir = world("race-group-text", &team());
    pressed_while_saved(
        &state_dir,
        &json!({"do": "group.save", "was": "core", "name": "team", "logins": ["ann"],
            "repos": ["acme/web"], "default": true}),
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
        &json!({"do": "group.save", "was": "core", "name": "team", "logins": ["ann"],
            "repos": [], "default": false}),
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
    let view = ReposTool::of(&state_dir, None, Err("no gh")).answer();
    let fixed = &view["rules"]["fixed"];
    assert_eq!(
        fixed["everyone"]["source"],
        json!("Automatic review switch · Settings › Reviews")
    );
    assert!(
        !fixed.to_string().contains("Automation"),
        "rulesview fixed must not name Automation: {fixed}"
    );
    let refused = crate::effective::refused(1, 0);
    assert!(refused.contains("Settings › Reviews"), "{refused}");
    assert!(!refused.contains("Automation"), "{refused}");
}
