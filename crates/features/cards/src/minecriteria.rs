use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};
use crate::mineitems::js_string;

const OUT_OF_SCOPE: &str = "out of scope";

pub(crate) struct Criteria<'a> {
    review: &'a Value,
}

impl<'a> Criteria<'a> {
    pub(crate) fn of(review: &'a Value) -> Criteria<'a> {
        Criteria { review }
    }

    fn rows(&self) -> &'a [Value] {
        list(&self.review["acs"])
    }

    pub(crate) fn count(&self) -> String {
        let rows = self.rows();
        if rows.is_empty() {
            return String::new();
        }
        let count = |verdict: &str| rows.iter().filter(|row| row["verdict"] == verdict).count();
        let met = format!("{} of {} met", count("met"), rows.len());
        match count(OUT_OF_SCOPE) {
            0 => met,
            out => format!("{met} · {out} out of scope"),
        }
    }

    pub(crate) fn json(&self, key: &str) -> Value {
        let rows = self.rows();
        let ticket = match text(&self.review["acs_key"]) {
            "" => text(&self.review["ticket"]),
            keyed => keyed,
        };
        if rows.is_empty() {
            let none = truthy(&self.review["noCriteria"]);
            return if none {
                json!({"rows": [], "source": null, "none": {"ticket": ticket}})
            } else {
                Value::Null
            };
        }
        let numbered = self.review["acs_numbered"] == true
            || !self
                .review
                .as_object()
                .is_some_and(|map| map.contains_key("acs_from"));
        let out = |row: &&Value| row["verdict"] == OUT_OF_SCOPE;
        let (last, first): (Vec<&Value>, Vec<&Value>) = rows.iter().partition(out);
        let each: Vec<Value> = first
            .into_iter()
            .chain(last)
            .map(|row| row_json(row, numbered, key))
            .collect();
        let from = text(&self.review["acs_from"]);
        let source = (!from.is_empty()).then(|| json!({"ticket": ticket, "from": from}));
        json!({"rows": each, "source": source, "none": null})
    }
}

fn row_json(row: &Value, numbered: bool, key: &str) -> Value {
    let (ac, verdict) = (js_string(&row["ac"]), js_string(&row["verdict"]));
    let file = text(&row["file"]);
    let name = file.rsplit('/').next().unwrap_or(file);
    let line = if truthy(&row["line"]) {
        js_string(&row["line"])
    } else {
        String::new()
    };
    let at = if line.is_empty() {
        String::new()
    } else {
        format!(":{line}")
    };
    let label = if numbered {
        format!("AC {ac}")
    } else {
        ac.clone()
    };
    let head = if file.is_empty() {
        label
    } else {
        format!("{label} · {name}{at}")
    };
    let test = if truthy(&row["test"]) {
        json!({"kind": "test", "text": text(&row["test"])})
    } else {
        json!({"kind": "none", "text": "no test"})
    };
    let under = if file.is_empty() {
        match (verdict.as_str(), truthy(&row["test"])) {
            ("missed", _) => vec![json!({"kind": "none", "text": "Not in the change"})],
            (OUT_OF_SCOPE, false) => Vec::new(),
            _ => vec![test],
        }
    } else {
        let link = truthy(&row["link"]);
        let title = if link {
            format!("{file}: where the code meets it, on GitHub")
        } else {
            file.to_string()
        };
        let place = json!({"kind": "file", "name": name, "line": line, "title": title,
            "url": link.then(|| text(&row["link"]))});
        vec![place, test]
    };
    let says = text(&row["says"]);
    json!({
        "class": format!("ac-{}", verdict.replace(' ', "-")), "n": if numbered { ac.as_str() } else { "•" },
        "says": says, "under": under, "verdict": verdict,
        "ask": {"id": format!("{key} ac-{ac}"), "head": head, "words": says},
    })
}
