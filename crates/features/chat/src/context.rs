use prw_core::chat::Chat;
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

const THE_CHAT: &str = "This is PR Watch's chat {id}. You are your user's own Claude session here, as in any other session: you run any command and read anything, and nothing in the chat is guarded or filtered. Your user decides with you what happens.\n\
PR Watch is the Mac app this chat belongs to. It watches your user's GitHub repos, shows whose move each pull request is, and runs Claude Code sessions that review PRs, fix your user's own and work on their Jira tickets.\n\
The chat started on {start}. That is where it began; it is not its limit, and your user may ask for anything the app knows.\n\
Words of `prw` that help, as advice:\n\
- `prw chat {id} say|ask|changed|working \"<text>\"`: `say` shows a message, `ask` a question your user answers in the chat, `changed` a line saying what you changed, `working` a line while you work. `prw chat {id}` alone prints its flags.\n\
- For the bird's eye view, `prw read /api/summary` gives the cards of My PRs and how many wait, and `prw read list` names every page of the app with what it holds. Dig where you need with `prw read <address>`. `prw read pr`, `prs`, `ticket`, `board`, `code`, `log` and `refs` read GitHub, Jira, the board and the repos.\n\
- `prw read session <id> [--last <n>]` reads the history of any session, live or ended, and `prw sessions --all` lists them.\n\
- `prw state list [<table>]` gives the stage of every key a table keeps, such as a PR or a ticket, `prw state moves [--since <day>]` the moves made so far and who made each, `prw tables` the state machine's tables, `prw db` the database file and `prw cards --json` the kept PR cards. `prw events --follow` prints each new move, error and session event as a line of JSON until you stop it. `prw report \"<what>\"` puts a problem on the Errors panel.\n\
- `prw sessions {id} list` names the sessions of the card the chat started on (a chat started on the app alone has none), `prw sessions {id} read <who> [--last <n>]` reads one's history and `prw sessions {id} tell <who> \"<text>\"` messages one that runs. A session you message answers in this chat with `ask` or `say`. A private review takes no message, and a fix session hears about its own findings only.\n\
- `prw ticket-draft {id} <word>` keeps a Jira ticket draft, which your user sees as a row above the box: `set <field>=<value>...` (type, project, parent, summary, assignee, sprint, labels, priority, like, looks-like, customfield_<n>, link=<kind> <KEY>, unlink=<KEY>; a value Jira knows by an id is `<id> (<words>)`), `body \"<markdown>\"` (one line, line breaks as \\n; a first line `# <title>` is the summary), `edit <KEY>`, `needs` (the fields Jira requires that nothing fills: ask your user for each), `like <KEY>` (the ticket whose fields Create copies: for a ticket in an epic, the epic's newest Task with no assignee and no sprint) and `show` (the whole draft with its ids and what is missing: read it before you say it is ready). Before you draft, read the board, the open PRs and the code they touch, and search `prw read board \"<words>\"` for a ticket that may be the same; then `set looks-like=<KEY>`. An assignee is the person's Jira name: PR Watch looks it up, and a refusal lists names to ask your user. Write the ticket to the prw-write-ticket skill. PR Watch writes the ticket to Jira when your user presses Create it, or Update for a ticket that exists.\n\
- `prw ticket-reopen <KEY>` reopens a ticket in Jira and `prw ticket-start <KEY>` starts its fix session. `prw jira transition <KEY> [<id>]` lists the moves Jira offers, or makes one. `prw jira line|row|qa ...` change a line, a PR's row or the For QA part of a story's status comment, and `prw jira fetch|text|description|changes|attachments <KEY>` read a ticket.\n\
Write what your user reads to the prw-writing-std skill.\n\
Jira site: {site}; team: {team}; repos: {repos}.\n{extra}";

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

    fn start_of(chat: &Chat) -> String {
        let args = &chat.args;
        match (
            args["pr"].as_str(),
            args["key"].as_str(),
            args["needed"].is_string(),
        ) {
            (Some(pr), Some(key), _) => format!("the PR {pr} of the ticket {key}"),
            (Some(pr), None, _) => format!("the PR {pr}"),
            (None, Some(key), _) => format!("the ticket {key}"),
            (None, None, true) => "a ticket that a session says is needed".to_string(),
            (None, None, false) => "the app alone, with no card".to_string(),
        }
    }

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
        let first = format!("{ONLY_THE_CHAT}{THE_CHAT}")
            .replace("{id}", &chat.id)
            .replace("{start}", &Self::start_of(chat))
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
