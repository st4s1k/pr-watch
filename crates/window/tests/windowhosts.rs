use eframe::egui::{
    Context, Event, Key, Modifiers, RawInput, ViewportClass, ViewportEvent, ViewportId,
};
use prw_window::windowhosts::WindowHosts;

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
