use proptest::prelude::*;
use proptest::sample::select;
use proptest::strategy::{BoxedStrategy, Union};
use serde_json::{json, Value};

#[derive(Clone, Debug)]
struct Place {
    pointer: String,
    parent: String,
    key: Option<String>,
    list: bool,
}

type Change = fn(&mut Value, &Place);

pub struct Whole {
    text: String,
    answer: Value,
    places: Vec<Place>,
}

impl Whole {
    pub fn of(answer: Value) -> Whole {
        let mut places = Vec::new();
        Self::walk(&answer, "", &mut places);
        Whole {
            text: answer.to_string(),
            answer,
            places,
        }
    }

    pub fn pr() -> Value {
        serde_json::from_str(include_str!("pr.json"))
            .unwrap_or_else(|why| panic!("the PR fixture: {why}"))
    }

    pub fn line(text: &str) -> Whole {
        Whole {
            text: text.into(),
            answer: Value::Null,
            places: Vec::new(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn broken(&self) -> BoxedStrategy<String> {
        let all: Vec<Place> = self.places.clone();
        let keyed: Vec<Place> = all
            .iter()
            .filter(|place| place.key.is_some())
            .cloned()
            .collect();
        let lists: Vec<Place> = all.iter().filter(|place| place.list).cloned().collect();
        let edits: [(Vec<Place>, Change); 4] = [
            (keyed, Self::remove),
            (lists.clone(), |answer, place| {
                Self::set(answer, place, json!([]));
            }),
            (lists, |answer, place| Self::set(answer, place, Value::Null)),
            (all, Self::retype),
        ];
        let mut breaks = vec![self.cut()];
        breaks.extend(
            edits
                .into_iter()
                .filter(|(places, _)| !places.is_empty())
                .map(|(places, change)| self.edited(places, change)),
        );
        Union::new(breaks).boxed()
    }

    fn cut(&self) -> BoxedStrategy<String> {
        let bytes = self.text.as_bytes().to_vec();
        (0..bytes.len())
            .prop_map(move |at| String::from_utf8_lossy(&bytes[..at]).into_owned())
            .boxed()
    }

    fn edited(&self, places: Vec<Place>, change: Change) -> BoxedStrategy<String> {
        let answer = self.answer.clone();
        select(places)
            .prop_map(move |place| {
                let mut broken = answer.clone();
                change(&mut broken, &place);
                broken.to_string()
            })
            .boxed()
    }

    fn walk(value: &Value, pointer: &str, places: &mut Vec<Place>) {
        let children: Vec<(String, Option<String>, &Value)> = match value {
            Value::Object(fields) => fields
                .iter()
                .map(|(key, child)| {
                    (
                        key.replace('~', "~0").replace('/', "~1"),
                        Some(key.clone()),
                        child,
                    )
                })
                .collect(),
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(at, child)| (at.to_string(), None, child))
                .collect(),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Vec::new(),
        };
        for (step, key, child) in children {
            let below = format!("{pointer}/{step}");
            places.push(Place {
                pointer: below.clone(),
                parent: pointer.into(),
                key,
                list: child.is_array(),
            });
            Self::walk(child, &below, places);
        }
    }

    fn remove(answer: &mut Value, place: &Place) {
        let fields = answer
            .pointer_mut(&place.parent)
            .and_then(Value::as_object_mut);
        if let (Some(fields), Some(key)) = (fields, &place.key) {
            fields.remove(key);
        }
    }

    fn set(answer: &mut Value, place: &Place, to: Value) {
        if let Some(value) = answer.pointer_mut(&place.pointer) {
            *value = to;
        }
    }

    fn retype(answer: &mut Value, place: &Place) {
        if let Some(value) = answer.pointer_mut(&place.pointer) {
            *value = match value {
                Value::String(_) => json!(1),
                Value::Null => json!({}),
                Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
                    json!("x")
                }
            };
        }
    }
}
