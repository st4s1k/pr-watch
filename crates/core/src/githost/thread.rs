use prw_types::gitlogin::GitLogin;

#[derive(Debug, PartialEq, Eq)]
pub struct Thread {
    pub id: String,
    pub resolved_by: Option<GitLogin>,
    pub outdated: bool,
    pub place: String,
    pub link: String,
    pub urls: Vec<String>,
    pub comments: Vec<(String, String)>,
}

impl Thread {
    pub const EXISTING: &str = "Already there: ";

    fn open_of<'a>(threads: &'a [Thread], me: &'a str) -> impl Iterator<Item = &'a str> {
        threads
            .iter()
            .filter(|thread| thread.resolved_by.is_none())
            .filter_map(|thread| thread.comments.first())
            .filter(move |(author, _)| author.eq_ignore_ascii_case(me))
            .map(|(_, body)| body.as_str())
    }

    pub fn any_open(threads: &[Thread], me: &str) -> bool {
        Self::open_of(threads, me).next().is_some()
    }

    pub fn all_resolved(threads: &[Thread], line: &str) -> bool {
        let anchors = Self::anchors(line);
        !anchors.is_empty()
            && anchors.iter().all(|anchor| {
                threads.iter().any(|thread| {
                    thread.resolved_by.is_some() && thread.link.ends_with(&format!("#{anchor}"))
                })
            })
    }

    fn anchors(line: &str) -> Vec<String> {
        const MARK: &str = "#discussion_r";
        line.split(MARK)
            .skip(1)
            .filter_map(|rest| {
                let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                (!digits.is_empty()).then(|| format!("discussion_r{digits}"))
            })
            .collect()
    }

    pub fn only_existing(threads: &[Thread], me: &str) -> bool {
        Self::any_open(threads, me)
            && Self::open_of(threads, me).all(|body| body.starts_with(Self::EXISTING))
    }
}

#[cfg(test)]
#[path = "../tests/thread.rs"]
mod tests;
