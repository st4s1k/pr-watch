use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View};
use super::world::World;
use crate::common::scrolled_click;
use crate::common::watching::{CLAUDE_WORLD, REPOS_WORLD};
use prw_window::pane::Pane;
use prw_window::settings::{ReposTab, Section};

const REPOS: World = World::of(REPOS_WORLD, &["/repos"]).named_apart("/repos", "repo");
const RULES: World = World::of(REPOS_WORLD, &["/rules/groups/1/rows"]);
const PRESETS: World = World::of(REPOS_WORLD, &["/groups", "/presets/items"]);
const PROVIDER: World = World::of(CLAUDE_WORLD, &["/instructions/items"]);

fn repos_rules(name: &'static str, tab: ReposTab, world: World) -> View {
    View::of(name, Pane::Settings)
        .answering("/api/settings/repos", world)
        .set_up(move |app| {
            app.open_setting(Section::ReposRules);
            app.state.settings.repos_tab = tab;
        })
}

const KNOWN: &[Known] = &[
    Known::runs_out("rules", Fill::Long, 480, "Approval"),
    Known::runs_out("rules", Fill::Long, 480, "Author"),
    Known::runs_out(
        "rules",
        Fill::Long,
        480,
        "Authors so that every order, refund and reminder",
    ),
    Known::runs_out(
        "rules",
        Fill::Long,
        480,
        "Grey values are the default: they come from the ",
    ),
    Known::runs_out("rules", Fill::Long, 480, "Groups & presets"),
    Known::runs_out(
        "rules",
        Fill::Long,
        480,
        "Override review level and switches per repo or a",
    ),
    Known::runs_out(
        "rules",
        Fill::Long,
        480,
        "Repo + author so that every order, refund and re",
    ),
    Known::runs_out(
        "rules",
        Fill::Long,
        480,
        "The repos you watch, review rules, groups, and t",
    ),
    Known::runs_out("rules", Fill::Long, 480, "auto"),
    Known::runs_out("rules", Fill::Long, 480, "carl"),
    Known::runs_out("rules", Fill::Long, 480, "core"),
    Known::runs_out("rules", Fill::Long, 480, "dora"),
    Known::runs_out("rules", Fill::Long, 480, "manual"),
    Known::runs_out(
        "rules",
        Fill::Long,
        700,
        "Authors so that every order, refund and reminder",
    ),
    Known::runs_out(
        "rules",
        Fill::Long,
        700,
        "Grey values are the default: they come from the ",
    ),
    Known::runs_out(
        "rules",
        Fill::Long,
        700,
        "Override review level and switches per repo or a",
    ),
    Known::runs_out(
        "rules",
        Fill::Long,
        700,
        "Repo + author so that every order, refund and re",
    ),
    Known::runs_out("rules", Fill::Long, 700, "Repo"),
    Known::runs_out("rules", Fill::Long, 700, "Repos & rules"),
    Known::runs_out("rules", Fill::Long, 700, "Repos"),
    Known::runs_out("rules", Fill::Long, 700, "Rules"),
    Known::runs_out("rules", Fill::Long, 700, "Search settings"),
    Known::runs_out(
        "rules",
        Fill::Long,
        700,
        "The repos you watch, review rules, groups, and t",
    ),
    Known::runs_out("rules", Fill::Long, 700, "any repo"),
    Known::runs_out("rules", Fill::Long, 700, "‹ Settings"),
];

pub fn group() -> Group {
    Group {
        name: "rules",
        views: vec![
            repos_rules("repos", ReposTab::Repos, REPOS),
            repos_rules("rules", ReposTab::Rules, RULES),
            repos_rules("new-rule", ReposTab::Rules, RULES)
                .fills(&[Fill::Full])
                .then(|window| scrolled_click(window, "+ Add rule")),
            repos_rules("presets", ReposTab::GroupsPresets, PRESETS),
            View::of("ai-provider", Pane::Settings)
                .answering("/api/settings/ai-provider", PROVIDER)
                .set_up(|app| app.open_setting(Section::Claude)),
        ],
        known: KNOWN,
    }
}

#[test]
fn full_views_keep_their_texts_apart() {
    group().check(Fill::Full);
}

#[test]
fn empty_views_keep_their_texts_apart() {
    group().check(Fill::Empty);
}

#[test]
fn long_views_keep_their_texts_apart() {
    group().check(Fill::Long);
}
