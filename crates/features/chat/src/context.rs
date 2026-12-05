use prw_core::action::Steer;
use prw_core::chat::Chat;
use prw_core::cli::pick::Pick;
use prw_core::config::Settings;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use serde_json::Value;

use crate::attach::Offered;
use crate::view::QUIET;

const SO_FAR: &str = "\nThe chat so far (you may have been started again; your user may have written while you were away):\n";
const RECENT: usize = 40;
const LONGEST_LINE: usize = 800;

const ONLY_THE_CHAT: &str = "You talk to your user only through the chat: they read what you send with `prw chat {id} say`. \
Nothing else shows in the chat: what you only think or print in your window is not seen.\n";

const THE_CHAT: &str = "This is PR Watch's chat {id}. You are your user's own {cli} session here, as in any other session: you run any command and read anything, and nothing in the chat is guarded or filtered. Your user decides with you what happens.\n\
PR Watch is the Mac app this chat belongs to. It watches your user's GitHub repos, shows whose move each pull request is, and runs coding-agent sessions that review PRs, fix your user's own and work on their Jira tickets.\n\
The chat started on {start}. That is where it began; it is not its limit, and your user may ask for anything the app knows.\n\
Words of `prw` that help, as advice:\n\
- `prw chat {id} say|ask|changed|working \"<text>\"`: `say` shows a message, `ask` a question your user answers in the chat, `changed` a line saying what you changed, `working` a line while you work. `prw chat {id}` alone prints its flags.\n\
- `prw chat {id} widget '<one A2UI line>'`, or `widget --file <file>` with one line each, puts a widget in the thread, such as a set of buttons or a dialog. `prw chat {id} widget --catalog` prints its components and how to use them. A widget closes by \"Chat about this\" or \"Dismiss\", and a press comes back to you as one `action` line.\n\
- For the bird's eye view, `prw read /api/summary` gives the cards of My PRs and how many wait, and `prw read list` names every page of the app with what it holds. Dig where you need with `prw read <address>`. `prw read pr`, `prs`, `ticket`, `board`, `code`, `log` and `refs` read GitHub, Jira, the board and the repos.\n\
- `prw read session <id> [--last <n>]` reads the history of any session, live or ended, and `prw sessions --all` lists them.\n\
- `prw read card <KEY|repo#n>` gives a card's whole text fresh. That is its Jira ticket, each PR as GitHub has it, PR Watch's view of it and its sessions with their state. A chat that started on a card has that text below, with the time it was read.\n\
- `prw state list [<table>]` gives the stage of every key a table keeps, such as a PR or a ticket, `prw state moves [--since <day>]` the moves made so far and who made each, `prw tables` the state machine's tables, `prw db` the database file and `prw cards --json` the kept PR cards. `prw events --follow` prints each new move, error and session event as a line of JSON until you stop it. `prw report \"<what>\"` puts a problem on the Errors panel.\n\
- `prw sessions {id} list` names the sessions of the card the chat started on (a chat started on the app alone has none), `prw sessions {id} read <who> [--last <n>]` reads one's history and `prw sessions {id} tell <who> \"<text>\"` messages any session that runs, your user's own included, by its role on this card or by its id. A plan, build or chat session you message answers in this chat with `ask` or `say`; any other, your user's own included, gets the text and cannot answer. A private review takes no message, and a fix session hears about its own findings only. When you rebase a PR while your user's own session holds its ticket, tell that session to pull before its next push.\n\
- `prw ticket-draft {id} <word>` keeps a Jira ticket draft, which your user sees as a row above the box: `set <field>=<value>...` (type, project, parent, summary, assignee, sprint, labels, priority, like, looks-like, customfield_<n>, link=<kind> <KEY>, unlink=<KEY>; a value Jira knows by an id is `<id> (<words>)`), `body \"<markdown>\"` (one line, line breaks as \\n; a first line `# <title>` is the summary), `body @<file>` (the body read from a file you wrote: use it for a body with backticks, `$` or apostrophes), `edit <KEY>`, `needs` (the fields Jira requires that nothing fills: ask your user for each), `like <KEY>` (the ticket whose fields Create copies: for a ticket in an epic, the epic's newest Task with no assignee and no sprint) and `show` (the whole draft with its ids and what is missing: read it before you say it is ready). Before you draft, read the board, the open PRs and the code they touch, and search `prw read board \"<words>\"` for a ticket that may be the same; then `set looks-like=<KEY>`. An assignee is the person's Jira name: PR Watch looks it up, and a refusal lists names to ask your user. Write the ticket to the prw-write-ticket skill. PR Watch writes the ticket to Jira when your user presses Create it or Update. When they type \"create it\" or \"update it\" instead, run `prw ticket-draft {id} create` or `update`: it does what the press does. `create anyway` is the press of Create anyway. When your user asks for a ticket in words, such as \"open a ticket\", start the draft; `show` puts its row above the box.\n\
- `prw ticket-reopen <KEY>` reopens a ticket in Jira and `prw ticket-start <KEY>` starts its fix session. `prw jira transition <KEY> [<id>]` lists the moves Jira offers, or makes one. `prw jira parent <KEY> <PARENT>` moves a ticket under a parent, and `prw jira assign <KEY> <name|me>` assigns it: a name that matches nobody or several people gets back the names to ask your user. `prw jira line|row|qa ...` change or remove a line or a PR's row, or change the For QA part of a story's status comment, and `prw jira fetch|text|description|changes|attachments <KEY>` read a ticket. `prw jira search <text>` finds tickets by their words.\n\
- The buttons of a card and of a ticket's row are words too. Each does exactly what the button does, as your user. A switch you flip on a card shows in this thread with Undo. `prw read /api/tickets` gives a ticket's row, with the Jira move's `point`, a round's questions and the open dialog's `id`:\n{moves}\
- `prw pr-edit <repo#n> [--title <text>] [--body-file <file>] [--base <branch>] [--add-reviewer <login>] [--remove-reviewer <login>]` edits a PR at once, and a base or reviewer change shows here with Undo. `prw pr-comment <repo#n> <id> --body-file <file>` edits PR Watch's own comment or review body, with Undo. An inline comment, or anyone else's, you edit with `gh` on your user's word, with no Undo.\n\
- A card's other moves: `prw state move <table> <key> <event> --by you` moves a stage through the state machine's door, `prw sessions start <kind> --repo <repo> --pr <n> --ticket <KEY>` starts a session, `prw sessions restart <id> \"<text>\"` starts a stopped one again, `prw send <id> \"<text>\"` types into a session's window and `prw jira comment <KEY> <file>` posts a Jira comment.\n\
- A work session's question is decided here, in words. Run what your user decides: `prw press question <KEY> <id> \"<answer>\" [<link>]` answers a question for others and the asking session hears it, `prw decision <KEY> \"<decision>\" [--link <url>]` keeps a decision on the story, `prw question <KEY> --note ...` keeps a note that blocks nothing, `prw ask <KEY> --again \"<reply>\"` asks the session to ask again and `prw unask <KEY> \"<why>\"` takes a question back. A decision needs no link.\n\
Write what your user reads to the prw-writing-std skill.\n\
Jira site: {site}; team: {team}; repos: {repos}.\n{extra}";

