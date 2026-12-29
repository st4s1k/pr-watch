use crate::chat::Fields;
use prw_action::a2ui::{Drawn, Dynamic, Message, Surface, UpdateDataModel};
use prw_ui::surface::{FieldKind, Held, Look, Node, Place};
use serde_json::{json, Map, Value};

const ROOT: &str = "root";
const AT: &str = "@/";
const OPEN_URL: &str = "openUrl";

#[derive(Clone, Debug, PartialEq)]
pub enum Pressed {
    Event {
        name: String,
        source: String,
        label: String,
        context: Value,
    },
    Open(String),
}

#[derive(Clone, Debug, Default)]
pub struct ChatSurface {
    surface: Surface,
    taken: usize,
    pub sending: Option<String>,
}

impl ChatSurface {
    pub fn take(&mut self, fields: &Fields) {
        if fields.messages.len() < self.taken {
            *self = ChatSurface::default();
        }
        for line in fields.messages.iter().skip(self.taken) {
            if let Ok(message) = Message::of(line.clone()) {
                self.surface.apply(&message);
            }
        }
        self.taken = fields.messages.len();
    }

    pub fn node(&self) -> Node {
        self.walk(ROOT, "", &mut Vec::new())
    }

    pub fn write(&mut self, node_id: &str, held: Held) {
        let (id, scope) = Self::split(node_id);
        let Some(binding) = self
            .surface
            .component(id)
            .and_then(|component| component["value"]["@path"].as_str())
        else {
            return;
        };
        let path = self.at(scope).pointer(binding);
        let value = match held {
            Held::Text(text) => json!(text),
            Held::Flag(on) => json!(on),
            Held::Number(number) => json!(number),
            Held::Picked(values) => json!(values),
        };
        self.surface
            .apply(&Message::UpdateDataModel(UpdateDataModel {
                surface_id: String::new(),
                path,
                value,
            }));
    }

    pub fn press(&self, node_id: &str) -> Option<Pressed> {
        let (id, scope) = Self::split(node_id);
        let button = self.surface.component(id)?;
        let d = self.at(scope);
        let action = &button["action"];
        if let Some(event) = action.get("event") {
            let label = Some(d.string(&event["userMessage"]))
                .filter(|said| !said.is_empty())
                .unwrap_or_else(|| self.face(button, scope));
            let context: Map<String, Value> = event["context"]
                .as_object()
                .map(|named| {
                    named
                        .iter()
                        .map(|(key, value)| (key.clone(), d.value(value)))
                        .collect()
                })
                .unwrap_or_default();
            return Some(Pressed::Event {
                name: event["name"].as_str().unwrap_or_default().to_owned(),
                source: id.to_owned(),
                label,
                context: Value::Object(context),
            });
        }
        let call = &action["functionCall"];
        (call["@call"] == OPEN_URL).then(|| Pressed::Open(d.string(&call["args"]["url"])))
    }

    fn at<'a>(&'a self, scope: &'a str) -> Dynamic<'a> {
        Dynamic {
            surface: &self.surface,
            scope,
        }
    }

    fn split(node_id: &str) -> (&str, &str) {
        match node_id.split_once(AT) {
            Some((id, _)) => (id, &node_id[id.len() + 1..]),
            None => (node_id, ""),
        }
    }

    fn node_id(id: &str, scope: &str) -> String {
        if scope.is_empty() {
            id.to_owned()
        } else {
            format!("{id}@{scope}")
        }
    }

    fn face(&self, button: &Value, scope: &str) -> String {
        button["child"]
            .as_str()
            .and_then(|child| self.surface.component(child))
            .map(|child| self.at(scope).string(&child["text"]))
            .unwrap_or_default()
    }

    fn named(words: &str) -> Node {
        Node::Text {
            words: words.to_owned(),
            caption: true,
        }
    }

    fn walk(&self, id: &str, scope: &str, path: &mut Vec<String>) -> Node {
        let key = Self::node_id(id, scope);
        if path.contains(&key) {
            return Self::named(id);
        }
        let Some(component) = self.surface.component(id) else {
            return Self::named(id);
        };
        let name = component["component"].as_str().unwrap_or_default();
        if !Drawn::COMPONENTS.contains(&name) {
            return Self::named(name);
        }
        path.push(key.clone());
        let node = self.drawn(name, component, key, scope, path);
        path.pop();
        node
    }

    fn child(&self, component: &Value, field: &str, scope: &str, path: &mut Vec<String>) -> Node {
        let id = component[field].as_str().unwrap_or_default();
        self.walk(id, scope, path)
    }

