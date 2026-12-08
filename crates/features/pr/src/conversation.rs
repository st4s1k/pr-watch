use prw_store::keep;
use prw_types::footer::Footer;

use crate::answer::{Author, ReviewNode, Talk, ThreadNode, AUTHOR};
use crate::named::Comment;
use crate::picture::{Resolved, Said, Thread};

fn few(state: &str) -> Option<usize> {
    match state {
        "COMMENTED" | "CHANGES_REQUESTED" => Some(4),
        "APPROVED" => Some(8),
        _ => None,
    }
}

fn login(author: Option<&Author>) -> &str {
    author.map_or("", |one| &one.login)
}

fn marked(body: &str) -> bool {
    body.contains("<!-- pr-watch:")
}

fn answering(body: &str) -> bool {
    !marked(body) || keep::Say::is_reply_marked(body)
}

fn own(body: &str) -> bool {
    let body = body.trim_end();
    marked(body)
        || Footer::ALL
            .iter()
            .any(|footer| body.ends_with(footer.text()))
}

fn bot(author: Option<&Author>) -> bool {
    author.is_some_and(|one| one.kind == "Bot") || login(author).ends_with("[bot]")
}

fn mine(author: Option<&Author>, me: &str) -> bool {
    login(author).eq_ignore_ascii_case(me)
}

fn teammate(author: Option<&Author>, body: &str, me: &str) -> bool {
    !mine(author, me) && !bot(author) && !own(body)
}

fn wordless(review: &ReviewNode) -> bool {
    matches!(review.state.as_str(), "APPROVED" | "DISMISSED") && review.body.trim().is_empty()
}

fn given(review: &ReviewNode) -> &str {
    review
        .submitted_at
        .as_deref()
        .filter(|at| !at.is_empty())
        .unwrap_or(&review.created_at)
}

struct Place<'a> {
    kind: &'a str,
    at: &'a str,
}

struct Words<'a> {
    id: &'a str,
    author: Option<&'a Author>,
    body: &'a str,
    url: &'a str,
}

fn say(words: &Words<'_>, place: &Place<'_>, approved: bool) -> Thread {
    Thread {
        id: words.id.into(),
        by: login(words.author).into(),
        name: words
            .author
            .and_then(|one| one.name.clone())
            .unwrap_or_default(),
        body: words.body.into(),
        url: words.url.into(),
        at: place.at.into(),
        kind: place.kind.into(),
        flags: crate::picture::ThreadFlags {
            approved,
            ..Default::default()
        },
        ..Thread::default()
    }
}

pub struct Conversation<'a> {
    talk: &'a Talk,
    resolvable: &'a [ThreadNode],
    me: &'a str,
}

