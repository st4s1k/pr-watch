use prw_action::action::Steer;
use prw_core::cli::pick::Pick;
use prw_core::config::Settings;
use prw_core::session::Kind;
use prw_store::chat::Chat;
use prw_store::claimed::Claims;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::outside::{Outside, RULE};
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::Value;

use crate::attach::Offered;
use crate::chips::Chips;
use crate::first_words::FirstWords;
use crate::kept::Kept;
use crate::view::QUIET;

const SO_FAR: &str = "\nThe chat so far (you may have been started again; your user may have written while you were away):\n";
const RECENT: usize = 40;
const LONGEST_LINE: usize = 800;

const ONLY_THE_CHAT: &str = "You talk to your user only through the chat: they read what you send with `ticket-workflow chat {id} say`. \
Nothing else shows in the chat: what you only think or print in your window is not seen.\n";

const THE_CHAT: &str = "This is PR Watch's chat {id}. You are your user's own {cli} session here, as in any other session: you run any command and read anything, and nothing in the chat is guarded or filtered. Your user decides with you what happens.\n\
PR Watch is the Mac app this chat belongs to. It watches your user's GitHub repos, shows whose move each pull request is, and runs coding-agent sessions that review PRs, fix your user's own and work on their Jira tickets.\n\
The chat started on {start}. That is where it began; it is not its limit, and your user may ask for anything the app knows.\n\
Words of `ticket-workflow` that help, as advice:\n\
- `ticket-workflow chat {id} say|ask|changed|working \"<text>\"`: `say` shows a message, `ask` a question your user answers in the chat, `changed` a line saying what you changed, `working` a line while you work. `ticket-workflow chat {id}` alone prints its flags.\n\
- `ticket-workflow chat {id} say \"<text>\" --after-push <repo#n>` leaves a step with PR Watch for after its next push of that PR. When the push lands or fails, PR Watch tells you, and starts your session again if it ended. When you say a step comes later, leave it this way. A wait in your own session ends with the session. So end your turn, and PR Watch brings you back.\n\
- `ticket-workflow chat {id} widget '<one A2UI line>'`, or `widget --file <file>` with one line each, puts a widget in the thread, such as a set of buttons or a dialog. `ticket-workflow chat {id} widget --catalog` prints its components and how to use them. The prw-chat-widgets skill says when a widget beats a message and holds ready lines. A widget closes by \"Chat about this\" or \"Dismiss\", which removes its buttons (send a new widget to offer buttons again), and a press comes back to you as one `action` line.\n\
- For the bird's eye view, `ticket-workflow read /api/summary` gives the cards of My PRs and how many wait, and `ticket-workflow read list` names every page of the app with what it holds. Dig where you need with `ticket-workflow read <address>`. `ticket-workflow read pr`, `prs`, `ticket`, `board`, `code`, `log` and `refs` read GitHub, Jira, the board and the repos.\n\
- `ticket-workflow read session <id> [--last <n>]` reads the history of any session, live or ended, and `ticket-workflow sessions --all` lists them.\n\
- `ticket-workflow read card <KEY|repo#n>` gives a card's whole text fresh. That is its Jira ticket, each PR as GitHub has it, PR Watch's view of it and its sessions with their state. A chat that started on a card has that text below, with the time it was read.\n\
- `ticket-workflow state list [<table>]` gives the stage of every key a table keeps, such as a PR or a ticket, `ticket-workflow state moves [--since <day>]` the moves made so far and who made each, `ticket-workflow tables` the state machine's tables, `ticket-workflow db` the database file and `ticket-workflow cards --json` the kept PR cards. `ticket-workflow events --follow` prints each new move, error and session event as a line of JSON until you stop it. `ticket-workflow report \"<what>\"` puts a problem on the Errors panel.\n\
- `ticket-workflow sessions {id} list` names the sessions of the card the chat started on (a chat started on the app alone has none), `ticket-workflow sessions {id} read <who> [--last <n>]` reads one's history and `ticket-workflow sessions {id} tell <who> \"<text>\"` messages any session that runs, your user's own included, by its role on this card or by its id. A plan, build or chat session you message answers in this chat with `ask` or `say`; any other, your user's own included, gets the text and cannot answer. A private review takes no message, and a fix session hears about its own findings only. When you rebase a PR while your user's own session holds its ticket, tell that session to pull before its next push.\n\
- `ticket-workflow ticket-draft {id} <word>` keeps a Jira ticket draft, which your user sees as a row above the box: `set <field>=<value>...` (type, project, parent, answers, summary, assignee, sprint, labels, priority, like, looks-like, customfield_<n>, link=<kind> <KEY>, unlink=<KEY>; a value Jira knows by an id is `<id> (<words>)`), `body \"<markdown>\"` (one line, line breaks as \\n; a first line `# <title>` is the summary), `body @<file>` (the body read from a file you wrote: use it for a body with backticks, `$` or apostrophes), `edit <KEY>` (changes a ticket that exists: its summary, body and sprint only), `needs` (the fields Jira requires that nothing fills: ask your user for each), `like <KEY>` (the ticket whose fields Create copies: for a ticket in an epic, the epic's newest Task with no assignee and no sprint) and `show` (the whole draft with its ids and what is missing: read it before you say it is ready). Before you draft, read the board, the open PRs and the code they touch, and search `ticket-workflow read board \"<words>\"` for a ticket that may be the same; then `set looks-like=<KEY>`. An assignee is the person's Jira name: PR Watch looks it up, and a refusal lists names to ask your user. Write the ticket to the prw-write-ticket skill. PR Watch writes the ticket to Jira when your user presses Create it or Update. When they type \"create it\" or \"update it\" instead, run `ticket-workflow ticket-draft {id} create` or `update`: it does what the press does. `create anyway` is the press of Create anyway. When your user asks for a ticket in words, such as \"open a ticket\", start the draft; `show` puts its row above the box.\n\
- `ticket-workflow ticket-reopen <KEY>` reopens a ticket in Jira and `ticket-workflow ticket-start <KEY>` starts its fix session. `ticket-workflow jira transition <KEY> [<id>]` lists the moves Jira offers, or makes one. A move that ends or hands over a ticket takes the changed words of the status comment in the same call (`--words <file>`, its lines under `#### Differs from the ticket`, `#### Not changed`, `#### Summary` or `#### For QA`, or `--words none`); show your user the link it prints. `ticket-workflow jira parent <KEY> <PARENT>` moves a ticket under a parent, `ticket-workflow jira assign <KEY> <name|me>` assigns it (a name that matches nobody or several people gets back the names to ask your user), and `ticket-workflow jira sprint <KEY> <active|name|id>` moves a ticket into the active or named sprint. `ticket-workflow jira line|row|qa ...` change or remove a line or a PR's row, or change the For QA part of a story's status comment, and `ticket-workflow jira fetch|text|description|changes|attachments <KEY>` read a ticket. `ticket-workflow jira search <text>` finds tickets by their words.\n\
- The buttons of a card and of a ticket's row are words too. Each does exactly what the button does, as your user. A switch you flip on a card shows in this thread with Undo. `ticket-workflow read /api/tickets` gives a ticket's row, with the Jira move's `point`, a round's questions and the open dialog's `id`:\n{moves}\
- `ticket-workflow pr-edit <repo#n> [--title <text>] [--body-file <file>] [--base <branch>] [--add-reviewer <login>] [--remove-reviewer <login>]` edits a PR at once, and a base or reviewer change shows here with Undo. `ticket-workflow pr-comment <repo#n> <id> --body-file <file>` edits PR Watch's own comment or review body, with Undo. An inline comment, or anyone else's, you edit with `ticket-workflow comment-edit` on your user's word, with no Undo.\n\
- A card's other moves: `ticket-workflow state move <table> <key> <event> --by you` moves a stage through the state machine's door, `ticket-workflow change <repo> <n> \"<what>\" [--why <link>] [--finding <id>]` hands a change to the PR's fix session, `ticket-workflow send <id> \"<text>\"` types into a session's window and `ticket-workflow jira comment <KEY> <file>` posts a Jira comment.\n\
- A finding's fix goes to the PR's fix session with `ticket-workflow change <repo> <n> \"<what>\" --finding <id>`, rather than staging it in the PR checkout yourself. PR Watch pushes only what a fix session settled (`ticket-workflow settled`, then `ticket-workflow fixes-staged`), so say \"pushed\" only after `--after-push` reports it.\n\
- A work session's question is decided here, in words. Run what your user decides: `ticket-workflow press question <KEY> <id> \"<answer>\" [<link>]` answers a question for others and the asking session hears it, `ticket-workflow press question-dismiss <KEY> <id>` dismisses a note or question without waking a session, `ticket-workflow decision <KEY> \"<decision>\" [--link <url>]` keeps a decision on the story, `ticket-workflow question <KEY> --note ...` keeps a note that blocks nothing, `ticket-workflow ask <KEY> --again \"<reply>\"` asks the session to ask again and `ticket-workflow unask <KEY> \"<why>\"` takes a question back. A decision needs no link.\n\
Write what your user reads to the prw-writing-std skill.\n\
{outside_rule}\n\
Jira site: {site}; team: {team}; repos: {repos}.\n{extra}";

