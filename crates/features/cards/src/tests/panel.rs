use prw_answers::errors::Summary;
use prw_answers::panel::{Badge, IconLook, PanelAnswer, PanelTone};
use prw_answers::updates::UpdateStatus;
use prw_answers::watcher::{HealthKind, WatcherAfterHours, WatcherHealth, WatcherPaused};
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use super::Panel;
use crate::minestate::{Colour, Kind, MineState};
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;
use crate::section::Section;
use crate::seeded::Seeded;
use crate::tag::Tag;
use crate::teammate::{RepoState, TeammateCard};

fn now() -> i64 {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn at(stamp: &str) -> i64 {
    clock::parse(stamp).unwrap()
}

struct World {
    header: PageHeader,
    repos: Vec<RepoState>,
    my_prs: Vec<OwnCard>,
    update: UpdateStatus,
}

fn pr(number: u64, turn: &str) -> TeammateCard {
    let (tag, needs) = match turn {
        "me" => (Some(Tag::AsksYou), true),
        "ready" => (Some(Tag::ReadyToApprove), true),
        "reviewing" => (Some(Tag::Reviewing), false),
        "queued" => (Some(Tag::Queued), false),
        _ => (Some(Tag::ChangesAsked), false),
    };
    TeammateCard {
        number: PrNumber::new(number),
        title: format!("PR {number}"),
        url: format!("https://github.com/acme/api/pull/{number}"),
        section: Section::InReview,
        tag,
        needs_you: needs,
        can_move: true,
        reason: "waits".into(),
        active_at: clock::parse("2026-11-23T10:00:00Z"),
        lines: u32::try_from(number * 10).unwrap_or(u32::MAX),
        ..TeammateCard::calm()
    }
}

fn mine(number: u32, needs: bool) -> OwnCard {
    OwnCard {
        repo: "api".into(),
        number: PrNumber::new(u64::from(number)),
        title: format!("Mine {number}"),
        url: format!("https://github.com/acme/api/pull/{number}"),
        active_at: clock::parse("2026-11-23T10:00:00Z"),
        mine_state: Some(MineState {
            kind: Kind::Waiting,
            needs,
            word: "waiting".into(),
            colour: Colour::Grey,
            rank: 5,
            ..MineState::default()
        }),
        ..OwnCard::calm()
    }
}

fn state(prs: &[TeammateCard], my: &[OwnCard]) -> World {
    let mut header = PageHeader::calm();
    header.watcher.last_finished = Some(at("2026-11-23T11:58:00Z"));
    header.errors = Some(Summary {
        open: 0,
        worst: None,
    });
    World {
        header,
        repos: vec![RepoState {
            name: "api".into(),
            prs: prs.to_vec(),
            ..RepoState::default()
        }],
        my_prs: my.to_vec(),
        update: UpdateStatus::default(),
    }
}

fn typed(world: &World, now: i64) -> PanelAnswer {
    Panel::of_typed(
        &world.header,
        &world.repos,
        &world.my_prs,
        &world.update,
        now,
        true,
    )
}

fn of(world: &World, now: i64) -> Value {
    serde_json::to_value(typed(world, now)).unwrap()
}

fn tile<'a>(panel: &'a Value, id: &str) -> &'a Value {
    panel["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tile| tile["id"] == id)
        .unwrap()
}

#[test]
fn the_count_is_your_turn_and_what_needs_your_call() {
    let prs = vec![pr(1, "me"), pr(2, "me"), pr(3, "ready"), pr(4, "author")];
    let panel = typed(&state(&prs, &[mine(9, true), mine(10, false)]), now());
    assert_eq!(panel.your_turn, 3, "Ready needs you too");
    assert_eq!(panel.needs_you, 1);
    assert_eq!(panel.count, 4);
    assert_eq!(panel.line, "1 needs your call · 3 PRs need you");
    assert_eq!(
        panel.panel_line, "1 needs your call",
        "the tile says needs you"
    );
}

