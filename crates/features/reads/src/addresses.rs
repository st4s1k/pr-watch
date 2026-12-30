use prw_types::failure::{usage, Failure};

use crate::cut::Cut;

pub const ADDRESSES: &[(&str, &str)] = &[
    (
        "/api/summary",
        "the cards of My PRs and how many wait for you",
    ),
    ("/api/status", "the check loop's state and its power"),
    (
        "/api/check-steps",
        "the steps of the last check and how each went",
    ),
    ("/api/sessions", "PR Watch's sessions, live and ended"),
    (
        "/api/tickets",
        "My tickets: the groups, rows and the step of each",
    ),
    (
        "/api/tickets/groups",
        "the groups of the tickets named in ?keys=A-1,B-2",
    ),
    (
        "/api/tickets/comments",
        "the comments of the ticket named in ?key=",
    ),
    (
        "/api/tickets/instructions",
        "your instructions for the ticket sessions",
    ),
    (
        "/api/tickets/jiramoves",
        "which Jira status each point of a ticket's life moves to",
    ),
    ("/api/newticket/needed", "the tickets that sessions ask for"),
    ("/api/activity", "the Activity sheet: what PR Watch did"),
    ("/api/errors", "the Errors panel"),
    ("/api/health", "the checks of PR Watch's own health"),
    ("/api/logs", "the Logs sheet: the log files"),
    ("/api/runs", "the runs of the check"),
    ("/api/usage", "Claude usage against the week"),
    ("/api/config", "Settings as they are saved"),
    ("/api/presets", "the team presets"),
    ("/api/refs", "the reference repos and when each was fetched"),
    ("/api/config/undo", "what Undo last save would put back"),
    (
        "/api/my-prs",
        "My PRs: each card's state word, steps, review row and switches",
    ),
    (
        "/api/map",
        "a PR's stages map, named in ?repo=&number= or ?ticket=",
    ),
    (
        "/api/map/review",
        "a teammate's PR's stages map, named in ?repo=&number=",
    ),
    (
        "/api/stages",
        "the stages map worded for the window, named as /api/map is",
    ),
    (
        "/api/chat",
        "one chat's thread, named in ?id= and since ?since=",
    ),
    (
        "/api/ticketchat",
        "the chats of the tickets named in ?keys=A-1,B-2",
    ),
    (
        "/api/newticket/draft",
        "a chat's ticket draft, named in ?chat=",
    ),
    (
        "/api/tickets/draft",
        "a ticket's drafted file, named in ?key=&name=",
    ),
    (
        "/api/whatsnew",
        "the release notes since a version, named in ?since=, ?at= or ?before=",
    ),
    (
        "/api/reviews",
        "the reviews of others' PRs, and how much of the queue is covered",
    ),
    (
        "/api/queue",
        "the Review queue: the reviews that run and the PRs that wait",
    ),
    (
        "/api/panel",
        "the menu-bar panel: its count, tiles and switches",
    ),
    (
        "/api/merged",
        "merged PRs of others and yours, narrowed by ?repo=owner/name",
    ),
    (
        "/api/history",
        "your ended PRs by sprint, story and ticket; ?open=1 searches GitHub again",
    ),
    (
        "/api/recent",
        "what happened, five a page, named in ?page= and ?repo=",
    ),
    (
        "/api/did",
        "a PR's check runs in ?repo=&pr=, one run by its ?at=<time>",
    ),
    (
        "/api/sessions/screen",
        "a session's screen as it is now, named in ?id=",
    ),
    (
        "/api/settings",
        "every Settings section, as the window draws it",
    ),
    (
        "/api/settings/fields",
        "Settings fields, narrowed by a search in ?find=",
    ),
    (
        "/api/settings/repos",
        "the repos you watch, as Settings lists them",
    ),
    (
        "/api/settings/ai-provider",
        "AI provider switches, permission rules and your instructions",
    ),
    (
        "/api/settings/ai-provider/how",
        "how a skill works, named in ?name=",
    ),
    (
        "/api/settings/undo",
        "what Undo last save would change back",
    ),
    ("/api/keys", "the window's changed key bindings"),
    ("/api/ui", "the kept look: themes and sizes"),
    (
        "/api/repos/seen",
        "the repos GitHub sees, and which are watched",
    ),
    ("/api/welcome", "what PR Watch still lacks, one row each"),
    (
        "/api/update/line",
        "the Update line and why a release waits",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadAddress {
    Summary,
    Status,
    CheckSteps,
    Sessions,
    Tickets,
    TicketsGroups,
    TicketsComments,
    TicketsInstructions,
    TicketsJiraMoves,
    NewTicketNeeded,
    Activity,
    Errors,
    Health,
    Logs,
    Runs,
    Usage,
    Config,
    Presets,
    Refs,
    ConfigUndo,
    MyPrs,
    Map,
    MapReview,
    Stages,
    Chat,
    TicketChat,
    NewTicketDraft,
    TicketsDraft,
    WhatsNew,
    Reviews,
    Queue,
    Panel,
    Merged,
    History,
    Recent,
    Did,
    SessionsScreen,
    Settings,
    SettingsFields,
    SettingsRepos,
    SettingsAiProvider,
    SettingsAiProviderHow,
    SettingsUndo,
    Keys,
    Ui,
    ReposSeen,
    Welcome,
    UpdateLine,
}

impl ReadAddress {
    pub const ALL: [ReadAddress; 48] = [
        ReadAddress::Summary,
        ReadAddress::Status,
        ReadAddress::CheckSteps,
        ReadAddress::Sessions,
        ReadAddress::Tickets,
        ReadAddress::TicketsGroups,
        ReadAddress::TicketsComments,
        ReadAddress::TicketsInstructions,
        ReadAddress::TicketsJiraMoves,
        ReadAddress::NewTicketNeeded,
        ReadAddress::Activity,
        ReadAddress::Errors,
        ReadAddress::Health,
        ReadAddress::Logs,
        ReadAddress::Runs,
        ReadAddress::Usage,
        ReadAddress::Config,
        ReadAddress::Presets,
        ReadAddress::Refs,
        ReadAddress::ConfigUndo,
        ReadAddress::MyPrs,
        ReadAddress::Map,
        ReadAddress::MapReview,
        ReadAddress::Stages,
        ReadAddress::Chat,
        ReadAddress::TicketChat,
        ReadAddress::NewTicketDraft,
        ReadAddress::TicketsDraft,
        ReadAddress::WhatsNew,
        ReadAddress::Reviews,
        ReadAddress::Queue,
        ReadAddress::Panel,
        ReadAddress::Merged,
        ReadAddress::History,
        ReadAddress::Recent,
        ReadAddress::Did,
        ReadAddress::SessionsScreen,
        ReadAddress::Settings,
        ReadAddress::SettingsFields,
        ReadAddress::SettingsRepos,
        ReadAddress::SettingsAiProvider,
        ReadAddress::SettingsAiProviderHow,
        ReadAddress::SettingsUndo,
        ReadAddress::Keys,
        ReadAddress::Ui,
        ReadAddress::ReposSeen,
        ReadAddress::Welcome,
        ReadAddress::UpdateLine,
    ];

    pub fn path(self) -> &'static str {
        ADDRESSES[self as usize].0
    }

    pub fn what(self) -> &'static str {
        ADDRESSES[self as usize].1
    }

    pub fn parse(route: &str) -> Option<ReadAddress> {
        Self::ALL.into_iter().find(|one| one.path() == route)
    }
}

pub struct Address<'a>(pub &'a str);

impl Address<'_> {
    pub fn list() -> String {
        ADDRESSES
            .iter()
            .fold(String::new(), |mut out, (address, what)| {
                out.push_str(address);
                out.push_str("  ");
                out.push_str(what);
                out.push('\n');
                out
            })
    }

    pub fn checked(&self) -> Result<&str, Failure> {
        let address = self.0;
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        if !ADDRESSES.iter().any(|(known, _)| *known == path) {
            return Err(usage(format!(
                "{path} is not an address a chat reads; `ticket-workflow read list` names them"
            )));
        }
        if !query
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "=&,-_.#:/%".contains(c))
        {
            return Err(usage(
                "the query of an address takes letters, digits and = & , - _ . # : / % only",
            ));
        }
        Ok(address)
    }

    pub fn read(
        &self,
        fetch: impl FnOnce(&str) -> Result<String, Failure>,
    ) -> Result<String, Failure> {
        let body = fetch(self.checked()?)?;
        Ok(format!("{}\n", Cut(&body).body()))
    }
}