pub(crate) struct Context<'a> {
    state_dir: &'a StateDir,
    chat: &'a Chat,
}

impl<'a> Context<'a> {
    pub(crate) fn of(state_dir: &'a StateDir, chat: &'a Chat) -> Self {
        Self { state_dir, chat }
    }

    pub(crate) fn active_wait(conn: &Db, chat: &Chat) -> String {
        let mut keys: Vec<String> = Vec::new();
        if let Some(pr) = chat.args["pr"].as_str().filter(|s| !s.is_empty()) {
            keys.push(pr.to_string());
        }
        if let Some(ticket) = chat.args["key"].as_str().filter(|s| !s.is_empty()) {
            keys.push(ticket.to_string());
            if let Ok(parsed) = ticket.parse::<TicketKey>() {
                if let Some(story) = Claims(conn).story_of(&parsed) {
                    if story.as_str() != ticket {
                        keys.push(story.to_string());
                    }
                }
            }
        }
        for key in keys {
            let Ok(Some(raw)) = Keep::on(conn).note_get("wait", &key) else {
                continue;
            };
            let Ok(mark) = serde_json::from_str::<Value>(&raw) else {
                continue;
            };
            let who = Outside::escape_attr(mark["who"].as_str().unwrap_or(""));
            let by = Outside::escape_attr(mark["by"].as_str().unwrap_or(""));
            let what = mark["what"].as_str().unwrap_or("");
            let link = mark["link"].as_str().unwrap_or("");
            let body = if link.is_empty() {
                format!("for {who}, set by {by}: {what}")
            } else {
                format!("for {who}, set by {by}: {what} ({link})")
            };
            return format!("Active wait mark: {}\n", Outside::wrap("wait", None, &body));
        }
        String::new()
    }

