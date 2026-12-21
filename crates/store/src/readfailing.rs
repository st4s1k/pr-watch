#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFailing {
    pub since: i64,
    pub logged: i64,
    pub network: bool,
    pub why: String,
}

impl ReadFailing {
    pub fn parse(text: &str, network_in: impl Fn(&str) -> bool) -> Option<ReadFailing> {
        let mut parts = text.splitn(3, '|');
        let since = parts.next()?.parse().ok()?;
        let logged = parts.next()?.parse().ok()?;
        let rest = parts.next()?;
        let (network, why) = if let Some(why) = rest.strip_prefix("net:1|") {
            (true, why)
        } else if let Some(why) = rest.strip_prefix("net:0|") {
            (false, why)
        } else {
            (network_in(rest), rest)
        };
        Some(ReadFailing {
            since,
            logged,
            network,
            why: why.to_string(),
        })
    }

    pub fn encode(&self) -> String {
        format!(
            "{}|{}|net:{}|{}",
            self.since,
            self.logged,
            u8::from(self.network),
            self.why
        )
    }
}
