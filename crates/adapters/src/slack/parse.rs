use prw_core::slack::{Channel, Kind, Message, Person, SlackTs, Who};
use serde_json::Value;

pub(crate) struct SlackParse;

impl SlackParse {
    pub(crate) fn who(value: &Value) -> Who {
        Who {
            user_id: text(value, "user_id"),
            user: text(value, "user"),
            team_id: text(value, "team_id"),
            team: text(value, "team"),
            url: text(value, "url"),
        }
    }

    pub(crate) fn channels(value: &Value) -> Vec<Channel> {
        value["channels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Self::channel)
            .collect()
    }

    fn channel(item: &Value) -> Option<Channel> {
        let id = text(item, "id");
        if id.is_empty() {
            return None;
        }
        let kind = if flag(item, "is_im") {
            Kind::Direct
        } else if flag(item, "is_mpim") {
            Kind::Group
        } else if flag(item, "is_private") {
            Kind::Private
        } else {
            Kind::Public
        };
        let (name, user) = if kind == Kind::Direct {
            (String::new(), text(item, "user"))
        } else {
            (text(item, "name"), String::new())
        };
        Some(Channel {
            id,
            name,
            kind,
            user,
        })
    }

    pub(crate) fn history_messages(
        channel: &str,
        value: &Value,
        workspace_url: &str,
    ) -> Vec<Message> {
        value["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| Self::message(channel, item, "", workspace_url))
            .collect()
    }

    pub(crate) fn search_matches(value: &Value) -> Vec<Message> {
        value["messages"]["matches"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                let channel = item["channel"]["id"].as_str().unwrap_or_default();
                let link = item["permalink"].as_str().unwrap_or_default();
                Self::message(channel, item, link, "")
            })
            .collect()
    }

    fn message(channel: &str, item: &Value, link: &str, workspace_url: &str) -> Option<Message> {
        let ts = text(item, "ts");
        if ts.is_empty() {
            return None;
        }
        let thread = text(item, "thread_ts");
        let replies = item["reply_count"]
            .as_u64()
            .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX));
        let resolved_link = if link.is_empty() {
            let item_link = text(item, "permalink");
            if item_link.is_empty() {
                SlackTs::permalink(workspace_url, channel, &ts, &thread)
            } else {
                item_link
            }
        } else {
            link.to_string()
        };
        Some(Message {
            channel: channel.to_string(),
            ts,
            thread,
            user: text(item, "user"),
            text: text(item, "text"),
            replies,
            link: resolved_link,
        })
    }

    pub(crate) fn person(value: &Value) -> Person {
        let user = &value["user"];
        let display = user["profile"]["display_name"].as_str().unwrap_or_default();
        let real = text(user, "real_name");
        let shown = if display.is_empty() {
            real
        } else {
            display.to_string()
        };
        Person {
            id: text(user, "id"),
            name: text(user, "name"),
            shown,
        }
    }

    pub(crate) fn next_cursor(value: &Value) -> Option<String> {
        let cursor = value["response_metadata"]["next_cursor"]
            .as_str()
            .unwrap_or_default()
            .trim();
        (!cursor.is_empty()).then(|| cursor.to_string())
    }

    pub(crate) fn search_pages(value: &Value) -> usize {
        value["messages"]["paging"]["pages"]
            .as_u64()
            .map_or(1, |n| usize::try_from(n).unwrap_or(usize::MAX))
    }
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_string()
}

fn flag(value: &Value, key: &str) -> bool {
    value[key].as_bool().unwrap_or(false)
}
