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
        if self.repeats_a_learned_name() {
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
            .and_then(|text| text.strip_suffix(self.name))
            .is_some_and(|text| Self::ends_with_words(text, Self::LEARNED))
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