#[test]
fn the_line_says_when_nothing_waits_or_it_is_not_set_up() {
    let panel = typed(&state(&[pr(1, "author")], &[]), now());
    assert_eq!(panel.count, 0);
    assert_eq!(panel.line, "Nothing waits for you");

    let mut fresh = state(&[], &[]);
    fresh.header.configured = false;
    assert_eq!(typed(&fresh, now()).line, "Not set up yet");

    let one = typed(
        &state(&[pr(1, "me")], &[mine(2, true), mine(3, true)]),
        now(),
    );
    assert_eq!(one.line, "2 need your call · 1 PR needs you");
}

#[test]
fn the_icon_look_is_a_badge_a_dot_and_grey() {
    let quiet = typed(&state(&[], &[]), now());
    assert_eq!(
        quiet.look,
        IconLook {
            badge: None,
            dot: false,
            grey: false
        }
    );

    let mut off = state(&[], &[]);
    off.header.watcher.off_since = Some(at("2026-11-23T10:00:00Z"));
    let look = &typed(&off, now()).look;
    assert_eq!(
        look.badge,
        Some(Badge::Off),
        "shut down: the red power badge"
    );
    assert!(look.grey);

    let mut manual = state(&[], &[]);
    manual.header.watcher.manual = true;
    let look = &typed(&manual, now()).look;
    assert!(look.grey, "Manual only greys it");
    assert!(look.badge.is_none());

    let mut paused = state(&[], &[]);
    paused.header.watcher.paused = Some(WatcherPaused {
        since: at("2026-11-23T10:00:00Z"),
        text: "no network".into(),
        ..WatcherPaused::default()
    });
    assert!(typed(&paused, now()).look.grey);

    let mut critical = state(&[], &[]);
    critical.header.errors = Some(Summary {
        open: 1,
        worst: Some("critical".into()),
    });
    let look = &typed(&critical, now()).look;
    assert!(look.dot, "a critical error: the red mark");
    assert!(!look.grey);

    let mut minor = state(&[], &[]);
    minor.header.errors = Some(Summary {
        open: 2,
        worst: Some("warning".into()),
    });
    assert!(!typed(&minor, now()).look.dot);
}

#[test]
fn the_tip_names_the_state_in_full() {
    let mut off = state(&[], &[]);
    off.header.watcher.off_since = Some(at("2026-11-23T10:00:00Z"));
    let tip = typed(&off, now()).tip;
    assert!(tip.starts_with("PR Watch: shut down since "), "{tip}");

    let mut manual = state(&[pr(1, "me")], &[]);
    manual.header.watcher.manual = true;
    manual.header.errors = Some(Summary {
        open: 1,
        worst: Some("critical".into()),
    });
    assert_eq!(
        typed(&manual, now()).tip,
        "PR Watch: 1 PR needs you · Manual · a critical error: see Errors"
    );
}

#[test]
fn the_state_words_are_short() {
    let words = |panel: &PanelAnswer| panel.state.text.clone();
    assert_eq!(words(&typed(&state(&[], &[]), now())), "2 min ago");

    let mut never = state(&[], &[]);
    never.header.watcher.last_finished = None;
    assert_eq!(words(&typed(&never, now())), "no check yet");

    let mut checking = state(&[], &[]);
    checking.header.watcher.checking = true;
    assert_eq!(words(&typed(&checking, now())), "Checking");

    let mut down = state(&[], &[]);
    down.header.health = WatcherHealth {
        level: PanelTone::Amber,
        kind: HealthKind::Down,
        text: "Can't reach GitHub · VPN?".into(),
        since: None,
        detail: String::new(),
    };
    let panel = typed(&down, now());
    assert_eq!(words(&panel), "Can't reach GitHub · VPN?");
    assert_eq!(panel.state.tone, PanelTone::Amber);

    let mut off = state(&[], &[]);
    off.header.watcher.off_since = Some(at("2026-11-23T10:00:00Z"));
    let panel = typed(&off, now());
    assert_eq!(words(&panel), "Shut down");
    assert!(panel.state.off);
    assert!(panel.state.since.is_some());
}

