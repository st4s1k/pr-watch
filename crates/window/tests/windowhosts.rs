use eframe::egui::{
    Context, Event, Key, Modifiers, RawInput, ViewportClass, ViewportEvent, ViewportId,
};
use prw_window::keys::{Act, KeyTable};
use prw_window::standalone::Standalone;
use prw_window::windowhosts::WindowHosts;

fn pass<T>(
    ctx: &Context,
    time: f64,
    shift: bool,
    events: Vec<Event>,
    mut read: impl FnMut(&Context) -> T,
) -> T {
    let mut all = vec![Event::ModifiersChanged(Modifiers {
        shift,
        ..Modifiers::NONE
    })];
    all.extend(events);
    let raw = RawInput {
        time: Some(time),
        events: all,
        ..RawInput::default()
    };
    let mut got = None;
    ctx.run_pass(raw, |ctx| got = Some(read(ctx)))
        .drop_without_applying_deltas();
    got.expect("the pass ran")
}

fn held(command: bool) -> Modifiers {
    Modifiers {
        mac_cmd: command,
        command,
        ..Modifiers::NONE
    }
}

fn cmd(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            mac_cmd: true,
            command: true,
            ..Modifiers::NONE
        },
    }
}

#[test]
fn one_held_shift_seen_by_the_focused_window_and_not_by_the_other_is_no_double_shift() {
    let ctx = Context::default();
    let table = KeyTable::default();
    let mut hosts = WindowHosts::default();
    let mut doubled = false;
    for (time, shift) in [(0.0, true), (0.1, true), (0.2, true), (0.3, false)] {
        doubled |= pass(&ctx, time, shift, vec![], |ctx| {
            hosts.read_keys(ctx, Standalone::Settings, &table).0
        });
        doubled |= pass(&ctx, time, false, vec![], |ctx| {
            hosts.read_keys(ctx, Standalone::Welcome, &table).0
        });
    }
    assert!(!doubled, "one Shift held and let go is one tap");
}

#[test]
fn two_taps_of_shift_in_one_window_are_a_double_while_another_window_stays_idle() {
    let ctx = Context::default();
    let table = KeyTable::default();
    let mut hosts = WindowHosts::default();
    let mut doubled = Vec::new();
    for (time, shift) in [(0.0, true), (0.05, false), (0.1, true), (0.15, false)] {
        doubled.push(pass(&ctx, time, shift, vec![], |ctx| {
            hosts.read_keys(ctx, Standalone::Settings, &table).0
        }));
        pass(&ctx, time, false, vec![], |ctx| {
            hosts.read_keys(ctx, Standalone::Welcome, &table).0
        });
    }
    assert_eq!(doubled, [false, false, false, true]);
}

#[test]
fn a_key_pressed_in_a_window_gives_its_act() {
    let ctx = Context::default();
    let mut hosts = WindowHosts::default();
    let acts = pass(&ctx, 0.0, false, vec![cmd(Key::R)], |ctx| {
        hosts
            .read_keys(ctx, Standalone::Settings, &KeyTable::defaults())
            .1
    });
    assert_eq!(acts, [Act::CheckNow]);
}

#[test]
fn a_window_closes_with_its_button_in_a_window_of_its_own_and_with_cmd_w_anywhere() {
    let ctx = Context::default();
    let closes = |class: ViewportClass, events: Vec<Event>, button: bool| {
        let mut raw = RawInput {
            events: [Event::ModifiersChanged(held(!events.is_empty()))]
                .into_iter()
                .chain(events)
                .collect(),
            ..RawInput::default()
        };
        if button {
            raw.viewports
                .entry(ViewportId::ROOT)
                .or_default()
                .events
                .push(ViewportEvent::Close);
        }
        let mut closed = false;
        ctx.run_pass(raw, |ctx| closed = WindowHosts::close_asked(ctx, class))
            .drop_without_applying_deltas();
        closed
    };
    assert!(closes(ViewportClass::Deferred, vec![], true));
    assert!(!closes(ViewportClass::EmbeddedWindow, vec![], true));
    assert!(!closes(ViewportClass::Deferred, vec![], false));
    assert!(closes(
        ViewportClass::EmbeddedWindow,
        vec![cmd(Key::W)],
        false
    ));
    assert!(closes(ViewportClass::Deferred, vec![cmd(Key::W)], false));
}
