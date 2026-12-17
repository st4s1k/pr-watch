use super::defaults::{cell_model, known, source_defaults, Known, SourceCell, Stage, SIZE_EFFORTS};
use crate::reader::record;
use crate::reader::sources::Step;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BySize {
    pub plan: BTreeMap<String, Stage>,
    pub build: BTreeMap<String, Stage>,
    #[serde(default)]
    pub review: BTreeMap<String, Stage>,
}

impl BySize {
    pub fn row(&self, stage: &str) -> &BTreeMap<String, Stage> {
        match stage {
            "plan" => &self.plan,
            "build" => &self.build,
            _ => &self.review,
        }
    }

    pub fn defaults_of(word: &str) -> BySize {
        table_of(&Map::new(), word)
    }

    pub fn red(why: &str, word: &str) -> BySize {
        let stage = Stage {
            model: Err(why.to_string()),
            effort: Err(why.to_string()),
        };
        let row = |name: &str| {
            source_defaults(word, name)
                .into_iter()
                .map(|cell| (cell.size.to_string(), stage.clone()))
                .collect()
        };
        BySize {
            plan: row("plan"),
            build: row("build"),
            review: row("review"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BySizes {
    pub tables: BTreeMap<String, BySize>,
}

impl BySizes {
    pub fn table(&self, word: &str) -> BySize {
        self.tables
            .get(word)
            .cloned()
            .unwrap_or_else(|| BySize::defaults_of(word))
    }

    pub fn stage(&self, word: &str, stage: &str, size: &str) -> Option<Stage> {
        self.tables.get(word)?.row(stage).get(size).cloned()
    }

    pub fn cell(&self, word: &str, stage: &str, size: &str) -> (String, String) {
        let defaults = source_defaults(word, stage);
        let of = |size: &str| defaults.iter().find(|cell| cell.size == size);
        let SourceCell {
            size,
            model,
            effort,
        } = of(size)
            .or_else(|| of("M"))
            .or_else(|| defaults.first())
            .cloned()
            .unwrap_or(SourceCell {
                size: "M",
                model: String::new(),
                effort: String::new(),
            });
        let saved = self.stage(word, stage, size);
        let own = |got: Option<&Known>, default: String| {
            got.and_then(|k| k.as_deref().ok())
                .map_or(default, str::to_string)
        };
        (
            own(saved.as_ref().map(|s| &s.model), model),
            own(saved.as_ref().map(|s| &s.effort), effort),
        )
    }

    pub fn red(why: &str) -> BySizes {
        BySizes {
            tables: Step::ALL
                .iter()
                .map(|step| (step.word().to_string(), BySize::red(why, step.word())))
                .collect(),
        }
    }
}

impl Default for BySizes {
    fn default() -> Self {
        BySizes {
            tables: Step::ALL
                .iter()
                .map(|step| (step.word().to_string(), BySize::defaults_of(step.word())))
                .collect(),
        }
    }
}

fn cells(got: &Map<String, Value>, stage: &str, word: &str) -> BTreeMap<String, Stage> {
    let one = |cell: &SourceCell| {
        let SourceCell {
            size,
            model,
            effort,
        } = cell;
        let cell = match got.get(*size) {
            Some(Value::Object(cell)) => cell.clone(),
            Some(old) => Map::from_iter([("effort".to_string(), old.clone())]),
            None => Map::new(),
        };
        let who = format!("by size {word} {stage} {size}");
        let read = Stage {
            model: known(
                &cell,
                "model",
                &format!("{who} model"),
                |m| cell_model(stage, m),
                model,
            )
            .map_err(|why| why.to_string()),
            effort: known(
                &cell,
                "effort",
                &format!("{who} effort"),
                |e| SIZE_EFFORTS.contains(&e),
                effort,
            )
            .map_err(|why| why.to_string()),
        };
        ((*size).to_string(), read)
    };
    source_defaults(word, stage).iter().map(one).collect()
}

pub(super) fn table_of(got: &Map<String, Value>, word: &str) -> BySize {
    if !["plan", "build", "review"]
        .iter()
        .any(|key| got.contains_key(*key))
    {
        let empty = Map::new();
        return BySize {
            plan: cells(got, "plan", word),
            build: cells(&empty, "build", word),
            review: cells(&empty, "review", word),
        };
    }
    let row = |stage| cells(&record(got.get(stage)), stage, word);
    BySize {
        plan: row("plan"),
        build: row("build"),
        review: row("review"),
    }
}

pub(crate) fn by_size(all: &Map<String, Value>) -> BySizes {
    let got = record(all.get("bySize"));
    let per_source = Step::ALL.iter().any(|step| got.contains_key(step.word()));
    let tables = Step::ALL
        .iter()
        .map(|step| {
            let word = step.word();
            let one = if per_source {
                record(got.get(word))
            } else if *step == Step::Subscription {
                got.clone()
            } else {
                Map::new()
            };
            (word.to_string(), table_of(&one, word))
        })
        .collect();
    BySizes { tables }
}

fn table_json(table: &BySize, word: &str) -> Value {
    let row = |stage: &str| -> Map<String, Value> {
        source_defaults(word, stage)
            .into_iter()
            .map(
                |SourceCell {
                     size,
                     model,
                     effort,
                 }| {
                    let saved = table.row(stage).get(size);
                    let pick = |got: Option<&Known>, default: String| {
                        got.and_then(|k| k.as_deref().ok())
                            .map_or(default, str::to_string)
                    };
                    (
                        size.to_string(),
                        json!({
                            "model": pick(saved.map(|s| &s.model), model),
                            "effort": pick(saved.map(|s| &s.effort), effort),
                        }),
                    )
                },
            )
            .collect()
    };
    json!({"plan": row("plan"), "build": row("build"), "review": row("review")})
}

pub fn sizes_json(sizes: &BySizes) -> Value {
    Value::Object(
        Step::ALL
            .iter()
            .map(|step| {
                let word = step.word();
                (word.to_string(), table_json(&sizes.table(word), word))
            })
            .collect(),
    )
}