    fn children(&self, component: &Value, scope: &str, path: &mut Vec<String>) -> Vec<Node> {
        self.at(scope)
            .children(component)
            .iter()
            .map(|(id, inner)| self.walk(id, inner, path))
            .collect()
    }

    fn place(word: &Value) -> Place {
        if word == "center" {
            Place::Center
        } else if word == "end" {
            Place::End
        } else {
            Place::Start
        }
    }

    fn drawn(
        &self,
        name: &str,
        c: &Value,
        id: String,
        scope: &str,
        path: &mut Vec<String>,
    ) -> Node {
        let d = self.at(scope);
        match name {
            "Row" => Node::Row {
                children: self.children(c, scope, path),
                place: Self::place(&c["justify"]),
            },
            "Column" => Node::Column {
                children: self.children(c, scope, path),
                place: Self::place(&c["align"]),
            },
            "List" => Node::List {
                children: self.children(c, scope, path),
                across: c["direction"] == "horizontal",
            },
            "Card" => Node::Card(Box::new(self.child(c, "child", scope, path))),
            "Divider" => Node::Divider {
                upright: c["axis"] == "vertical",
            },
            "Button" => self.drawn_button(c, id, scope, path),
            "TextField" => Self::drawn_text_field(c, id, &d),
            "CheckBox" => Node::CheckBox {
                id,
                label: d.string(&c["label"]),
                on: d.flag(&c["value"]),
                fault: d.fault(c),
            },
            "ChoicePicker" => Self::drawn_choice(c, id, &d),
            "Slider" => Self::drawn_slider(c, id, &d),
            "Modal" => Node::Modal {
                id,
                trigger: Box::new(self.child(c, "trigger", scope, path)),
                content: Box::new(self.child(c, "content", scope, path)),
            },
            "Tabs" => self.drawn_tabs(c, id, scope, path),
            _ => Node::Text {
                words: d.string(&c["text"]),
                caption: c["variant"] == "caption",
            },
        }
    }

    fn drawn_button(&self, c: &Value, id: String, scope: &str, path: &mut Vec<String>) -> Node {
        Node::Button {
            id,
            face: Box::new(self.child(c, "child", scope, path)),
            look: match c["variant"].as_str() {
                Some("primary") => Look::Main,
                Some("borderless") => Look::Link,
                _ => Look::Plain,
            },
            acts: c["action"].get("event").is_some(),
            open: self.at(scope).fault(c).is_empty(),
        }
    }

    fn drawn_text_field(c: &Value, id: String, d: &Dynamic<'_>) -> Node {
        Node::TextField {
            id,
            label: d.string(&c["label"]),
            value: d.string(&c["value"]),
            hint: d.string(&c["placeholder"]),
            kind: match c["variant"].as_str() {
                Some("longText") => FieldKind::Long,
                Some("number") => FieldKind::Number,
                Some("obscured") => FieldKind::Hidden,
                _ => FieldKind::Short,
            },
            fault: d.fault(c),
        }
    }

    fn drawn_choice(c: &Value, id: String, d: &Dynamic<'_>) -> Node {
        Node::Choice {
            id,
            label: d.string(&c["label"]),
            options: c["options"]
                .as_array()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(|one| (d.string(&one["value"]), d.string(&one["label"])))
                .collect(),
            picked: d.strings(&c["value"]),
            many: c["variant"] == "multipleSelection",
            chips: c["displayStyle"] == "chips",
            search: c["filterable"] == true,
            fault: d.fault(c),
        }
    }

    fn drawn_slider(c: &Value, id: String, d: &Dynamic<'_>) -> Node {
        Node::Slider {
            id,
            label: d.string(&c["label"]),
            value: d.number(&c["value"]),
            min: c["min"].as_f64().unwrap_or_default(),
            max: c["max"].as_f64().unwrap_or(100.0),
            steps: c["steps"]
                .as_u64()
                .and_then(|steps| u32::try_from(steps).ok())
                .unwrap_or_default(),
            fault: d.fault(c),
        }
    }

    fn drawn_tabs(&self, c: &Value, id: String, scope: &str, path: &mut Vec<String>) -> Node {
        let d = self.at(scope);
        Node::Tabs {
            id,
            tabs: c["tabs"]
                .as_array()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(|tab| {
                    (
                        d.string(&tab["title"]),
                        self.child(tab, "child", scope, path),
                    )
                })
                .collect(),
        }
    }
}
