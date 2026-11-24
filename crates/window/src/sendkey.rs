use eframe::egui::{Event, Id, ImeEvent, Key, Modifiers, Ui};

pub struct SendKey;

impl SendKey {
    pub fn take(ui: &mut Ui, field: Id) -> bool {
        let state = field.with("composing");
        let was = ui
            .data(|data| data.get_temp::<bool>(state))
            .unwrap_or(false);
        let (pressed, composing) = ui.input_mut(|input| {
            let mut composing = was;
            let mut ime = false;
            let mut pressed = false;
            input.events.retain(|event| match event {
                Event::Ime(ImeEvent::Preedit { text, .. }) => {
                    composing = !text.is_empty();
                    ime = true;
                    true
                }
                Event::Ime(ImeEvent::Commit(_)) => {
                    composing = false;
                    ime = true;
                    true
                }
                Event::Key {
                    key: Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.matches_exact(Modifiers::NONE) => {
                    pressed = true;
                    false
                }
                _ => true,
            });
            (pressed && !was && !ime, composing)
        });
        ui.data_mut(|data| data.insert_temp(state, composing));
        pressed
    }
}
