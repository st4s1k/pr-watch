use std::collections::BTreeMap;
use std::sync::OnceLock;

use jsonschema::{Draft, Registry, Validator};
use prw_action::a2ui::{Drawn, Fault, Message, UserAction};
use serde_json::{json, Value};

use crate::Error;

const BASE: &str = "https://a2ui.org/specification/v1_0/";
const TO_RENDERER: &str = "agent_to_renderer.json";
const TO_AGENT: &str = "renderer_to_agent.json";
const CATALOG: &str = "catalog_definition.json";
const BASIC: &str = include_str!("../a2ui/catalog.json");
const INSTRUCTIONS: &str = include_str!("../a2ui/instructions.md");
const SCHEMAS: [&str; 12] = [
    include_str!("../a2ui/json/agent_capabilities.json"),
    include_str!("../a2ui/json/agent_to_renderer.json"),
    include_str!("../a2ui/json/agent_to_renderer_list.json"),
    include_str!("../a2ui/json/agent_to_renderer_list_wrapper.json"),
    include_str!("../a2ui/json/catalog_definition.json"),
    include_str!("../a2ui/json/common_types.json"),
    include_str!("../a2ui/json/renderer_capabilities.json"),
    include_str!("../a2ui/json/renderer_data_model.json"),
    include_str!("../a2ui/json/renderer_to_agent.json"),
    include_str!("../a2ui/json/renderer_to_agent_list.json"),
    include_str!("../a2ui/json/renderer_to_agent_list_wrapper.json"),
    include_str!("../a2ui/json/sample.json"),
];
const CHECKED: [&str; 4] = [TO_RENDERER, TO_AGENT, CATALOG, "agent_capabilities.json"];
const WITH_COMPONENTS: [&str; 2] = ["createSurface", "updateComponents"];
const SURFACED: [&str; 4] = [
    "createSurface",
    "updateComponents",
    "updateDataModel",
    "deleteSurface",
];
const NOT_RUN: [&str; 2] = ["callRendererFunction", "agentFunctionResponse"];
const IN_CONTEXT: &str = "PR Watch runs no function call and sends no data model between the session and the window: a press sends the values the session needs in its action's context.";

pub struct Check {
    catalog: String,
    schemas: BTreeMap<&'static str, Validator>,
    components: BTreeMap<String, Validator>,
}

impl Check {
    pub fn ours() -> Result<&'static Check, Fault> {
        static OUR_CHECK: OnceLock<Result<Check, Error>> = OnceLock::new();
        OUR_CHECK.get_or_init(Self::cut).as_ref().map_err(|why| {
            Fault::invalid(
                "",
                "",
                format!("PR Watch's A2UI check did not build: {why}"),
            )
        })
    }

    fn cut() -> Result<Check, Error> {
        let basic: Value = serde_json::from_str(BASIC)?;
        Self::with(&serde_json::to_string_pretty(&Drawn::catalog(
            basic,
            INSTRUCTIONS,
        ))?)
    }

    pub fn with(catalog: &str) -> Result<Check, Error> {
        let mut aliased: Value = serde_json::from_str(catalog)?;
        aliased["$id"] = json!(format!("{BASE}catalog.json"));
        let names: Vec<String> = aliased["components"]
            .as_object()
            .map(|components| components.keys().cloned().collect())
            .unwrap_or_default();
        let mut resources = vec![(format!("{BASE}catalog.json"), aliased)];
        for text in SCHEMAS {
            let schema: Value = serde_json::from_str(text)?;
            let id = schema["$id"].as_str().unwrap_or_default().to_string();
            resources.push((id, schema));
        }
        let registry = Registry::new()
            .extend(resources)
            .and_then(jsonschema::RegistryBuilder::prepare)?;
        let build = |schema: &Value| {
            jsonschema::options()
                .with_draft(Draft::Draft202012)
                .should_validate_formats(true)
                .offline()
                .with_registry(&registry)
                .build(schema)
                .map_err(Box::new)
        };
        let mut schemas = BTreeMap::new();
        for name in CHECKED {
            schemas.insert(name, build(&json!({"$ref": format!("{BASE}{name}")}))?);
        }
        let mut components = BTreeMap::new();
        for name in names {
            let alone = json!({
                "allOf": [
                    {"$ref": format!("{BASE}common_types.json#/$defs/ComponentCommon")},
                    {"$ref": format!("{BASE}catalog.json#/components/{name}")}
                ],
                "unevaluatedProperties": false
            });
            components.insert(name, build(&alone)?);
        }
        Ok(Check {
            catalog: catalog.to_string(),
            schemas,
            components,
        })
    }

    pub fn catalog(&self) -> &str {
        &self.catalog
    }

    fn first_fault(validator: &Validator, value: &Value) -> Result<(), (String, String)> {
        match validator.iter_errors(value).next() {
            Some(error) => Err((error.instance_path().to_string(), error.to_string())),
            None => Ok(()),
        }
    }

    fn holds(&self, schema: &str, value: &Value) -> Result<(), (String, String)> {
        match self.schemas.get(schema) {
            Some(validator) => Self::first_fault(validator, value),
            None => Err((String::new(), format!("{schema} is no schema of A2UI"))),
        }
    }

    fn surface_of(value: &Value) -> &str {
        SURFACED
            .iter()
            .find_map(|key| value[key]["surfaceId"].as_str())
            .unwrap_or_default()
    }

    fn not_run(value: &Value, surface: &str) -> Result<(), Fault> {
        if let Some(key) = NOT_RUN.iter().find(|key| value.get(**key).is_some()) {
            return Err(Fault::invalid(surface, &format!("/{key}"), IN_CONTEXT));
        }
        if value["createSurface"]["sendDataModel"] == true {
            return Err(Fault::invalid(
                surface,
                "/createSurface/sendDataModel",
                IN_CONTEXT,
            ));
        }
        Ok(())
    }

    fn each_component(&self, value: &Value, surface: &str) -> Result<(), Fault> {
        for key in WITH_COMPONENTS {
            let Some(components) = value[key]["components"].as_array() else {
                continue;
            };
            for (at, component) in components.iter().enumerate() {
                let path = format!("/{key}/components/{at}");
                let Some(name) = component["component"].as_str() else {
                    continue;
                };
                let Some(validator) = self.components.get(name) else {
                    let known: Vec<&str> = self.components.keys().map(String::as_str).collect();
                    return Err(Fault::invalid(
                        surface,
                        &format!("{path}/component"),
                        format!(
                            "{name} is not in the catalog. Its components: {}.",
                            known.join(", ")
                        ),
                    ));
                };
                Self::first_fault(validator, component).map_err(|(inner, why)| {
                    Fault::invalid(surface, &format!("{path}{inner}"), why)
                })?;
            }
        }
        Ok(())
    }

    pub fn message(&self, line: &str) -> Result<Message, Fault> {
        let value: Value = serde_json::from_str(line)
            .map_err(|why| Fault::invalid("", "", format!("The line is not JSON: {why}.")))?;
        let surface = Self::surface_of(&value);
        Self::not_run(&value, surface)?;
        self.each_component(&value, surface)?;
        self.holds(TO_RENDERER, &value)
            .map_err(|(path, why)| Fault::invalid(surface, &path, why))?;
        let surface = surface.to_string();
        Message::of(value).map_err(|why| Fault::invalid(&surface, "", why.to_string()))
    }

    pub fn action(&self, action: &UserAction) -> Result<(), Fault> {
        self.holds(TO_AGENT, &action.value())
            .map_err(|(path, why)| Fault::invalid(&action.surface_id, &path, why))
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
mod tests;
