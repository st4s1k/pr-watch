use serde_json::{json, Value};

pub struct Drawn;

impl Drawn {
    pub const COMPONENTS: [&'static str; 13] = [
        "Text",
        "Row",
        "Column",
        "List",
        "Card",
        "Divider",
        "Button",
        "TextField",
        "CheckBox",
        "ChoicePicker",
        "Slider",
        "Modal",
        "Tabs",
    ];

    pub const FUNCTIONS: [&'static str; 12] = [
        "required",
        "regex",
        "length",
        "numeric",
        "email",
        "formatString",
        "formatNumber",
        "pluralize",
        "openUrl",
        "and",
        "or",
        "not",
    ];

    const DESCRIPTION: &'static str =
        "A2UI's basic catalog less the components and functions PR Watch's window does not draw or run.";

    pub fn catalog(basic: Value, instructions: &str) -> Value {
        let mut cut = basic;
        Self::keep(&mut cut["components"], &Self::COMPONENTS);
        Self::keep(&mut cut["functions"], &Self::FUNCTIONS);
        Self::keep_refs(
            &mut cut["$defs"]["anyComponent"]["oneOf"],
            "#/components/",
            &Self::COMPONENTS,
        );
        Self::keep_refs(
            &mut cut["$defs"]["anyFunction"]["oneOf"],
            "#/functions/",
            &Self::FUNCTIONS,
        );
        cut["instructions"] = json!(instructions);
        cut["description"] = json!(Self::DESCRIPTION);
        cut
    }

    fn keep(named: &mut Value, names: &[&str]) {
        if let Some(named) = named.as_object_mut() {
            *named = names
                .iter()
                .filter_map(|name| named.remove_entry(*name))
                .collect();
        }
    }

    fn keep_refs(list: &mut Value, prefix: &str, names: &[&str]) {
        if let Some(items) = list.as_array_mut() {
            items.retain(|item| {
                item["$ref"]
                    .as_str()
                    .and_then(|to| to.strip_prefix(prefix))
                    .is_some_and(|name| names.contains(&name))
            });
        }
    }
}

#[cfg(test)]
#[path = "tests/drawn.rs"]
mod tests;
