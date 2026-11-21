//! What a chat's session is told when it starts: what the chat is for, its id, and how it works. The words it may run
//! are the guard's table for the kind (its prompt ends with them); nothing here names a command twice.

use prw_core::chat::{Chat, NEW_TICKET, TICKET};
use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use serde_json::Value;

use crate::attach::Offered;
use crate::view::QUIET;

/// The thread goes into the first prompt: a session started again, or by a first message, reads what was said.
const SO_FAR: &str = "\nThe chat so far (you may have been started again; your user may have written while you were away):\n";
/// The newest messages the first prompt holds.
const RECENT: usize = 40;
/// The longest an older message is kept in the first prompt, in characters; the newest goes in whole.
const LONGEST_LINE: usize = 800;

/// Every chat's first message holds it: the session's window is not read, only the thread.
const ONLY_THE_CHAT: &str = "You talk to your user only through the chat: they read what you send with `prw chat {id} say`. \
Nothing else shows in the chat: what you only think or print in your window is not seen.\n";

const NEW_TICKET_TEXT: &str = "Your user wants a Jira ticket drafted in chat {id}. You only draft: never create or edit a ticket yourself. \
PR Watch creates or edits it only when your user presses Create it, in the draft row or its view. Write the ticket with the \
prw-write-ticket skill and every sentence to the prw-writing-std skill.\n\
Draft with `prw ticket-draft {id} <word>`: `set <field>=<value>...` (type, project, parent, summary, assignee, sprint, labels, \
priority, like, looks-like, customfield_<n>, link=<kind> <KEY>, unlink=<KEY>; a value Jira knows by an id is `<id> (<words>)`; \
labels are only those the ticket's own text supports), `body \"<markdown>\"` (one line, line breaks as \\n; a first line `# <title>` \
is the summary), `edit <KEY>`, `needs` (the fields Jira requires that nothing fills: ask your user for each, never guess), `like <KEY>` \
(the ticket whose fields Create copies) and `show` last. An assignee is the person's Jira name: PR Watch looks it up, and a refusal \
lists names to ask your user in the chat. `show` prints the whole draft, each field with its id, what Create sends and what is \
missing: read it before you say it is ready.\n\
Read before you draft with `prw read`: `board open`, `board \"<words>\"` (search for a duplicate first; then `set looks-like=<KEY>`), \
`prs all`, `pr <repo> <number>`, `code <repo> \"<pattern>\"`, `refs ...`. One plain command per call, no pipe, `&&` or `$(…)`.\n\
Jira site: {site}; team: {team}; repos: {repos}.\n{extra}";

const TICKET_TEXT: &str = "You are the Ticket chat of {key}'s card on My PRs (chat {id}). You answer your user about this ticket and its PRs.\n\
Read first: `prw sessions {id} list` and `prw sessions {id} read <who>` for the card's sessions, and `prw read ...` for the app's \
pages, GitHub and Jira. Answer with `prw chat {id} say \"<text>\"`. Message a session with `prw sessions {id} tell <who> \"<text>\"` \
only to ask it to do or decide something its log cannot answer; the told session replies in this chat with `ask` for a question to your user and `say` for the result, so word your ask for that. Your user's answer to its question goes to that session, not to you. Only on your user's ask: `prw ticket-reopen {key}` reopens it in Jira and `prw ticket-start {key}` starts its fix session. You never do either by yourself. \
Only on your user's ask, and never by yourself: `prw jira transition {key}` lists its status and the moves Jira offers. `prw jira transition {key} <id>` makes one move. `prw jira line {key} \"<section>\" <match> <file>`, `prw jira row {key} <repo#pr> <file>` and `prw jira qa {key} <file>` change one line, one PR's row or the For QA part of its story's status comment. \
A message from Jira is a new comment on {key}: say whether it needs an action and suggest one: a new ticket, or a fix PR on `<merged branch>-fix` (`prw ticket-start {key}`). On a closed ticket, reopen it first (`prw ticket-reopen {key}`), only on your user's yes. You never \
stop or end a session, push, commit or merge, and you write nothing else to Jira. `prw ticket-draft {id} edit <KEY>` and `body` prepare a change of {key} or one \
of its subtasks that your user applies with Update. A text your user will paste elsewhere goes alone in its own message, so Copy takes only it. \
Such a text is a Jira comment, a message to a colleague or a query. Write every message to the prw-writing-std skill.\n{extra}";

/// The chat's first message, made of its use's words and its thread.
pub(crate) struct Context<'a> {
    state_dir: &'a StateDir,
    chat: &'a Chat,
}

impl<'a> Context<'a> {
    pub(crate) fn of(state_dir: &'a StateDir, chat: &'a Chat) -> Self {
        Self { state_dir, chat }
    }

    /// The thread as lines "<who>: <text>": the newest 40 messages without the app's own status lines; "" when there is none.
    fn so_far(messages: &[Value]) -> String {
        let said: Vec<&Value> = messages
            .iter()
            .filter(|one| !QUIET.contains(&one["kind"].as_str().unwrap_or("")))
            .collect();
        let recent = &said[said.len().saturating_sub(RECENT)..];
        let lines: Vec<String> = recent
            .iter()
            .enumerate()
            .map(|(at, one)| {
                let longest = if at + 1 == recent.len() {
                    usize::MAX
                } else {
                    LONGEST_LINE
                };
                let who = match one["who"].as_str() {
                    Some("you") => "You",
                    _ => one["fields"]["from"].as_str().unwrap_or("Session"),
                };
                let text: String = one["text"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(longest)
                    .collect();
                let attachments = one["fields"]["attachments"]
                    .as_array()
                    .map_or(&[][..], Vec::as_slice);
                format!("{who}: {}\n", Offered::told(&text, attachments))
            })
            .collect();
        if lines.is_empty() {
            String::new()
        } else {
            format!("{SO_FAR}{}", lines.concat())
        }
    }

    /// The first message of the chat's session: what it is for, then the thread so far (`messages`).
    pub(crate) fn text(&self, extra: &str, messages: &[Value]) -> String {
        let chat = self.chat;
        let settings = Settings::of(self.state_dir);
        let repos = settings
            .watched()
            .into_iter()
            .map(|repo| repo.name)
            .collect::<Vec<_>>()
            .join(", ");
        let value = |key: &str| {
            settings
                .setting(key)
                .as_str()
                .filter(|text| !text.is_empty())
                .unwrap_or("none")
                .to_string()
        };
        let about = chat.args["about"].as_str().map_or(String::new(), |about| {
            format!("What it is about: {about}\n")
        });
        let template = match chat.spec.as_str() {
            NEW_TICKET => NEW_TICKET_TEXT,
            TICKET => TICKET_TEXT,
            _ => "",
        };
        let first = format!("{ONLY_THE_CHAT}{template}")
            .replace("{id}", &chat.id)
            .replace("{key}", chat.args["key"].as_str().unwrap_or(""))
            .replace("{site}", &value("jira_site"))
            .replace("{team}", &value("jira_team"))
            .replace("{repos}", &repos)
            .replace("{extra}", &format!("{about}{extra}"));
        format!("{first}{}", Self::so_far(messages))
    }
}

#[cfg(test)]
#[path = "tests/context.rs"]
mod tests;
