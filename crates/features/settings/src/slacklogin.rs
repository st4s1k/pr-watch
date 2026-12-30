use prw_answers::accounts::PASTE_TOKEN_FIRST;
use prw_core::slack::Slack;

pub struct SlackLogin;

impl SlackLogin {
    fn valid_user_token(token: &str) -> bool {
        token.starts_with("xoxp-") || token.starts_with("xoxe.xoxp-")
    }

    pub fn test(slack: &dyn Slack, token: &str) -> (bool, String) {
        let trimmed = token.trim();
        let who = if trimmed.is_empty() {
            slack.who()
        } else {
            if !Self::valid_user_token(trimmed) {
                return (
                    false,
                    "Paste a Slack user token starting with xoxp-.".into(),
                );
            }
            slack.check(trimmed)
        };
        match who {
            Ok(who) => (true, format!("Connected as {} in {}", who.user, who.team)),
            Err(why) => (false, why.to_string()),
        }
    }

    pub fn save(slack: &dyn Slack, token: &str) -> (bool, String) {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return (false, PASTE_TOKEN_FIRST.into());
        }
        if !Self::valid_user_token(trimmed) {
            return (
                false,
                "Paste a Slack user token starting with xoxp-.".into(),
            );
        }
        match slack.save_token(trimmed) {
            Ok(place) => (true, place.saved_line()),
            Err(why) => (false, format!("Not saved: {why}")),
        }
    }

    pub fn start_pkce(slack: &dyn Slack, client_id: &str) -> (bool, String) {
        let trimmed = client_id.trim();
        if trimmed.is_empty() {
            return (false, "Write your Slack app Client ID first.".into());
        }
        match slack.start_pkce(trimmed) {
            Ok(url) => (true, url),
            Err(why) => (false, why.to_string()),
        }
    }

    pub fn cancel_pkce(slack: &dyn Slack) {
        slack.cancel_pkce();
    }
}
