#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Card(String),
    Link(String),
    Show,
}

impl Heard {
    pub fn of(target: Option<&str>) -> Heard {
        match target {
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