#[test]
fn four_tiles_count_and_list_their_rows() {
    let prs = vec![
        pr(1, "me"),
        pr(2, "ready"),
        pr(3, "reviewing"),
        pr(4, "queued"),
        pr(5, "queued"),
    ];
    let panel = of(&state(&prs, &[mine(9, false)]), now());
    let ids: Vec<&str> = panel["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tile| tile["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["me", "reviewing", "queued", "mine"]);
    assert_eq!(tile(&panel, "me")["count"], 2, "your turn and ready");
    assert_eq!(tile(&panel, "me")["caption"], "Needs you");
    assert_eq!(tile(&panel, "reviewing")["caption"], "Reviewing now");
    assert_eq!(tile(&panel, "queued")["count"], 2);
    assert_eq!(tile(&panel, "mine")["caption"], "My PRs · private reviews");
    assert_eq!(
        tile(&panel, "mine")["count"],
        1,
        "the count stays on the tile"
    );
    let rows = tile(&panel, "me")["rows"].as_array().unwrap();
    assert_eq!(rows[0]["number"], 1, "the smallest first");
    assert_eq!(rows[0]["right"]["text"], "#1");
    assert_eq!(rows[1]["right"]["text"], "ready", "ready for your approval");
    assert_eq!(rows[1]["right"]["tone"], "green");
    assert_eq!(rows[0]["url"], "https://github.com/acme/api/pull/1");
}

#[test]
fn a_list_stops_at_five_and_counts_the_rest() {
    let prs: Vec<TeammateCard> = (1..=8).map(|n| pr(n, "me")).collect();
    let panel = of(&state(&prs, &[]), now());
    let me = tile(&panel, "me");
    assert_eq!(me["count"], 8);
    assert_eq!(me["rows"].as_array().unwrap().len(), 5);
    assert_eq!(me["more"], 3);
}

#[test]
fn the_switches_follow_the_state() {
    let mut on = state(&[], &[]);
    on.header.auto_review.enabled = false;
    on.header.auto_review.hours.on = true;
    on.header.auto_review.hours.from = "09:00".into();
    on.header.auto_review.hours.to = "18:00".into();
    on.header.auto_review.hours.after_every = 3600;
    let panel = of(&on, now());
    let switches = panel["switches"].as_array().unwrap();
    let word = |id: &str| switches.iter().find(|one| one["id"] == id).unwrap().clone();
    assert_eq!(word("auto-review")["on"], false);
    assert_eq!(word("auto-review")["name"], "Auto review");
    assert_eq!(word("notify")["on"], true);
    assert_eq!(word("working-hours")["on"], true);
    assert_eq!(
        word("working-hours")["name"],
        "Working hours \u{b7} 09:00\u{2013}18:00"
    );
    assert!(switches.iter().all(|one| one["id"] != "auto-rebase"));
    assert!(switches.iter().all(|one| one["id"] != "mine-review"));
    assert_eq!(switches.len(), 3);
}