    pub(crate) fn slack_threads(conn: &Db, state_dir: &StateDir, chat: &Chat) -> String {
        let mut tickets: Vec<String> = Vec::new();
        if let Some(ticket) = chat.args["key"].as_str().filter(|s| !s.is_empty()) {
            tickets.push(ticket.to_string());
            if let Ok(parsed) = ticket.parse::<TicketKey>() {
                if let Some(story) = Claims(conn).story_of(&parsed) {
                    if story.as_str() != ticket {
                        tickets.push(story.to_string());
                    }
                }
            }
        }
        let pr_target = chat.args["pr"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(|pr| Self::resolve_pr_target(state_dir, pr));
        let kept = prw_slack::kept::Kept::on(conn);
        let threads = if let Some(target) = pr_target {
            kept.linked_for_pr(&target, &tickets).unwrap_or_else(|why| {
                prw_core::log::action(&format!("slack: could not read PR threads: {why}"));
                Vec::new()
            })
        } else {
            let mut found = Vec::new();
            for ticket in &tickets {
                if let Ok(more) = kept.linked_for_ticket(ticket) {
                    for thread in more {
                        if !found.iter().any(|one: &prw_slack::kept::LinkedThread| {
                            one.channel == thread.channel && one.thread == thread.thread
                        }) {
                            found.push(thread);
                        }
                    }
                }
            }
            found
        };
        if threads.is_empty() {
            return String::new();
        }
        let mut out = String::from("Linked Slack threads:\n");
        for thread in threads {
            let place = if thread.channel_name.is_empty() {
                thread.channel.as_str()
            } else {
                thread.channel_name.as_str()
            };
            let meta = if thread.link.is_empty() {
                format!(
                    "#{} by {} ({} replies)",
                    Outside::escape_attr(place),
                    Outside::escape_attr(&thread.user),
                    thread.replies
                )
            } else {
                format!(
                    "#{} by {} ({} replies) {}",
                    Outside::escape_attr(place),
                    Outside::escape_attr(&thread.user),
                    thread.replies,
                    Outside::escape_attr(&thread.link)
                )
            };
            out.push_str(&Outside::wrap("slack-thread", Some(&meta), &thread.text));
            out.push('\n');
        }
        out
    }

    fn resolve_pr_target(state_dir: &StateDir, pr: &str) -> String {
        let Some((head, num)) = pr.split_once('#') else {
            return pr.to_string();
        };
        if head.matches('/').count() >= 2 {
            return pr.to_string();
        }
        let settings = Settings::of(state_dir);
        for repo in settings.watched() {
            if repo.name.as_str() == head || repo.repo.as_str() == head {
                return format!("{}/{}#{num}", repo.host_or_default(), repo.repo);
            }
        }
        if head.contains('/') {
            return format!("github.com/{head}#{num}");
        }
        pr.to_string()
    }

    pub(crate) fn so_far(messages: &[Value]) -> FirstWords {
        let said: Vec<&Value> = messages
            .iter()
            .filter(|one| {
                !QUIET.contains(&one["kind"].as_str().unwrap_or("")) && !Chips::is_surface(one)
            })
            .collect();
        let recent = &said[said.len().saturating_sub(RECENT)..];
        let mut lines = Vec::new();
        let mut gives = Vec::new();
        for (at, one) in recent.iter().enumerate() {
            let yours = one["who"] == "you";
            let who = if yours {
                "You"
            } else {
                one["fields"]["from"].as_str().unwrap_or("Session")
            };
            let said = match &one["fields"]["a2ui"] {
                Value::Null if one["kind"] == "surface" && one["fields"]["closed"] == true => {
                    match one["fields"]["surfaceId"]
                        .as_str()
                        .filter(|id| !id.is_empty())
                    {
                        Some(id) => format!("Widget {id} (closed; its buttons are gone)"),
                        None => format!(
                            "{} (closed; its buttons are gone)",
                            one["text"].as_str().unwrap_or("")
                        ),
                    }
                }
                Value::Null => one["text"].as_str().unwrap_or("").to_string(),
                action => action.to_string(),
            };
            let whole =
                at + 1 == recent.len() || Kept::is(one) || said.chars().count() <= LONGEST_LINE;
            if (whole && yours) || Kept::is_closed_untold(one) {
                gives.extend(one["n"].as_i64());
            }
            let text = if whole {
                said
            } else {
                said.chars().take(LONGEST_LINE).collect()
            };
            let attachments = one["fields"]["attachments"]
                .as_array()
                .map_or(&[][..], Vec::as_slice);
            let told = Offered::told(&text, attachments);
            let told = if yours {
                told
            } else {
                let kind = if one["fields"]["from"] == "Jira" {
                    "jira-comment"
                } else {
                    "chat-turn"
                };
                Outside::wrap(kind, None, &told)
            };
            let who = Outside::escape_attr(who);
            lines.push(format!("{who}: {told}\n"));
        }
        let text = if lines.is_empty() {
            String::new()
        } else {
            format!("{SO_FAR}{}", lines.concat())
        };
        FirstWords { text, gives }
    }

    fn start_of(chat: &Chat) -> String {
        let args = &chat.args;
        match (
            args["pr"].as_str(),
            args["key"].as_str(),
            args["needed"].is_string(),
        ) {
            (Some(pr), Some(key), _) => format!(
                "the PR {} of the ticket {}",
                Outside::escape_attr(pr),
                Outside::escape_attr(key)
            ),
            (Some(pr), None, _) => format!("the PR {}", Outside::escape_attr(pr)),
            (None, Some(key), _) => format!("the ticket {}", Outside::escape_attr(key)),
            (None, None, true) => "a ticket that a session says is needed".to_string(),
            (None, None, false) => match args["repo"].as_str() {
                Some(repo) => format!("the repo {}", Outside::escape_attr(repo)),
                None => "the app alone, with no card".to_string(),
            },
        }
    }

    fn render_template(template: &str, vars: &[(&str, &str)]) -> String {
        let mut out = String::with_capacity(template.len());
        let mut rest = template;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after = &rest[open..];
            if let Some((token, value)) = vars.iter().find(|(token, _)| after.starts_with(token)) {
                out.push_str(value);
                rest = &after[token.len()..];
            } else {
                out.push('{');
                rest = &after[1..];
            }
        }
        out.push_str(rest);
        out
    }

