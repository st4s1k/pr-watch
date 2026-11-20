//! One PR's GraphQL node as its picture: every fact the states act on, and the author's name for the week's memory.
//! The Jira key a PR names: in its branch, then its title, then its description. A key is `ABC-123` on its own; in a
//! branch the lower-case `abc-123` at the start of a part counts too. Ids of other things (CVE-2026-1, SHA-256) are no
//! tickets.
use crate::conversation::Conversation;
use crate::picture::{Checks, FailedCheck, Picture, Review, Say, StaleMain, Thread};
use prw_core::prkey::PrKey;
use serde_json::Value;

/// The marker lines of the comments the short passes leave (the kinds of `reviews/src/short.rs` name them too).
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

fn text<'a>(node: &'a Value, path: &[&str]) -> &'a str {
    path.iter()
        .try_fold(node, |at, key| at.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn list<'a>(node: &'a Value, path: &[&str]) -> &'a [Value] {
    path.iter()
        .try_fold(node, |at, key| at.get(key))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// One PR's node of the GraphQL answer, read for `me` in the repo `name`.
pub(super) struct Node<'a> {
    node: &'a Value,
    name: &'a str,
    me: &'a str,
}

impl<'a> Node<'a> {
    pub fn of(name: &'a str, me: &'a str, node: &'a Value) -> Node<'a> {
        Node { node, name, me }
    }

    fn is_me(&self, login: &str) -> bool {
        !self.me.is_empty() && login.eq_ignore_ascii_case(self.me)
    }

    /// The picture of the PR `name#number` and the author's (login, name) when GitHub gave one; none when GitHub gave
    /// no head, so there is nothing to compare.
    pub fn picture(&self) -> Option<(Picture, Option<(String, String)>)> {
        let (node, name, me) = (self.node, self.name, self.me);
        if text(node, &["headRefOid"]).is_empty() {
            return None;
        }
        let author = text(node, &["author", "login"]);
        let is_me = |login: &str| self.is_me(login);
        let reviews: Vec<Review> = list(node, &["reviews", "nodes"])
            .iter()
            .map(|review| Review {
                by: text(review, &["author", "login"]).into(),
                state: text(review, &["state"]).into(),
                head: text(review, &["commit", "oid"]).into(),
                mine: is_me(text(review, &["author", "login"])),
                url: text(review, &["url"]).into(),
                at: text(review, &["submittedAt"]).into(),
                lock: crate::lockline::of(text(review, &["body"])),
            })
            .collect();
        let (mut findings, mut unanswered) = (0, 0);
        let (mut threads, mut resolved_threads) = (Vec::new(), Vec::new());
        for thread in list(node, &["reviewThreads", "nodes"]) {
            let first = &thread["comments"]["nodes"][0];
            if is_me(text(first, &["author", "login"])) {
                let open = !thread["isResolved"].as_bool().unwrap_or(false);
                findings += u32::from(open);
                unanswered += u32::from(
                    open && is_me(text(
                        thread["last"]["nodes"]
                            .as_array()
                            .and_then(|nodes| nodes.last())
                            .unwrap_or(&Value::Null),
                        &["author", "login"],
                    )),
                );
            } else if thread["isResolved"].as_bool().unwrap_or(false) {
                resolved_threads.push(self.open_thread(thread, first));
            } else {
                threads.push(self.open_thread(thread, first));
            }
        }
        threads.extend(Conversation::of(node, me).threads());
        let picture = Picture {
            key: PrKey::new(name, node["number"].as_u64().unwrap_or(0)).to_string(),
            author: author.into(),
            mine: is_me(author),
            size: self.size(),
            review_requested: list(node, &["reviewRequests", "nodes"])
                .iter()
                .any(|request| is_me(text(request, &["requestedReviewer", "login"]))),
            merged: node["merged"].as_bool().unwrap_or(false),
            closed: node["closed"].as_bool().unwrap_or(false),
            draft: node["isDraft"].as_bool().unwrap_or(false),
            head: text(node, &["headRefOid"]).into(),
            base: text(node, &["baseRefName"]).into(),
            title: text(node, &["title"]).into(),
            created_at: text(node, &["createdAt"]).into(),
            updated_at: text(node, &["updatedAt"]).into(),
            description: text(node, &["body"]).into(),
            branch: text(node, &["headRefName"]).into(),
            merged_by: text(node, &["mergedBy", "login"]).into(),
            merge_commit: text(node, &["mergeCommit", "oid"]).into(),
            merged_at: text(node, &["mergedAt"]).into(),
            fork: node["isCrossRepository"].as_bool().unwrap_or(false),
            branch_there: node["headRef"].is_object(),
            behind_main: text(node, &["mergeStateStatus"]) == "BEHIND",
            conflicts: text(node, &["mergeable"]) == "CONFLICTING",
            unsure: !matches!(text(node, &["mergeable"]), "MERGEABLE" | "CONFLICTING"),
            checks: self.checks(),
            findings,
            unanswered,
            teammate_comments: u32::try_from(threads.iter().filter(|t| !t.answered).count())
                .unwrap_or(u32::MAX),
            threads,
            resolved_threads,
            approvals: verdicts(&reviews).0,
            requested: list(node, &["reviewRequests", "nodes"])
                .iter()
                .map(|request| &request["requestedReviewer"])
                .filter_map(|who| {
                    Some(text(who, &["login"]).to_string())
                        .filter(|login| !login.is_empty() && !login.ends_with("[bot]"))
                        .or_else(|| {
                            Some(text(who, &["slug"]).to_string()).filter(|slug| !slug.is_empty())
                        })
                })
                .collect(),
            waits: if verdicts(&reviews).1.is_some() {
                vec!["changes requested".into()]
            } else {
                Vec::new()
            },
            commits: u32::try_from(node["commits"]["totalCount"].as_u64().unwrap_or(0))
                .unwrap_or(u32::MAX),
            changes_url: verdicts(&reviews).1.unwrap_or_default().into(),
            stale_main: self.stale_main(),
            said: Conversation::of(node, me).said(),
            resolved: Conversation::of(node, me).resolved(),
            others_resolved: Conversation::of(node, me).others_resolved(),
            kept_comments: Conversation::of(node, me).marked(&SHORT_MARKERS),
            reviews,
            ticket: self.ticket(),
            merge_state: text(node, &["mergeStateStatus"]).into(),
            ..Picture::default()
        };
        let name = text(node, &["author", "name"]);
        let who = (!author.is_empty() && !name.is_empty())
            .then(|| (author.to_string(), name.to_string()));
        Some((picture, who))
    }

    /// The last three comments of a thread, oldest first: what GitHub gave as the thread's `last`, else the comments it
    /// gave (a thread of fewer comments is all there is).
    fn last_comments(&self, thread: &Value) -> Vec<Say> {
        let given = |name: &str| list(&thread[name], &["nodes"]).to_vec();
        let mut said = given("last");
        if said.is_empty() {
            said = given("comments");
        }
        let from = said.len().saturating_sub(3);
        said[from..]
            .iter()
            .map(|one| Say {
                by: text(one, &["author", "login"]).into(),
                name: text(one, &["author", "name"]).into(),
                mine: self.is_me(text(one, &["author", "login"])),
                text: text(one, &["body"]).into(),
                at: text(one, &["createdAt"]).into(),
                url: text(one, &["url"]).into(),
                id: one["databaseId"].as_u64().unwrap_or(0),
            })
            .collect()
    }

    /// A teammate's thread: where it is, its first comment and its last three.
    fn open_thread(&self, thread: &Value, first: &Value) -> Thread {
        Thread {
            id: text(thread, &["id"]).into(),
            by: text(first, &["author", "login"]).into(),
            name: text(first, &["author", "name"]).into(),
            path: text(thread, &["path"]).into(),
            line: u32::try_from(thread["line"].as_u64().unwrap_or(0)).unwrap_or(0),
            outdated: thread["isOutdated"].as_bool().unwrap_or(false),
            body: text(first, &["body"]).into(),
            url: text(first, &["url"]).into(),
            at: text(first, &["createdAt"]).into(),
            answered: self.is_me(text(
                thread["last"]["nodes"]
                    .as_array()
                    .and_then(|nodes| nodes.last())
                    .unwrap_or(&Value::Null),
                &["author", "login"],
            )),
            comments: self.last_comments(thread),
            ..Thread::default()
        }
    }

    /// Lines added plus lines deleted.
    fn size(&self) -> u32 {
        let lines = |key: &str| self.node[key].as_u64().unwrap_or(0);
        u32::try_from(lines("additions") + lines("deletions")).unwrap_or(u32::MAX)
    }

    /// The checks of the last commit: the required ones that failed or have not finished, the optional ones that failed,
    /// and how many passed.
    fn checks(&self) -> Checks {
        let mut checks = Checks::default();
        for context in list(
            &self.node["commits"]["nodes"][0],
            &["commit", "statusCheckRollup", "contexts", "nodes"],
        ) {
            let name = check_name(context);
            // the repo's Stale main check is a pill of its own (`stale_main`), never a check, red or not
            if name.eq_ignore_ascii_case("stale main") {
                continue;
            }
            if !name.is_empty() {
                checks.total += 1;
            }
            let required = context["isRequired"].as_bool().unwrap_or(false);
            let (status, conclusion, state) = (
                text(context, &["status"]),
                text(context, &["conclusion"]),
                text(context, &["state"]),
            );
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
                // a check run and a status context name the same things differently
                let either = |run: &str, status: &str| {
                    [run, status]
                        .iter()
                        .map(|key| text(context, &[key]))
                        .find(|found| !found.is_empty())
                        .unwrap_or_default()
                        .to_string()
                };
                let failed = FailedCheck {
                    name: either("name", "context"),
                    url: either("detailsUrl", "targetUrl"),
                    at: either("completedAt", "createdAt"),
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
            } else if !name.is_empty() {
                checks.passed += 1;
            }
        }
        checks
    }

    /// The repo's own "Stale main" check of the last commit (a status or a check run of that name), never CI.
    fn stale_main(&self) -> Option<StaleMain> {
        let contexts = list(
            &self.node["commits"]["nodes"][0],
            &["commit", "statusCheckRollup", "contexts", "nodes"],
        );
        let context = contexts
            .iter()
            .find(|context| check_name(context).eq_ignore_ascii_case("stale main"))?;
        let (status, conclusion, state) = (
            text(context, &["status"]),
            text(context, &["conclusion"]),
            text(context, &["state"]),
        );
        let word = if context.get("context").is_some() {
            match state {
                "SUCCESS" => "green",
                "PENDING" | "EXPECTED" => "pending",
                _ => "red",
            }
        } else if status != "COMPLETED" {
            "pending"
        } else if ["SUCCESS", "NEUTRAL", "SKIPPED"].contains(&conclusion) {
            "green"
        } else {
            "red"
        };
        let at = ["startedAt", "completedAt", "createdAt"]
            .iter()
            .map(|key| text(context, &[key]))
            .find(|found| !found.is_empty())
            .unwrap_or_default();
        Some(StaleMain {
            state: word.into(),
            text: text(context, &["description"]).chars().take(200).collect(),
            at: at.into(),
        })
    }

    /// The key of the first place that names one: the branch, then the title, then the description.
    pub fn ticket(&self) -> String {
        let node = self.node;
        keys(text(node, &["headRefName"]), true)
            .into_iter()
            .next()
            .or_else(|| keys(text(node, &["title"]), false).into_iter().next())
            .or_else(|| keys(text(node, &["body"]), false).into_iter().next())
            .unwrap_or_default()
    }
}

/// A check's name: a status context's or a check run's, trimmed.
fn check_name(context: &Value) -> &str {
    ["context", "name"]
        .iter()
        .map(|key| text(context, &[key]))
        .find(|found| !found.is_empty())
        .unwrap_or_default()
        .trim()
}

/// (people whose last verdict approves, the page of the latest review that still asks for changes). A comment is no
/// verdict.
fn verdicts(reviews: &[Review]) -> (u32, Option<&str>) {
    let mut last: Vec<(&str, &str, &str)> = Vec::new();
    for review in reviews
        .iter()
        .filter(|r| ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"].contains(&r.state.as_str()))
    {
        last.retain(|(by, _, _)| *by != review.by);
        last.push((&review.by, &review.state, &review.url));
    }
    let approvals = last
        .iter()
        .filter(|(_, state, _)| *state == "APPROVED")
        .count();
    (
        u32::try_from(approvals).unwrap_or(0),
        last.iter()
            .rfind(|(_, state, _)| *state == "CHANGES_REQUESTED")
            .map(|(_, _, url)| *url),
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

/// Where a key that starts at `from` ends: letters, digits and `_`, a `-`, digits.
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