pub(crate) struct Context<'a> {
    state_dir: &'a StateDir,
    chat: &'a Chat,
    repo: &'a str,
}

impl<'a> Context<'a> {
    pub(crate) fn of(state_dir: &'a StateDir, chat: &'a Chat) -> Self {
        Self {
            state_dir,
            chat,
            repo: "",
        }
    }

    #[must_use]
    pub(crate) fn for_repo(self, repo: &'a str) -> Self {
        Self { repo, ..self }
    }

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
                let said = match &one["fields"]["a2ui"] {
                    Value::Null => one["text"].as_str().unwrap_or("").to_string(),
                    action => action.to_string(),
                };
                let text: String = said.chars().take(longest).collect();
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
            (None, None, false) => match args["repo"].as_str() {
                Some(repo) => format!("the repo {repo}"),
                None => "the app alone, with no card".to_string(),
            },
        }
    }

    pub(crate) fn text(&self, extra: &str, card: &str, messages: &[Value]) -> String {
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
        let repo = if !self.repo.is_empty() {
            self.repo
        } else if let Some(repo) = chat.args["repo"].as_str() {
            repo
        } else {
            chat.args["pr"]
                .as_str()
                .and_then(|pr| pr.split_once('#').map(|(repo, _)| repo))
                .unwrap_or("")
        };
        let cli = Pick::for_state(self.state_dir, &settings, repo, "", Kind::Chat)
            .cli
            .name();
        let first = format!("{ONLY_THE_CHAT}{THE_CHAT}")
            .replace("{moves}", &Steer::lines())
            .replace("{cli}", cli)
            .replace("{id}", &chat.id)
            .replace("{start}", &Self::start_of(chat))
            .replace("{site}", &value("jira_site"))
            .replace("{team}", &value("jira_team"))
            .replace("{repos}", &repos)
            .replace("{extra}", &format!("{about}{extra}"));
        let card = if card.is_empty() {
            String::new()
        } else {
            format!("\n{card}")
        };
        format!("{first}{card}{}", Self::so_far(messages))
    }
}

#[cfg(test)]
#[path = "tests/context.rs"]
mod tests;