#[test]
fn the_picker_has_the_page_presets_and_the_one_in_force() {
    let panel = of(&state(&[], &[]), now());
    assert_eq!(panel["interval"], 60);
    let seconds: Vec<i64> = panel["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|preset| preset["seconds"].as_i64().unwrap())
        .collect();
    assert_eq!(seconds, [0, 60, 300, 900, 1800, 3600]);
    assert_eq!(panel["presets"][0]["text"], "Manual");
}

#[test]
fn after_hours_and_working_hours_are_forwarded_to_the_panel() {
    let base = of(&state(&[], &[]), now());
    assert!(base["afterHours"].is_null());
    assert_eq!(
        base["hours"],
        json!({"on": false, "from": "08:00", "to": "19:00", "afterEvery": 3600})
    );

    let mut night = state(&[], &[]);
    night.header.watcher.after_hours = Some(WatcherAfterHours {
        every: 900,
        next: Some(at("2026-11-23T22:15:00Z")),
        from: Some("08:00".into()),
    });
    night.header.auto_review.hours.on = true;
    night.header.auto_review.hours.after_every = 900;
    let panel = of(&night, now());
    assert_eq!(
        panel["afterHours"],
        json!({"every": 900, "next": "2026-11-23T22:15:00Z", "from": "08:00"})
    );
    assert_eq!(
        panel["hours"],
        json!({"on": true, "from": "08:00", "to": "19:00", "afterEvery": 900})
    );
}

#[test]
fn a_review_that_runs_is_named_for_quit() {
    let mut running = state(&[pr(3, "reviewing")], &[]);
    running.header.background.running = vec!["api#3".into()];
    assert_eq!(typed(&running, now()).running, ["api #3"]);
    assert_eq!(typed(&state(&[], &[]), now()).running, [""; 0]);
}

fn theirs(
    repo: &str,
    number: u64,
    title: &str,
    turn: &str,
    lines: u32,
    reason: &str,
) -> TeammateCard {
    let mut one = pr(number, turn);
    one.repo = repo.into();
    one.title = title.into();
    one.lines = lines;
    one.reason = reason.into();
    one.url = format!("https://github.com/acme/{repo}/pull/{number}");
    one
}

fn yours(repo: &str, number: u32, title: &str, needs: bool, word: &str, colour: Colour) -> OwnCard {
    OwnCard {
        repo: repo.into(),
        number: PrNumber::new(u64::from(number)),
        title: title.into(),
        url: format!("https://github.com/acme/{repo}/pull/{number}"),
        active_at: clock::parse("2026-11-23T10:00:00Z"),
        mine_state: Some(MineState {
            kind: Kind::Waiting,
            needs,
            word: word.into(),
            colour,
            rank: if needs { 1 } else { 5 },
            ..MineState::default()
        }),
        ..OwnCard::calm()
    }
}

fn working_day() -> World {
    let prs = [
        ("api", 212, "Cancel an order", "me", 40, "waits for you"),
        (
            "web",
            78,
            "Fix the empty cart on mobile",
            "me",
            12,
            "waits for you",
        ),
        (
            "api",
            219,
            "Add the weekly report",
            "me",
            310,
            "waits for you",
        ),
        (
            "orders",
            301,
            "Retry a failed capture",
            "ready",
            55,
            "approved by Lena",
        ),
        (
            "web",
            80,
            "Cache the price list",
            "reviewing",
            90,
            "reviewing",
        ),
        (
            "api",
            221,
            "Rename the ledger columns",
            "queued",
            480,
            "waits",
        ),
        ("orders", 305, "Drop the old export", "queued", 20, "waits"),
    ]
    .into_iter()
    .map(|(repo, number, title, turn, lines, reason)| {
        theirs(repo, number, title, turn, lines, reason)
    })
    .collect::<Vec<_>>();
    let mut world = state(
        &prs,
        &[
            yours(
                "api",
                230,
                "Settle in the evening",
                true,
                "needs you",
                Colour::Amber,
            ),
            yours("web", 81, "Tidy the footer", false, "waiting", Colour::Grey),
            yours(
                "orders",
                310,
                "Split the capture job",
                true,
                "fix it",
                Colour::Red,
            ),
        ],
    );
    world.header.errors = Some(Summary {
        open: 2,
        worst: Some("warning".into()),
    });
    world.update = UpdateStatus {
        behind: 1,
        new_version: Some("v1.261.17".into()),
        version: "v1.261.16".into(),
    };
    world.header.watcher.last_end = Some(at("2026-11-23T11:58:40Z"));
    world.header.watcher.steps = json!({
        "startedAt": "2026-11-23T11:58:02Z", "endedAt": "2026-11-23T11:58:40Z",
        "steps": [
            {"key": "github", "name": "Read GitHub", "state": "done", "seconds": 11.0, "summary": "9 repos, 19 PRs",
                "atOnce": 4, "lines": [{"text": "billing: 1 PR · 9 s", "amber": false}]},
            {"key": "act", "name": "Act on each PR", "state": "done", "seconds": 12.0, "summary": "", "atOnce": null,
                "lines": [{"text": "Auto-merge: reports #110 not merged: not mergeable", "amber": true}]},
            {"key": "jira", "name": "Read Jira", "state": "done", "seconds": 6.0, "summary": "7 tickets", "atOnce": null, "lines": []},
        ],
    });
    world
}

fn shut_down() -> World {
    let mut world = working_day();
    let since = at("2026-11-23T10:30:00Z");
    world.header.watcher.off_since = Some(since);
    world.header.health = WatcherHealth {
        level: PanelTone::Grey,
        kind: HealthKind::Off,
        text: "Off".into(),
        since: Some(since),
        detail: String::new(),
    };
    world.header.errors = Some(Summary {
        open: 1,
        worst: Some("critical".into()),
    });
    world
}

#[test]
fn the_windows_worlds_are_what_the_panel_answers() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../window/tests/worlds");
    for (name, world) in [
        ("panel.json", working_day()),
        ("panel-off.json", shut_down()),
    ] {
        let want = format!("{}\n", of(&world, now()));
        let file = dir.join(name);
        if std::env::var_os("PRW_WORLD_WRITE").is_some() {
            std::fs::write(&file, &want).unwrap_or_else(|why| panic!("{name}: {why}"));
        }
        let have = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(
            have == want,
            "{name} is not what the panel answers: run with PRW_WORLD_WRITE=1"
        );
    }
}

