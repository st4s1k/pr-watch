use super::*;

fn child(key: &'static str, step_id: Option<&'static str>) -> StoryChild<'static> {
    StoryChild {
        key,
        category: ChildCategory::Startable,
        blocked: false,
        step_id,
        nobody: true,
    }
}

#[test]
fn turn_formats_first_next_waiting_and_started_subtasks() {
    assert_eq!(
        StoryPlan::turn(1, None, false, None),
        json!({"place": "1st", "text": "Starts first, with the story"})
    );
    assert_eq!(
        StoryPlan::turn(2, None, false, Some("S-1")),
        json!({"place": "2nd", "text": "Waits for S-1"})
    );
    assert_eq!(
        StoryPlan::turn(2, Some("waits"), true, Some("S-1")),
        json!({"place": "next", "text": "Starts when S-1's PR opens"})
    );
    assert_eq!(
        StoryPlan::turn(3, Some("waits"), false, Some("S-2")),
        json!({"place": "3rd", "text": "Waits for S-2"})
    );
    assert_eq!(StoryPlan::turn(1, Some("plan"), false, None)["text"], "");
}

#[test]
fn start_choice_picks_lone_ticket_when_story_has_no_children() {
    assert_eq!(
        StoryPlan::start_choice(false, &[], &[]),
        StoryStartChoice::LoneTicket
    );
}

#[test]
fn start_choice_starts_first_open_subtask_and_waits_unstarted_later_ones() {
    let children = [
        child("PRJ-1", Some("done")),
        child("PRJ-2", None),
        child("PRJ-3", None),
    ];
    assert_eq!(
        StoryPlan::start_choice(true, &["PRJ-1", "PRJ-2", "PRJ-3"], &children),
        StoryStartChoice::FirstAndWaiting {
            first: "PRJ-2".into(),
            waiting: vec!["PRJ-3".into()],
        }
    );
}

#[test]
fn start_choice_refuses_when_all_subtasks_are_done_or_ended() {
    let mut done = child("PRJ-2", None);
    done.category = ChildCategory::Done;
    assert_eq!(
        StoryPlan::start_choice(true, &["PRJ-2"], &[done]),
        StoryStartChoice::NoOpenSubtask
    );
}

#[test]
fn stop_action_stops_running_forgets_waits_and_skips_others() {
    assert_eq!(StoryPlan::stop_action("read"), StopSubtask::StopSession);
    assert_eq!(StoryPlan::stop_action("plan"), StopSubtask::StopSession);
    assert_eq!(StoryPlan::stop_action("waits"), StopSubtask::ForgetWait);
    assert_eq!(StoryPlan::stop_action("done"), StopSubtask::Skip);
    assert_eq!(StoryPlan::stop_reply("PRJ-1", 0), None);
    assert_eq!(
        StoryPlan::stop_reply("PRJ-1", 2),
        Some("PRJ-1: stopped, 2 subtask(s)".into())
    );
}

#[test]
fn a_story_stopped_in_part_counts_the_stopped_and_names_each_other_with_its_reason() {
    let left = [("API-12", "it is held"), ("API-14", "it changed")].map(|(key, why)| NotStopped {
        key: key.into(),
        why: why.into(),
    });
    assert_eq!(
        StoryPlan::stop_reply_partly("API-1", 2, &left),
        "API-1: 2 stopped. Not stopped: API-12, it is held; API-14, it changed"
    );
}

#[test]
fn build_it_refusal_names_current_step_or_not_started() {
    assert_eq!(
        StoryPlan::build_it_refusal("PRJ-1", Some("Building")),
        "PRJ-1 is Building: Build it takes a plan that is ready"
    );
    assert_eq!(
        StoryPlan::build_it_refusal("PRJ-2", None),
        "PRJ-2 is not started: Build it takes a plan that is ready"
    );
}

#[test]
fn shown_enables_stop_when_running_and_start_button_when_first_is_idle() {
    let running = [child("PRJ-2", Some("read")), child("PRJ-3", Some("waits"))];
    let shown = StoryPlan::shown(false, false, &["PRJ-2", "PRJ-3"], &running);
    assert!(shown.stop);
    assert!(shown.start_button.is_none());
    assert_eq!(shown.turns[1].turn["place"], "next");

    let idle = [child("PRJ-2", None)];
    let shown = StoryPlan::shown(false, false, &["PRJ-2"], &idle);
    assert!(!shown.stop);
    assert!(shown.start_button.is_some());
}

#[test]
fn shown_hides_buttons_when_story_is_done() {
    let idle = [child("PRJ-2", None)];
    let shown = StoryPlan::shown(true, false, &["PRJ-2"], &idle);
    assert!(!shown.stop);
    assert!(shown.start_button.is_none());
}

