use serde::{Deserialize, Serialize, Serializer};

use crate::wire::NullDefault;

pub const TICKET: &str = "ticket:";

pub const REVIEW: &str = "review:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Pr,
    Ticket,
    Story,
    Review,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    #[serde(deserialize_with = "NullDefault::read")]
    pub t: String,
    #[serde(
        skip_serializing_if = "NullDefault::is_false",
        deserialize_with = "NullDefault::read"
    )]
    pub b: bool,
    #[serde(
        skip_serializing_if = "String::is_empty",
        deserialize_with = "NullDefault::read"
    )]
    pub tone: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StageRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub time: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub since: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub detail: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ids: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub links: Vec<PrLink>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rounds: Vec<String>,
    pub running: Option<bool>,
}

impl Serialize for StageRow {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let is_now = self.running.is_some();
        let has_links = !self.links.is_empty();
        let len = 7 + usize::from(is_now) + usize::from(has_links);
        let mut map = serializer.serialize_map(Some(len))?;
        map.serialize_entry("key", &self.key)?;
        map.serialize_entry("label", &self.label)?;
        map.serialize_entry("words", &self.words)?;
        map.serialize_entry("time", &self.time)?;
        if is_now {
            map.serialize_entry("since", &self.since)?;
        }
        map.serialize_entry("detail", &self.detail)?;
        map.serialize_entry("ids", &self.ids)?;
        if has_links {
            map.serialize_entry("links", &self.links)?;
        }
        if let Some(running) = self.running {
            map.serialize_entry("running", &running)?;
        } else {
            map.serialize_entry("rounds", &self.rounds)?;
        }
        map.end()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GoRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub who: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrLink {
    #[serde(deserialize_with = "NullDefault::read")]
    pub pr: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubMark {
    Done,
    Run,
    Waits,
    #[default]
    Ring,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SubRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub since: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark: SubMark,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LegendItem {
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark: LegendMark,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LegendMark {
    Done,
    Waits,
    Run,
    Go,
    Holds,
    #[default]
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoxMark {
    #[default]
    Plain,
    Holds,
    Done,
    Now,
    Go,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrowMark {
    #[default]
    Plain,
    Done,
    Go,
    Off,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct MapBox {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub x: f32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub y: f32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub w: f32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub h: f32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    pub owner: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub notes: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub dashed: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub end: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark: BoxMark,
    #[serde(deserialize_with = "NullDefault::read")]
    pub keys: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub say: String,
}

#[derive(Serialize)]
struct MapBoxWire<'a> {
    id: &'a str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &'a str,
    owner: &'a Option<String>,
    notes: &'a [String],
    kind: &'a str,
    dashed: bool,
    end: bool,
    mark: BoxMark,
    #[serde(skip_serializing_if = "Option::is_none")]
    keys: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    say: Option<&'a str>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArrowLabel {
    #[serde(deserialize_with = "NullDefault::read")]
    pub x: f32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub y: f32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub anchor: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rotated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapArrow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub points: Vec<[f32; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub moves: Vec<String>,
    pub label: Option<ArrowLabel>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark: ArrowMark,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub x: f32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub y: f32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub w: f32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub h: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Picture {
    #[serde(deserialize_with = "NullDefault::read")]
    pub view: [f32; 4],
    #[serde(deserialize_with = "NullDefault::read")]
    pub groups: Vec<Frame>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub starts: Vec<[f32; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub boxes: Vec<MapBox>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub arrows: Vec<MapArrow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub part: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
}

impl Serialize for Picture {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let is_story = self.part == "step" && self.tone.is_empty();
        let boxes: Vec<MapBoxWire<'_>> = self
            .boxes
            .iter()
            .map(|one| MapBoxWire {
                id: &one.id,
                x: one.x,
                y: one.y,
                w: one.w,
                h: one.h,
                title: &one.title,
                owner: &one.owner,
                notes: &one.notes,
                kind: &one.kind,
                dashed: one.dashed,
                end: one.end,
                mark: one.mark,
                keys: is_story.then_some(one.keys.as_slice()),
                say: (!is_story).then_some(one.say.as_str()),
            })
            .collect();
        let mut map = serializer.serialize_map(Some(7))?;
        map.serialize_entry("view", &self.view)?;
        map.serialize_entry("groups", &self.groups)?;
        map.serialize_entry("starts", &self.starts)?;
        map.serialize_entry("boxes", &boxes)?;
        map.serialize_entry("arrows", &self.arrows)?;
        map.serialize_entry("part", &self.part)?;
        map.serialize_entry("tone", &self.tone)?;
        map.end()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StagesAnswer {
    #[serde(default = "NullDefault::default_true")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: Kind,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sub: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: Vec<Piece>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kept: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub note: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub done: Vec<StageRow>,
    pub now: Option<StageRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub to_go: Vec<GoRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub subtasks: Vec<SubRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub prs: Vec<PrLink>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub picture: Picture,
    #[serde(deserialize_with = "NullDefault::read")]
    pub legend: Vec<LegendItem>,
}

impl Serialize for StagesAnswer {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let is_story = self.kind == Kind::Story;
        let len = if is_story { 11 } else { 14 };
        let mut map = serializer.serialize_map(Some(len))?;
        map.serialize_entry("ok", &self.ok)?;
        map.serialize_entry("kind", &self.kind)?;
        map.serialize_entry("sub", &self.sub)?;
        map.serialize_entry("key", &self.key)?;
        map.serialize_entry("line", &self.line)?;
        map.serialize_entry("kept", &self.kept)?;
        map.serialize_entry("note", &self.note)?;
        if is_story {
            map.serialize_entry("subtasks", &self.subtasks)?;
        } else {
            map.serialize_entry("tone", &self.tone)?;
            map.serialize_entry("done", &self.done)?;
            map.serialize_entry("now", &self.now)?;
            map.serialize_entry("toGo", &self.to_go)?;
        }
        map.serialize_entry("prs", &self.prs)?;
        map.serialize_entry("picture", &self.picture)?;
        map.serialize_entry("legend", &self.legend)?;
        map.end()
    }
}

impl StagesAnswer {
    pub fn parse(body: &str) -> Result<StagesAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}
