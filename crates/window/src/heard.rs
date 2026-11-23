// What the system tells the running app from outside: a click on a notification, or a wish to show the window.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// A click on a notification of a PR: its card (`api#209`, the window's key) opens.
    Card(String),
    /// A click on a notification with a link (an error's): it opens in the browser.
    Link(String),
    /// A click on a notification with neither: the window shows.
    Show,
}

impl Heard {
    /// What a click on a notification with this `target` (`Banner::target`: `card:api/209` or `url:https://…`) tells the app.
    pub fn of(target: Option<&str>) -> Heard {
        match target {
            // the card is named `api/209` in a notification, `api#209` in the window
            Some(card) if card.starts_with("card:") => {
                let card = &card["card:".len()..];
                Heard::Card(match card.rsplit_once('/') {
                    Some((repo, number)) => format!("{repo}#{number}"),
                    None => card.into(),
                })
            }
            Some(link) if link.starts_with("url:") => Heard::Link(link["url:".len()..].into()),
            _ => Heard::Show,
        }
    }
}
