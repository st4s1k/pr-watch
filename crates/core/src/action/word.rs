//! The first words of `prw`. One closed set, written once: `help` lists it, `Action` parses from it and the guard's
//! tables name a session's words by it. The switches, `<id>-on` and `<id>-off`, are an open set of the settings.

crate::worded! {
    /// A first word of `prw`, in the order `help` lists them.
    Word {
        Version = "version",
        Db = "db",
        Paths = "paths",
        Tables = "tables",
        State = "state",
        Check = "check",
        Logs = "logs",
        Events = "events",
        Report = "report",
        Errors = "errors",
        ErrorsAck = "errors-ack",
        Health = "health",
        Daily = "daily",
        Serve = "serve",
        Quit = "quit",
        Status = "status",
        Run = "run",
        Shutdown = "shutdown",
        PowerOn = "power-on",
        Reopen = "reopen",
        Cards = "cards",
        Libfile = "libfile",
        Host = "host",
        Attach = "attach",
        Send = "send",
        Screen = "screen",
        Sessions = "sessions",
        Chat = "chat",
        TicketDraft = "ticket-draft",
        Read = "read",
        Event = "event",
        SessionStart = "session-start",
        Guard = "guard",
        MacWaits = "mac-waits",
        WaitBuild = "wait-build",
        Checkout = "checkout",
        FixesStaged = "fixes-staged",
        Reply = "reply",
        Switch = "switch",
        ConflictsSolved = "conflicts-solved",
        ConflictsCall = "conflicts-call",
        Open = "open",
        Ack = "ack",
        Settled = "settled",
        YourCall = "your-call",
        Change = "change",
        Claim = "claim",
        Unclaim = "unclaim",
        Now = "now",
        NetFailed = "net-failed",
        PostReplies = "post-replies",
        Waiting = "waiting",
        Threads = "threads",
        Resolve = "resolve",
        ReviewNow = "review-now",
        ReviewMine = "review-mine",
        ReviewStop = "review-stop",
        QueueOrder = "queue-order",
        Review = "review",
        Wait = "wait",
        Unwait = "unwait",
        CheckStaged = "check-staged",
        CheckCall = "check-call",
        Jira = "jira",
        Ticketboard = "ticketboard",
        Tickets = "tickets",
        Step = "step",
        PrStaged = "pr-staged",
        PrEdit = "pr-edit",
        Ask = "ask",
        Unask = "unask",
        Question = "question",
        Decided = "decided",
        Decision = "decision",
        Repo = "repo",
        TicketNeeded = "ticket-needed",
        TicketNeededDone = "ticket-needed-done",
        TicketReopen = "ticket-reopen",
        TicketStart = "ticket-start",
        ClaimTicket = "claim-ticket",
        Claims = "claims",
        UnclaimTicket = "unclaim-ticket",
        Yield = "yield",
        NotifyTest = "notify-test",
        AutoReviewHours = "auto-review-hours",
        Switches = "switches",
        Config = "config",
        Rules = "rules",
        Install = "install",
        Uninstall = "uninstall",
        Setup = "setup",
        UiKit = "ui-kit",
        Window = "window",
        Watch = "watch",
        Update = "update",
        Writing = "writing",
        /// Keep the unsaved changes of a PR's checkout that no session works in.
        CheckoutKeep = "checkout-keep",
        /// Throw them away.
        CheckoutThrow = "checkout-throw",
        /// An old word of the fix session: it only names the word that replaced it.
        NotMine = "not-mine",
        /// An old word of the fix session.
        Comment = "comment",
        /// An old word of the fix session.
        ChangeDone = "change-done",
    }
}

impl Word {
    /// True for an old word of the fix session: `prw` answers it with the one line that names its new word.
    pub fn retired(self) -> bool {
        matches!(self, Word::NotMine | Word::Comment | Word::ChangeDone)
    }

    /// False for the words `help` leaves out: the old words and the two presses of a checkout's unsaved changes.
    pub fn listed(self) -> bool {
        !self.retired() && !matches!(self, Word::CheckoutKeep | Word::CheckoutThrow)
    }
}

impl std::fmt::Display for Word {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(self.as_str())
    }
}