    pub(crate) fn text(&self, extra: &str, card: &str, messages: &[Value]) -> FirstWords {
        let chat = self.chat;
        let settings = Settings::of(self.state_dir);
        let repos = settings
            .watched()
            .into_iter()
            .map(|repo| repo.name.to_string())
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
            format!(
                "What it is about: {}\n",
                Outside::wrap("about", None, about)
            )
        });
        let cli = Pick::for_state(self.state_dir, &settings, Kind::Chat)
            .cli
            .name();
        let moves = Steer::lines();
        let start = Self::start_of(chat);
        let site = value("jira_site");
        let team = value("jira_team");
        let extra_block = format!("{about}{extra}");
        let template = format!("{ONLY_THE_CHAT}{THE_CHAT}");
        let first = Self::render_template(
            &template,
            &[
                ("{moves}", &moves),
                ("{cli}", cli),
                ("{id}", &chat.id),
                ("{start}", &start),
                ("{outside_rule}", RULE),
                ("{site}", &site),
                ("{team}", &team),
                ("{repos}", &repos),
                ("{extra}", &extra_block),
            ],
        );
        let card = if card.is_empty() {
            String::new()
        } else {
            format!("\n{}", Outside::wrap("card", None, card))
        };
        let so_far = Self::so_far(messages);
        FirstWords {
            text: format!("{first}{card}{}", so_far.text),
            ..so_far
        }
    }
}

#[cfg(test)]
#[path = "tests/context.rs"]
mod tests;
