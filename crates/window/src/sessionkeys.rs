use eframe::egui::{Event, Key, Modifiers};

pub struct SessionKeys;

impl SessionKeys {
    pub fn of(events: &[Event]) -> String {
        events.iter().filter_map(Self::bytes).collect()
    }

    pub fn takes(event: &Event) -> bool {
        Self::bytes(event).is_some()
    }

    fn bytes(event: &Event) -> Option<String> {
        match event {
            Event::Text(text) | Event::Paste(text) => Some(text.clone()),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Self::key(*key, *modifiers),
            _ => None,
        }
    }

    fn key(key: Key, modifiers: Modifiers) -> Option<String> {
        if modifiers.command && !modifiers.ctrl {
            return None;
        }
        if modifiers.ctrl {
            let name = key.name();
            let letter = name.bytes().next().filter(|_| name.len() == 1)?;
            return letter
                .is_ascii_alphabetic()
                .then(|| char::from(letter.to_ascii_uppercase() - b'@').to_string());
        }
        let said = match key {
            Key::Enter => "\r",
            Key::Tab if modifiers.shift => "\u{1b}[Z",
            Key::Tab => "\t",
            Key::Escape => "\u{1b}",
            Key::Backspace => "\u{7f}",
            Key::Delete => "\u{1b}[3~",
            Key::ArrowUp => "\u{1b}[A",
            Key::ArrowDown => "\u{1b}[B",
            Key::ArrowRight => "\u{1b}[C",
            Key::ArrowLeft => "\u{1b}[D",
            Key::Home => "\u{1b}[H",
            Key::End => "\u{1b}[F",
            Key::PageUp => "\u{1b}[5~",
            Key::PageDown => "\u{1b}[6~",
            _ => return None,
        };
        Some(said.into())
    }
}
