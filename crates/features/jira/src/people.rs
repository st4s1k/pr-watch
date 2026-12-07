use std::fmt;

use prw_core::jira::ticket::Person;
use prw_core::jira::Fail;
use prw_core::ticketboard::TicketBoard;

pub enum Match {
    One(Person),
    Nobody { word: String, names: Vec<String> },
    Several { name: String, ids: Vec<String> },
}

pub enum Unnamed {
    Several { name: String, ids: Vec<String> },
    Nobody { name: String, nearest: Vec<String> },
    Unsearched(Fail),
}

impl fmt::Display for Unnamed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Unnamed::Several { name, ids } => write!(
                f,
                "Jira has {} people named '{name}': {}. Ask your user in the chat which one",
                ids.len(),
                ids.join(", ")
            ),
            Unnamed::Nobody { name, nearest } => {
                let nearest = if nearest.is_empty() {
                    String::new()
                } else {
                    format!(" Nearest: {}.", nearest.join(", "))
                };
                write!(
                    f,
                    "nobody in Jira is named exactly '{name}'.{nearest} Ask your user in the chat who it is"
                )
            }
            Unnamed::Unsearched(fail) => write!(f, "could not search Jira's people: {fail}"),
        }
    }
}

impl Match {
    pub fn account_on(
        board: &dyn TicketBoard,
        name: &str,
    ) -> Result<(prw_types::AccountId, String), Unnamed> {
        Self::resolve(Self::find_on(board, name), name)
    }

    fn resolve(
        found: Result<Match, Fail>,
        name: &str,
    ) -> Result<(prw_types::AccountId, String), Unnamed> {
        let nobody = |nearest| Unnamed::Nobody {
            name: name.to_string(),
            nearest,
        };
        match found.map_err(Unnamed::Unsearched)? {
            Match::One(one) if one.display_name == name => match one.account_id {
                Some(id) => Ok((id, name.to_string())),
                None => Err(nobody(Vec::new())),
            },
            Match::One(other) => Err(nobody(vec![other.display_name])),
            Match::Nobody { names, .. } => Err(nobody(names)),
            Match::Several { name, ids } => Err(Unnamed::Several { name, ids }),
        }
    }

    pub fn find_on(board: &dyn TicketBoard, after: &str) -> Result<Match, Fail> {
        let word: String = after.chars().take_while(|c| c.is_alphanumeric()).collect();
        let people: Vec<Person> = board
            .find_people(&word)?
            .into_iter()
            .filter(|person| person.active)
            .collect();
        Ok(Self::pick(&people, &word, after))
    }

    fn pick(people: &[Person], word: &str, after: &str) -> Match {
        let longest = people
            .iter()
            .map(|one| one.display_name.as_str())
            .filter(|name| Self::fits(after, name))
            .max_by_key(|name| name.len());
        let Some(name) = longest else {
            let names = people.iter().map(|one| one.display_name.clone()).collect();
            return Match::Nobody {
                word: word.to_string(),
                names,
            };
        };
        let same: Vec<&Person> = people
            .iter()
            .filter(|one| one.display_name == name)
            .collect();
        match same.as_slice() {
            [one] => Match::One((*one).clone()),
            _ => Match::Several {
                ids: same
                    .iter()
                    .filter_map(|one| one.account_id.as_ref().map(ToString::to_string))
                    .collect(),
                name: name.to_string(),
            },
        }
    }

    pub fn is_account_id(value: &str) -> bool {
        value.contains(':') || (value.len() >= 24 && value.chars().all(|c| c.is_ascii_hexdigit()))
    }

    fn fits(after: &str, name: &str) -> bool {
        !name.is_empty()
            && after
                .strip_prefix(name)
                .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    }
}
