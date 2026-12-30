use prw_core::slack::{Channel, Kind};

#[derive(Debug, Clone, Default)]
pub struct Watch {
    pub channels: Vec<String>,
}

impl Watch {
    pub fn new(channels: Vec<String>) -> Self {
        Self { channels }
    }

    pub fn matches(&self, channel: &Channel) -> bool {
        if matches!(channel.kind, Kind::Direct | Kind::Group) {
            return true;
        }
        self.channels.iter().any(|entry| {
            let clean = entry
                .trim()
                .strip_prefix('#')
                .unwrap_or(entry.trim())
                .trim();
            !clean.is_empty()
                && (clean == channel.id
                    || (!channel.name.is_empty() && clean.eq_ignore_ascii_case(&channel.name)))
        })
    }
}
