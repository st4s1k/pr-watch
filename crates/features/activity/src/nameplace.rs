use crate::bundlemask::BundleMask;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameOf {
    Repo,
    Reference,
}

struct Place {
    words: &'static str,
    holds: NameOf,
}

impl Place {
    const fn repo(words: &'static str) -> Self {
        Self {
            words,
            holds: NameOf::Repo,
        }
    }

    const fn reference(words: &'static str) -> Self {
        Self {
            words,
            holds: NameOf::Reference,
        }
    }
}

pub(crate) struct NamePlace<'a> {
    pub(crate) before: &'a str,
    pub(crate) name: &'a str,
    pub(crate) after: &'a str,
}

impl NamePlace<'_> {
    const LEARNED: &str = "learned-rules: ";
    const WORDS_BEFORE: [Place; 7] = [
        Place::repo("reading "),
        Place::repo("started in "),
        Place::repo("checkout in "),
        Place::repo("code search failed in "),
        Place::repo("repos."),
        Place::repo(Self::LEARNED),
        Place::reference("reference repo "),
    ];
    const WORDS_AFTER: [Place; 7] = [
        Place::repo(" recovered (failing since "),
        Place::repo(" still failing since "),
        Place::repo(": GitHub is signed in as "),
        Place::repo(": GitHub did not say who "),
        Place::repo(") added"),
        Place::repo(") edited"),
        Place::repo(") removed"),
    ];
    const CHANGED: &str = " changed";
    const SINCE_REVIEW: &str = " since its private review";
    const UNREAD_CHECKS: &str = ": its checks were not read: ";
    const ORIGIN_UNREADABLE: &str = "origin cannot be read for ";
    const ARROW: &str = " → ";

    pub(crate) fn settings_name_value<'a>(before: &str, rest: &'a str) -> Option<&'a str> {
        let before_line = before.rsplit('\n').next().unwrap_or(before);
        let rest_line = rest.lines().next()?;
        if Self::ends_with_repo_name_key(before_line) {
            let (value, _) = rest_line.split_once(Self::ARROW)?;
            return (!value.is_empty()).then_some(value);
        }
        let before_arrow = before_line.strip_suffix(Self::ARROW)?;
        let (key_part, old_value) = before_arrow.rsplit_once(".name: ")?;
        if old_value.contains(", ")
            || old_value.contains(Self::ARROW)
            || !Self::ends_with_repo_key_prefix(key_part)
        {
            return None;
        }
        let end = [", ", " ("]
            .into_iter()
            .filter_map(|sep| rest_line.find(sep))
            .min()
            .unwrap_or(rest_line.len());
        (end > 0).then_some(&rest_line[..end])
    }

    fn ends_with_repo_name_key(line: &str) -> bool {
        line.strip_suffix(".name: ")
            .is_some_and(Self::ends_with_repo_key_prefix)
    }

    fn ends_with_repo_key_prefix(text: &str) -> bool {
        let Some((prefix, repo)) = text.rsplit_once("repos.") else {
            return false;
        };
        !repo.is_empty()
            && !repo.contains(char::is_whitespace)
            && !prefix.ends_with(BundleMask::is_word_char)
    }

    pub(crate) fn holds(&self) -> Option<NameOf> {
        let place = Self::WORDS_BEFORE
            .iter()
            .find(|place| Self::ends_with_words(self.before, place.words))
            .or_else(|| {
                Self::WORDS_AFTER
                    .iter()
                    .find(|place| self.after.starts_with(place.words))
            });
        if let Some(place) = place {
            return Some(place.holds);
        }
        if self.repeats_a_learned_name() || self.is_unread_checks() || self.is_origin_unreadable() {
            return Some(NameOf::Repo);
        }
        self.is_in_a_changed_list().then_some(NameOf::Reference)
    }

    fn ends_with_words(text: &str, words: &str) -> bool {
        text.strip_suffix(words)
            .is_some_and(|start| !start.ends_with(BundleMask::is_word_char))
    }

    fn repeats_a_learned_name(&self) -> bool {
        self.before
            .strip_suffix(' ')
            .and_then(|text| {
                let len = self.name.len();
                (text.len() >= len
                    && text.as_bytes()[text.len() - len..]
                        .eq_ignore_ascii_case(self.name.as_bytes()))
                .then(|| &text[..text.len() - len])
            })
            .is_some_and(|text| Self::ends_with_words(text, Self::LEARNED))
    }

    fn is_unread_checks(&self) -> bool {
        self.after
            .lines()
            .next()
            .and_then(|line| line.strip_prefix(':'))
            .and_then(|line| line.split_once(Self::UNREAD_CHECKS))
            .is_some_and(|(branch, _)| !branch.is_empty() && !branch.contains(char::is_whitespace))
    }

    fn is_origin_unreadable(&self) -> bool {
        if !self.after.starts_with(": ") {
            return false;
        }
        let line = self.before.rsplit('\n').next().unwrap_or(self.before);
        let Some((_, rest)) = line.split_once(Self::ORIGIN_UNREADABLE) else {
            return false;
        };
        let Some((_, list)) = rest
            .split_once(" repo: ")
            .or_else(|| rest.split_once(" repos: "))
        else {
            return false;
        };
        list.is_empty() || list.ends_with("; ")
    }

    fn is_in_a_changed_list(&self) -> bool {
        self.after.starts_with(Self::CHANGED)
            && self
                .after
                .lines()
                .next()
                .and_then(|line| line.split_once(Self::SINCE_REVIEW))
                .is_some_and(|(list, _)| list.split(", ").all(|item| item.ends_with(Self::CHANGED)))
    }
}
