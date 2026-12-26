use prw_core::githost::Keyed;
use prw_core::HostError;
use prw_types::commitsha::CommitSha;
use serde::de::Error as _;
use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    repository: Map<String, Value>,
}

#[derive(Deserialize)]
struct Ref {
    target: Target,
}

#[derive(Deserialize)]
struct Target {
    oid: CommitSha,
}

pub(super) struct TipAnswer;

impl TipAnswer {
    pub fn query(names: &[String]) -> String {
        let (mut asked, mut refs) = (String::new(), String::new());
        for at in 0..names.len() {
            let index = at.to_string();
            asked.push_str(", $b");
            asked.push_str(&index);
            asked.push_str(": String!");
            refs.push('b');
            refs.push_str(&index);
            refs.push_str(": ref(qualifiedName: $b");
            refs.push_str(&index);
            refs.push_str(") { target { oid } } ");
        }
        format!("query($owner: String!, $name: String!{asked}) {{ repository(owner: $owner, name: $name) {{ {refs}}} }}")
    }

    pub fn variables(names: &[String]) -> Map<String, Value> {
        names
            .iter()
            .enumerate()
            .map(|(at, name)| (format!("b{at}"), format!("refs/heads/{name}").into()))
            .collect()
    }

    pub fn read(
        text: &str,
        names: &[String],
    ) -> Result<Vec<Keyed<String, CommitSha>>, serde_json::Error> {
        let mut refs = serde_json::from_str::<Answer>(text)?.data.repository;
        Ok(names
            .iter()
            .enumerate()
            .map(|(at, name)| {
                let result = refs
                    .remove(&format!("b{at}"))
                    .ok_or_else(|| serde_json::Error::custom("the answer does not name it"))
                    .and_then(serde_json::from_value::<Option<Ref>>)
                    .map(|tip| tip.map(|tip| tip.target.oid))
                    .map_err(|why| HostError::Garbled {
                        what: format!("GitHub's tip of {name}"),
                        why,
                    });
                Keyed {
                    key: name.clone(),
                    result,
                }
            })
            .collect())
    }
}

#[cfg(test)]
#[path = "tests/tipanswer.rs"]
mod tests;