impl<'a> Conversation<'a> {
    pub fn of(talk: &'a Talk, resolvable: &'a [ThreadNode], me: &'a str) -> Conversation<'a> {
        Conversation {
            talk,
            resolvable,
            me,
        }
    }

    pub fn fields() -> String {
        format!(
            "comments(last: 100) {{ totalCount nodes {{ id url createdAt body isMinimized {AUTHOR} }} }} \
             reviews(last: 100) {{ totalCount nodes {{ id url state body submittedAt createdAt {AUTHOR} commit {{ oid }} }} }} "
        )
    }

    pub fn marked(&self, markers: &[&str]) -> Vec<(String, String)> {
        self.talk
            .comments
            .nodes
            .iter()
            .filter(|c| mine(c.author.as_ref(), self.me))
            .filter_map(|c| {
                let id = c.url.rsplit_once("issuecomment-")?.1;
                let marker = markers
                    .iter()
                    .find(|marker| c.body.lines().any(|line| line.trim() == **marker))?;
                Some((id.to_string(), (*marker).to_string()))
            })
            .collect()
    }

    pub fn threads(&self) -> Vec<Thread> {
        let me = self.me;
        let mut found: Vec<Thread> = self
            .talk
            .comments
            .nodes
            .iter()
            .filter(|c| !c.is_minimized && teammate(c.author.as_ref(), &c.body, me))
            .map(|c| {
                let words = Words {
                    id: &c.id,
                    author: c.author.as_ref(),
                    body: &c.body,
                    url: &c.url,
                };
                let place = Place {
                    kind: "conversation",
                    at: &c.created_at,
                };
                say(&words, &place, false)
            })
            .collect();
        for review in &self.talk.reviews.nodes {
            let Some(few) = few(&review.state) else {
                continue;
            };
            if review.state == "APPROVED" && self.inline_settled(&review.id) {
                continue;
            }
            let author = review.author.as_ref();
            if !teammate(author, &review.body, me) || review.body.split_whitespace().count() <= few
            {
                continue;
            }
            let words = Words {
                id: &review.id,
                author,
                body: &review.body,
                url: &review.url,
            };
            let place = Place {
                kind: "review",
                at: given(review),
            };
            found.push(say(&words, &place, review.state == "APPROVED"));
        }
        found.sort_by(|a, b| a.at.cmp(&b.at));
        for reply in self
            .talk
            .comments
            .nodes
            .iter()
            .filter(|c| mine(c.author.as_ref(), me) && answering(&c.body))
        {
            let comment = Comment::of(&reply.created_at, &reply.body);
            for id in comment.answers(&found) {
                if let Some(one) = found.iter_mut().find(|one| one.id == id) {
                    one.answered = true;
                }
            }
        }
        found
    }

    fn inline_settled(&self, review: &str) -> bool {
        let mut inline = self
            .resolvable
            .iter()
            .filter(|thread| {
                thread
                    .comments
                    .nodes
                    .first()
                    .and_then(|first| first.pull_request_review.as_ref())
                    .is_some_and(|of| of.id == review)
            })
            .peekable();
        inline.peek().is_some()
            && inline.all(|thread| {
                thread.is_resolved
                    || thread
                        .last
                        .nodes
                        .last()
                        .is_some_and(|say| mine(say.author.as_ref(), self.me))
            })
    }

    pub fn said(&self) -> Vec<Said> {
        let me = self.me;
        let mut found = Vec::new();
        let mut note = |by: Option<&Author>, url: &str, kind: &str, at: &str| {
            found.push(Said {
                by: login(by).to_string(),
                at: at.to_string(),
                kind: kind.to_string(),
                url: url.to_string(),
            });
        };
        for comment in &self.talk.comments.nodes {
            let author = comment.author.as_ref();
            if !comment.is_minimized && teammate(author, &comment.body, me) {
                note(author, &comment.url, "comment", &comment.created_at);
            }
        }
        for review in &self.talk.reviews.nodes {
            let author = review.author.as_ref();
            if review.state != "PENDING" && teammate(author, &review.body, me) && !wordless(review)
            {
                note(author, &review.url, "review", given(review));
            }
        }
        for thread in self.resolvable {
            let first = thread.comments.nodes.first().and_then(|c| c.database_id);
            for one in &thread.last.nodes {
                let author = one.author.as_ref();
                if !login(author).is_empty() && teammate(author, &one.body, me) {
                    let own_first = first.is_some() && one.database_id == first;
                    let kind = if own_first { "comment" } else { "reply" };
                    note(author, &one.url, kind, &one.created_at);
                }
            }
        }
        found.sort_by(|a, b| a.at.cmp(&b.at));
        found
    }

    pub fn resolved(&self) -> Vec<Resolved> {
        self.resolved_where(true)
    }

    pub fn others_resolved(&self) -> Vec<Resolved> {
        self.resolved_where(false)
    }

    fn resolved_where(&self, yours: bool) -> Vec<Resolved> {
        let me = self.me;
        self.resolvable
            .iter()
            .filter(|thread| thread.is_resolved)
            .map(|thread| (thread, thread.comments.nodes.first()))
            .filter(|(_, first)| mine(first.and_then(|one| one.author.as_ref()), me) == yours)
            .map(|(thread, first)| Resolved {
                id: thread.id.clone(),
                by: thread
                    .resolved_by
                    .as_ref()
                    .map(|by| by.login.as_str())
                    .filter(|by| !by.is_empty())
                    .unwrap_or("someone")
                    .into(),
                text: first.map(|one| one.body.clone()).unwrap_or_default(),
                url: first.map(|one| one.url.clone()).unwrap_or_default(),
            })
            .filter(|one| !one.by.eq_ignore_ascii_case(me))
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/conversation.rs"]
mod tests;