#[test]
fn the_state_carries_the_time_of_the_last_check_for_the_window_to_count_from() {
    let at_time = |panel: &PanelAnswer| panel.state.at;
    let finished = at("2026-11-23T11:58:00Z");
    assert_eq!(at_time(&typed(&state(&[], &[]), now())), Some(finished));

    let mut checking = state(&[], &[]);
    checking.header.watcher.checking = true;
    assert_eq!(at_time(&typed(&checking, now())), None);

    let mut never = state(&[], &[]);
    never.header.watcher.last_finished = None;
    assert_eq!(at_time(&typed(&never, now())), None);

    let mut down = state(&[], &[]);
    down.header.health = WatcherHealth {
        level: PanelTone::Amber,
        kind: HealthKind::Down,
        text: "Can't reach GitHub · VPN?".into(),
        since: None,
        detail: String::new(),
    };
    assert_eq!(at_time(&typed(&down, now())), None);
}

#[test]
fn the_panel_line_leaves_your_turn_to_its_tile() {
    let panel = typed(&state(&[pr(1, "me"), pr(2, "me")], &[]), now());
    assert_eq!(panel.panel_line, "", "the tile already says 2 needs you");
    assert_eq!(panel.line, "2 PRs need you", "the menu has no tiles");
    assert_eq!(panel.tip, "PR Watch: 2 PRs need you");

    let quiet = typed(&state(&[pr(1, "author")], &[]), now());
    assert_eq!(quiet.panel_line, "Nothing waits for you");
}

#[test]
fn the_counts_agree() {
    use prw_core::githost::MockGitHost;
    use prw_pr::picture::{Picture, Review};
    use prw_pr::pr::Pr;

    let mut seeded = Seeded::watching_repos("prw-cards-counts", &["api"]);
    let now_ts = now();
    let head = "a".repeat(40);

    let seed = |seeded: &mut Seeded, key: &str, mut pic: Picture| {
        pic.key = key.into();
        pic.mine = false;
        seeded.entered(&pic, now_ts, &[(Pr::InReview, prw_core::table::Who::Check)]);
    };

    let ready_pic = Picture {
        head: Some(head.parse().unwrap()),
        reviews: vec![Review {
            by: "me".into(),
            state: "COMMENTED".into(),
            head: None,
            mine: true,
            by_a_person: false,
            url: String::new(),
            at: String::new(),
            lock: None,
        }],
        ..Picture::default()
    };
    seed(&mut seeded, "api#1", ready_pic);
    seeded
        .keep()
        .note_put("review-offered", "api#1", &head)
        .unwrap();

    let stopped_pic = Picture {
        head: Some(head.parse().unwrap()),
        reviews: vec![Review {
            by: "me".into(),
            state: "COMMENTED".into(),
            head: None,
            mine: true,
            by_a_person: false,
            url: String::new(),
            at: String::new(),
            lock: None,
        }],
        ..Picture::default()
    };
    seed(&mut seeded, "api#2", stopped_pic);
    seeded
        .keep()
        .note_put(
            "review-stopped",
            "api#2",
            &json!({"head": head}).to_string(),
        )
        .unwrap();

    let mut asked_pic = Picture::default();
    asked_pic.flags.review_requested = true;
    seed(&mut seeded, "api#3", asked_pic);

    let mut changes_pic = Picture::default();
    changes_pic.reviews.push(Review {
        by: "me".into(),
        state: "CHANGES_REQUESTED".into(),
        head: None,
        mine: true,
        by_a_person: false,
        url: String::new(),
        at: String::new(),
        lock: None,
    });
    changes_pic.checks.failing = 1;
    seed(&mut seeded, "api#4", changes_pic);

    let summary = seeded.status().summary().unwrap();
    let page = seeded.status_state(now_ts, Some(&MockGitHost::new()));
    let bands = crate::reviewband::ReviewBand::window(&page.header, &page.repos, now_ts);
    let in_review = bands.bands.iter().find(|b| b.name == "in_review").unwrap();
    let panel = Panel::of_typed(
        &page.header,
        &page.repos,
        &page.my_prs,
        &UpdateStatus::default(),
        now_ts,
        true,
    );

    assert_eq!(in_review.needs, 2);
    assert_eq!(panel.your_turn, 2);
    assert_eq!(summary["yourTurn"], 2);
}

