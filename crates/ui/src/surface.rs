#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Place {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    #[default]
    Plain,
    Main,
    Link,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FieldKind {
    #[default]
    Short,
    Long,
    Number,
    Hidden,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Held {
    Text(String),
    Flag(bool),
    Number(f64),
    Picked(Vec<String>),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Node {
    Text {
        words: String,
        caption: bool,
    },
    Row {
        children: Vec<Node>,
        place: Place,
    },
    Column {
        children: Vec<Node>,
        place: Place,
    },
    List {
        children: Vec<Node>,
        across: bool,
    },
    Card(Box<Node>),
    Divider {
        upright: bool,
    },
    Button {
        id: String,
        face: Box<Node>,
        look: Look,
        acts: bool,
        open: bool,
    },
    TextField {
        id: String,
        label: String,
        value: String,
        hint: String,
        kind: FieldKind,
        fault: String,
    },
    CheckBox {
        id: String,
        label: String,
        on: bool,
        fault: String,
    },
    Choice {
        id: String,
        label: String,
        options: Vec<(String, String)>,
        picked: Vec<String>,
        many: bool,
        chips: bool,
        search: bool,
        fault: String,
    },
    Slider {
        id: String,
        label: String,
        value: f64,
        min: f64,
        max: f64,
        steps: u32,
        fault: String,
    },
    Modal {
        id: String,
        trigger: Box<Node>,
        content: Box<Node>,
    },
    Tabs {
        id: String,
        tabs: Vec<(String, Node)>,
    },
}

impl Node {
    pub fn offers_act(&self) -> bool {
        match self {
            Node::Button { acts, face, .. } => *acts || face.offers_act(),
            Node::Row { children, .. }
            | Node::Column { children, .. }
            | Node::List { children, .. } => children.iter().any(Node::offers_act),
            Node::Card(child) => child.offers_act(),
            Node::Modal {
                trigger, content, ..
            } => trigger.offers_act() || content.offers_act(),
            Node::Tabs { tabs, .. } => tabs.iter().any(|(_, child)| child.offers_act()),
            Node::Text { .. }
            | Node::Divider { .. }
            | Node::TextField { .. }
            | Node::CheckBox { .. }
            | Node::Choice { .. }
            | Node::Slider { .. } => false,
        }
    }

    pub(crate) fn words(&self) -> String {
        match self {
            Node::Text { words, .. } => words.clone(),
            Node::Row { children, .. }
            | Node::Column { children, .. }
            | Node::List { children, .. } => children
                .iter()
                .map(Node::words)
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
            Node::Card(child) => child.words(),
            Node::Button { face, .. } => face.words(),
            Node::TextField { label, .. }
            | Node::CheckBox { label, .. }
            | Node::Choice { label, .. }
            | Node::Slider { label, .. } => label.clone(),
            Node::Modal { trigger, .. } => trigger.words(),
            Node::Divider { .. } | Node::Tabs { .. } => String::new(),
        }
    }
}
