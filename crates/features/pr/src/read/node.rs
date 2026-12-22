use crate::conversation::{teammate, Conversation};
use crate::latercommits::LaterCommits;
use crate::picture::{
    AskEvent, BranchState, Checks, FailedCheck, MergeFacts, Picture, Review, Say, StaleMain, Thread,
};
use prw_core::githost::remotepr::{
    Author, Context, RemotePr, Reviewer, Say as Line, ThreadNode, TimelineEvent,
};
use prw_core::githost::HeadRef;
use prw_types::prkey::PrKey;

const SHORT_MARKERS: [&str; 3] = [
    "<!-- pr-watch:failing-checks-comment -->",
    "<!-- pr-watch:conflict-suggestions -->",
    "<!-- pr-watch:out-of-date -->",
];

const NOT_TICKETS: [&str; 26] = [
    "AES", "CVE", "GH", "GHSA", "GO", "HTTP", "ISO", "JDK", "JEP", "PR", "PYSEC", "RFC", "RHSA",
    "RSA", "SHA", "SSL", "TLS", "UTF", "BUGFIX", "CHORE", "FEAT", "FEATURE", "FIX", "HOTFIX",
    "JAVA", "NODE",
];

fn login(author: Option<&Author>) -> &str {
    author.map_or("", |one| &one.login)
}

fn name(author: Option<&Author>) -> &str {
    author
        .and_then(|one| one.name.as_deref())
        .unwrap_or_default()
}

fn first_found(words: [&str; 2]) -> &str {
    words
        .into_iter()
        .find(|word| !word.is_empty())
        .unwrap_or_default()
}

pub struct Node<'a> {
    pull: &'a RemotePr,
    name: &'a str,
    me: &'a str,
    teams: Option<&'a [String]>,
}