#[test]
fn turn_marks_first_subtask_without_before() {
    let turn = StoryPlan::turn(1, None, false, None);
    assert_eq!(turn["place"], "1st");
}

#[test]
fn only_the_second_turn_is_next_and_only_once_the_first_has_started() {
    let started = [
        child("PRJ-2", Some("read")),
        child("PRJ-3", Some("waits")),
        child("PRJ-4", Some("waits")),
    ];
    let shown = StoryPlan::shown(false, false, &["PRJ-2", "PRJ-3", "PRJ-4"], &started);
    assert_eq!(shown.turns[1].turn["place"], "next");
    assert_eq!(shown.turns[2].turn["place"], "3rd");

    let idle = [child("PRJ-2", None), child("PRJ-3", Some("waits"))];
    let shown = StoryPlan::shown(false, false, &["PRJ-2", "PRJ-3"], &idle);
    assert_eq!(shown.turns[1].turn["place"], "2nd");
}

#[test]
fn shown_formats_story_start_label_hover_and_primary_for_fresh_and_started_stories() {
    let button = |began: bool, children: &[StoryChild<'_>]| {
        let turns: Vec<&str> = children.iter().map(|child| child.key).collect();
        let shown = StoryPlan::shown(false, began, &turns, children);
        let start = shown.start_button.expect("the story can start");
        (start.label, start.title, start.primary)
    };
    let fresh = [child("PRJ-2", None), child("PRJ-3", None)];
    assert_eq!(
        button(false, &fresh),
        (
            "Start".into(),
            "Starts PRJ-2 and queues 1 more".into(),
            true
        )
    );

    let mut done = child("PRJ-2", None);
    done.category = ChildCategory::Done;
    let after_done = [done, child("PRJ-3", None)];
    assert_eq!(
        button(false, &after_done),
        ("Start PRJ-3".into(), "Starts PRJ-3".into(), false)
    );

    let mut active = child("PRJ-2", Some("pr"));
    active.nobody = false;
    let after_active = [active, child("PRJ-3", None)];
    assert_eq!(
        button(false, &after_active),
        ("Start PRJ-3".into(), "Starts PRJ-3".into(), false)
    );
    assert_eq!(
        button(true, &fresh),
        (
            "Start PRJ-2".into(),
            "Starts PRJ-2 and queues 1 more".into(),
            false
        )
    );
}

#[test]
fn a_jira_blocked_unstarted_or_idle_subtask_is_skipped_but_an_active_one_stays() {
    let mut blocked = child("PRJ-3", None);
    blocked.blocked = true;
    let children = [child("PRJ-2", Some("pr")), blocked];
    let turns = ["PRJ-2", "PRJ-3"];
    assert_eq!(
        StoryPlan::start_choice(true, &turns, &children),
        StoryStartChoice::NoOpenSubtask
    );
    assert!(StoryPlan::shown(false, false, &turns, &children)
        .start_button
        .is_none());

    for idle in ["stopped", "not_yours", "waiting_for_gate", "waits"] {
        let mut held = child("PRJ-2", Some(idle));
        held.blocked = true;
        assert_eq!(
            StoryPlan::open(&["PRJ-2"], &[held]),
            Vec::<&str>::new(),
            "{idle}"
        );
    }

    let mut not_yours = child("PRJ-2", Some("not_yours"));
    not_yours.blocked = true;
    let mixed = [not_yours, child("PRJ-3", None), child("PRJ-4", None)];
    let shown = StoryPlan::shown(false, false, &["PRJ-2", "PRJ-3", "PRJ-4"], &mixed);
    let button = shown.start_button.expect("later sibling can start");
    assert_eq!(button.label, "Start PRJ-3");
    assert_eq!(button.title, "Starts PRJ-3 and queues 1 more");
    assert!(!button.primary);
    assert_eq!(shown.turns.len(), 2);
    assert_eq!(shown.turns[0].key, "PRJ-3");
    assert_eq!(shown.turns[0].turn["place"], "1st");
    assert_eq!(shown.turns[1].key, "PRJ-4");
    assert_eq!(shown.turns[1].turn["text"], "Waits for PRJ-3");
    assert_eq!(
        StoryPlan::start_choice(true, &["PRJ-2", "PRJ-3", "PRJ-4"], &mixed),
        StoryStartChoice::FirstAndWaiting {
            first: "PRJ-3".into(),
            waiting: vec!["PRJ-4".into()],
        }
    );

    let mut started = child("PRJ-3", Some("read"));
    started.blocked = true;
    assert_eq!(StoryPlan::open(&["PRJ-3"], &[started]), ["PRJ-3"]);
}