#[test]
fn the_panel_is_manual_by_the_watchers_own_answer_not_its_daytime_interval() {
    let mut night = state(&[], &[]);
    night.header.watcher.interval = 60;
    night.header.watcher.manual = true;
    let panel = typed(&night, now());
    assert!(panel.manual);
    assert!(panel.look.grey);
    assert_eq!(panel.interval, 60);

    let mut day = state(&[], &[]);
    day.header.watcher.interval = 0;
    day.header.watcher.manual = false;
    let panel = typed(&day, now());
    assert!(!panel.manual);
    assert!(!panel.look.grey);
}

#[test]
fn panel_reads_update_status_from_its_typed_argument_not_answer_json() {
    use prw_answers::panel::PanelUpdate;

    let world = state(&[], &[]);
    let offered = UpdateStatus {
        version: "v1.9.0".into(),
        behind: 1,
        new_version: Some("v2.0.0".into()),
    };
    let panel = Panel::of_typed(
        &world.header,
        &world.repos,
        &world.my_prs,
        &offered,
        now(),
        true,
    );
    assert_eq!(panel.version, "v1.9.0");
    assert_eq!(
        panel.update,
        Some(PanelUpdate {
            version: "v2.0.0".into()
        })
    );

    let current = UpdateStatus {
        version: "v1.9.0".into(),
        behind: 0,
        new_version: Some("v2.0.0".into()),
    };
    let panel = Panel::of_typed(
        &world.header,
        &world.repos,
        &world.my_prs,
        &current,
        now(),
        true,
    );
    assert_eq!(panel.version, "v1.9.0");
    assert_eq!(panel.update, None);
}

#[test]
fn of_icon_matches_of_typed_for_paused_off_critical_and_update() {
    let mut paused = state(&[pr(1, "me")], &[mine(2, true)]);
    paused.header.watcher.paused = Some(WatcherPaused {
        since: at("2026-11-23T11:30:00Z"),
        ..WatcherPaused::default()
    });
    paused.header.errors = Some(Summary {
        open: 2,
        worst: Some("critical".into()),
    });
    let update = UpdateStatus {
        behind: 1,
        new_version: Some("v2.0.0".into()),
        ..Default::default()
    };
    let full = Panel::of_typed(
        &paused.header,
        &paused.repos,
        &paused.my_prs,
        &update,
        now(),
        true,
    );
    let icon = Panel::of_icon(&super::IconInputs {
        configured: true,
        your_turn: 1,
        needs_you: 1,
        watcher: &paused.header.watcher,
        errors_open: 2,
        errors_worst: Some("critical"),
        update: &update,
        plus_migration: false,
        now: now(),
    });
    assert_eq!(icon.look, full.look);
    assert_eq!(icon.count, full.count);
    assert_eq!(icon.tip, full.tip);
    assert_eq!(icon.line, full.line);
    assert_eq!(icon.update, full.update);
    assert_eq!(icon.errors, full.errors);
}