impl<'a> Node<'a> {
    pub fn of(name: &'a str, me: &'a str, pull: &'a RemotePr) -> Node<'a> {
        Node {
            pull,
            name,
            me,
            teams: Some(&[]),
        }
    }

    #[must_use]
    pub fn with_teams(mut self, teams: Option<&'a [String]>) -> Self {
        self.teams = teams;
        self
    }

    fn is_me(&self, login: &str) -> bool {
        !self.me.is_empty() && login.eq_ignore_ascii_case(self.me)
    }

    fn reviews(&self) -> Vec<Review> {
        let reviews = self.pull.talk.reviews.nodes.iter();
        let kept = reviews.map(|review| Review {
            by: login(review.author.as_ref()).into(),
            state: review.state.clone(),
            head: review
                .commit
                .as_ref()
                .and_then(|commit| commit.oid.parse().ok()),
            mine: self.is_me(login(review.author.as_ref())),
            by_a_person: teammate(review.author.as_ref(), &review.body, self.me)
                && review.author.is_some()
                && Thread::is_collaborator(&review.author_association),
            url: review.url.clone(),
            at: review.submitted_at.clone().unwrap_or_default(),
            lock: crate::lockline::of(&review.body),
        });
        kept.collect()
    }

    pub fn picture(&self) -> (Picture, Option<(prw_types::GitLogin, String)>) {
        let (pull, me) = (self.pull, self.me);
        let author = login(pull.author.as_ref());
        let is_me = |login: &str| self.is_me(login);
        let reviews = self.reviews();
        let conversation = Conversation::of(&pull.talk, &pull.review_threads.nodes, me);
        let (mut findings, mut unanswered, mut my_resolved) = (0, 0, 0);
        let (mut threads, mut resolved_threads) = (Vec::new(), Vec::new());
        for thread in &pull.review_threads.nodes {
            let first = thread.comments.nodes.first();
            if is_me(login(first.and_then(|one| one.author.as_ref()))) {
                let open = !thread.is_resolved;
                findings += u32::from(open);
                my_resolved += u32::from(!open);
                unanswered += u32::from(open && self.answered(thread));
            } else if thread.is_resolved {
                resolved_threads.push(self.open_thread(thread, first));
            } else {
                threads.push(self.open_thread(thread, first));
            }
        }
        threads.extend(conversation.threads());
        let (approvals, changes_url) = verdicts(&reviews);
        let waits = if changes_url.is_some() {
            vec!["changes requested".into()]
        } else {
            Vec::new()
        };
        let changes_url = changes_url.unwrap_or_default().to_string();
        let pr_key = self.name.parse().map_or_else(
            |_| PrKey::empty(pull.number),
            |repo| PrKey::of(repo, pull.number),
        );
        let mut picture = Picture {
            key: pr_key.to_string(),
            author: author.into(),
            mine: is_me(author),
            size: self.size(),
            flags: crate::picture::PrFlags {
                review_requested: pull.review_requests.nodes.iter().any(|request| {
                    matches!(&request.requested_reviewer, Some(Reviewer::User { login }) if is_me(login))
                }),
                draft: pull.flags.is_draft,
                ..crate::picture::PrFlags::default()
            },
            team_ask: crate::picture::TeamAsk {
                team_requested: pull.review_requests.nodes.iter().any(|request| {
                    matches!(&request.requested_reviewer, Some(Reviewer::Team { slug }) if self.teams.into_iter().flatten().any(|mine| mine.eq_ignore_ascii_case(slug)))
                }),
                unread: self.teams.is_none(),
            },
            merged: pull.merged,
            closed: pull.closed,
            head: pull.head_ref_oid.parse().ok(),
            base: pull.base_ref_name.clone(),
            title: pull.title.clone(),
            created_at: pull.created_at.clone(),
            updated_at: pull.updated_at.clone(),
            description: pull.body.clone(),
            branch: pull.head_ref_name.clone(),
            merged_by: pull
                .merged_by
                .as_ref()
                .map(|by| by.login.clone())
                .unwrap_or_default(),
            merge_commit: pull
                .merge_commit
                .as_ref()
                .and_then(|commit| commit.oid.parse().ok()),
            merged_at: pull.merged_at.clone().unwrap_or_default(),
            branch_state: self.branch_state(),
            checks: self.checks(),
            findings,
            unanswered,
            teammate_comments: u32::try_from(threads.iter().filter(|t| !t.answered).count())
                .unwrap_or(u32::MAX),
            threads,
            resolved_threads,
            my_resolved,
            approvals,
            requested: pull
                .review_requests
                .nodes
                .iter()
                .filter_map(|request| request.requested_reviewer.as_ref()?.person_or_team())
                .map(String::from)
                .collect(),
            asks: self.asks(),
            waits,
            commits: u32::try_from(pull.commits.total_count).unwrap_or(u32::MAX),
            changes_url,
            stale_main: self.stale_main(),
            said: conversation.said(),
            resolved: conversation.resolved(),
            others_resolved: conversation.others_resolved(),
            kept_comments: conversation.marked(&SHORT_MARKERS),
            reviews,
            ticket: self.ticket(),
            merge_facts: MergeFacts {
                review_decision: pull.review_decision.clone().unwrap_or_default(),
                ..MergeFacts::default()
            },
            ..Picture::default()
        };
        picture.take_merge(&pull.mergeable, &pull.merge_state_status);
        let name = name(pull.author.as_ref());
        let who = (!name.is_empty())
            .then(|| author.parse().ok().map(|login| (login, name.to_string())))
            .flatten();
        (picture, who)
    }

    fn branch_state(&self) -> BranchState {
        let pull = self.pull;
        let tip = pull.head_ref.as_ref().map(|head| &head.tip);
        BranchState {
            fork: pull.flags.is_cross_repository,
            branch_there: tip.is_some(),
            branch_tip: tip.map(|tip| tip.oid.clone()),
            later: tip
                .filter(|_| pull.merged)
                .map(|tip| {
                    LaterCommits::after(
                        &pull.head_ref_oid,
                        &tip.history.nodes,
                        HeadRef::HISTORY_ASKED,
                    )
                })
                .unwrap_or_default(),
        }
    }

    fn asks(&self) -> Vec<AskEvent> {
        let events = self.pull.timeline_items.nodes.iter();
        events
            .filter_map(|event| {
                let (at, reviewer, removed) = match event {
                    TimelineEvent::ReviewRequestedEvent {
                        created_at,
                        requested_reviewer,
                    } => (created_at, requested_reviewer, false),
                    TimelineEvent::ReviewRequestRemovedEvent {
                        created_at,
                        requested_reviewer,
                    } => (created_at, requested_reviewer, true),
                };
                Some(AskEvent {
                    login: reviewer.as_ref()?.person_or_team()?.into(),
                    at: at.clone(),
                    removed,
                })
            })
            .collect()
    }

    fn answered(&self, thread: &ThreadNode) -> bool {
        let last = thread.last.nodes.last();
        self.is_me(login(last.and_then(|one| one.author.as_ref())))
    }

    fn last_comments(&self, thread: &ThreadNode) -> Vec<Say> {
        let mut said = &thread.last.nodes;
        if said.is_empty() {
            said = &thread.comments.nodes;
        }
        let from = said.len().saturating_sub(3);
        said[from..]
            .iter()
            .map(|one| Say {
                by: login(one.author.as_ref()).into(),
                name: name(one.author.as_ref()).into(),
                mine: self.is_me(login(one.author.as_ref())),
                text: prw_store::keep::Say::unmarked(&one.body),
                at: one.created_at.clone(),
                url: one.url.clone(),
                id: one.database_id.unwrap_or(0),
            })
            .collect()
    }

    fn open_thread(&self, thread: &ThreadNode, first: Option<&Line>) -> Thread {
        let of_first = |read: fn(&Line) -> &String| first.map(read).cloned().unwrap_or_default();
        let author = first.and_then(|one| one.author.as_ref());
        let who = login(author);
        let is_bot = author.is_some_and(|one| one.kind == "Bot") || who.ends_with("[bot]");
        Thread {
            id: thread.id.clone(),
            by: who.into(),
            name: name(author).into(),
            path: thread.path.clone(),
            line: u32::try_from(thread.line.unwrap_or(0)).unwrap_or(0),
            flags: crate::picture::ThreadFlags {
                outdated: thread.is_outdated,
                ..Default::default()
            },
            body: of_first(|one| &one.body),
            url: of_first(|one| &one.url),
            at: of_first(|one| &one.created_at),
            answered: self.answered(thread),
            author_association: of_first(|one| &one.author_association),
            bot: is_bot,
            comments: self.last_comments(thread),
            ..Thread::default()
        }
    }

    fn size(&self) -> u32 {
        u32::try_from(self.pull.additions.saturating_add(self.pull.deletions)).unwrap_or(u32::MAX)
    }

    fn checks(&self) -> Checks {
        let mut checks = Checks::default();
        for context in self.pull.contexts() {
            let name = context.name().trim();
            if name.eq_ignore_ascii_case("stale main") {
                continue;
            }
            if !name.is_empty() {
                checks.total += 1;
            }
            let required = context.required();
            let (status, conclusion, state) =
                (context.status(), context.conclusion(), context.state());
            if [
                "FAILURE",
                "TIMED_OUT",
                "CANCELLED",
                "ACTION_REQUIRED",
                "STARTUP_FAILURE",
                "ERROR",
            ]
            .contains(&conclusion)
                || ["FAILURE", "ERROR"].contains(&state)
            {
                let failed = FailedCheck {
                    name: context.name().into(),
                    url: context.url().into(),
                    at: context.at().into(),
                };
                if required {
                    checks.failing += 1;
                    checks.rows.push(failed);
                } else {
                    checks.optional.push(failed);
                }
            } else if (!status.is_empty() && status != "COMPLETED")
                || ["PENDING", "EXPECTED"].contains(&state)
            {
                checks.pending += u32::from(required);
                if required {
                    checks.running.push(name.into());
                }
            } else if !name.is_empty() {
                checks.passed += 1;
            }
        }
        checks
    }

    fn stale_main(&self) -> Option<StaleMain> {
        let context = self
            .pull
            .contexts()
            .iter()
            .find(|context| context.name().trim().eq_ignore_ascii_case("stale main"))?;
        let word = if matches!(context, Context::StatusContext { .. }) {
            match context.state() {
                "SUCCESS" => "green",
                "PENDING" | "EXPECTED" => "pending",
                _ => "red",
            }
        } else if context.status() != "COMPLETED" {
            "pending"
        } else if ["SUCCESS", "NEUTRAL", "SKIPPED"].contains(&context.conclusion()) {
            "green"
        } else {
            "red"
        };
        Some(StaleMain {
            state: word.into(),
            text: context.description().chars().take(200).collect(),
            at: first_found([context.started(), context.at()]).into(),
        })
    }

    pub fn ticket(&self) -> Option<prw_types::TicketKey> {
        Self::ticket_in(&self.pull.head_ref_name, &self.pull.title, &self.pull.body)
    }

    pub fn ticket_in(branch: &str, title: &str, body: &str) -> Option<prw_types::TicketKey> {
        keys(branch, true)
            .into_iter()
            .chain(keys(title, false))
            .chain(keys(body, false))
            .find_map(|key| key.parse().ok())
    }
}

fn verdicts(reviews: &[Review]) -> (u32, Option<&str>) {
    let mut last: Vec<&Review> = Vec::new();
    for review in reviews
        .iter()
        .filter(|r| ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"].contains(&r.state.as_str()))
    {
        last.retain(|kept| kept.by != review.by);
        last.push(review);
    }
    let approvals = last.iter().filter(|r| r.state == "APPROVED").count();
    (
        u32::try_from(approvals).unwrap_or(0),
        last.iter()
            .rfind(|r| r.state == "CHANGES_REQUESTED" && !(r.mine && r.lock.is_some()))
            .map(|r| r.url.as_str()),
    )
}

fn keys(text: &str, branch: bool) -> Vec<String> {
    let bytes = text.as_bytes();
    let alnum = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_alphanumeric);
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let starts = !at.checked_sub(1).is_some_and(alnum);
        let part_start = at == 0 || bytes[at - 1] == b'/';
        let upper = bytes[at].is_ascii_uppercase();
        let lower = branch && part_start && bytes[at].is_ascii_lowercase();
        if starts && (upper || lower) {
            if let Some(end) = key_end(bytes, at, upper) {
                let key = text[at..end].to_ascii_uppercase();
                let after = bytes.get(end).copied();
                let closes = if upper {
                    !alnum(end)
                } else {
                    after.is_none_or(|c| b"-_/.".contains(&c))
                };
                if closes
                    && key
                        .split('-')
                        .next()
                        .is_some_and(|project| !NOT_TICKETS.contains(&project))
                {
                    found.push(key);
                }
                at = end;
                continue;
            }
        }
        at += 1;
    }
    found
}

fn key_end(bytes: &[u8], from: usize, upper: bool) -> Option<usize> {
    let word = |c: &u8| {
        c.is_ascii_digit()
            || c == &b'_'
            || if upper {
                c.is_ascii_uppercase()
            } else {
                c.is_ascii_lowercase()
            }
    };
    let mut at = from + 1;
    while bytes.get(at).is_some_and(word) {
        at += 1;
    }
    if at == from + 1 || bytes.get(at) != Some(&b'-') {
        return None;
    }
    let digits = at + 1;
    let mut end = digits;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    (end > digits).then_some(end)
}

#[cfg(test)]
#[path = "tests/node.rs"]
mod tests;
