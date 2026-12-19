use egui::{Color32, Image, Rect, Ui};

macro_rules! svg {
    ($body:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="white" "#,
            r#"stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
    };
}

const REPOS: &str = svg!(
    r#"<path d="M2.5 5.5L8 3l5.5 2.5L8 8z"/><path d="M2.5 8.5L8 11l5.5-2.5"/><path d="M2.5 11.5L8 14l5.5-2.5"/>"#
);
const PULL_REQUEST: &str = svg!(
    r#"<circle cx="4.5" cy="3.5" r="1.6"/><circle cx="4.5" cy="12.5" r="1.6"/><circle cx="11.5" cy="12.5" r="1.6"/><path d="M4.5 5.1v5.8"/><path d="M11.5 10.9V6.5a2 2 0 0 0-2-2H7.6"/><path d="M9.2 3L7.6 4.5 9.2 6"/>"#
);
const TICKETS: &str = svg!(
    r#"<rect x="2.5" y="2.5" width="11" height="11" rx="2"/><path d="M5.5 8.2l1.8 1.8 3.2-4"/>"#
);
const REVIEW: &str = svg!(
    r#"<path d="M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z"/><circle cx="8" cy="8" r="2"/>"#
);
const ACTIVITY: &str = svg!(r#"<path d="M1.5 8h3l2-4.5 3 9 2-4.5h3"/>"#);
const WARNING: &str =
    svg!(r#"<path d="M8 2.5l6 10.5H2z"/><path d="M8 6.6v3"/><path d="M8 11.3v.2"/>"#);
const BOTTOM_PANEL: &str =
    svg!(r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><path d="M1.5 9.5h13"/>"#);
const MOON: &str = svg!(r#"<path d="M13 9.6A5.5 5.5 0 1 1 6.4 3a4.4 4.4 0 0 0 6.6 6.6z"/>"#);
const BELL: &str =
    svg!(r#"<path d="M4 11V7.2a4 4 0 0 1 8 0V11l1.2 1.4H2.8z"/><path d="M6.6 14.2h2.8"/>"#);
const BELL_OFF: &str = svg!(
    r#"<path d="M4 11V7.2a4 4 0 0 1 8 0V11l1.2 1.4H2.8z"/><path d="M6.6 14.2h2.8"/><path d="M2 2l12 12"/>"#
);
const GEAR: &str = svg!(
    r#"<circle cx="8" cy="8" r="2.1"/><path d="M6.88 3.13L7.08 1.46L8.92 1.46L9.12 3.13L10.65 3.76L11.97 2.73L13.27 4.03L12.24 5.35L12.87 6.88L14.54 7.08L14.54 8.92L12.87 9.12L12.24 10.65L13.27 11.97L11.97 13.27L10.65 12.24L9.12 12.87L8.92 14.54L7.08 14.54L6.88 12.87L5.35 12.24L4.03 13.27L2.73 11.97L3.76 10.65L3.13 9.12L1.46 8.92L1.46 7.08L3.13 6.88L3.76 5.35L2.73 4.03L4.03 2.73L5.35 3.76z"/>"#
);
const POWER: &str = svg!(r#"<path d="M8 2v5.5"/><path d="M4.6 4.3a5 5 0 1 0 6.8 0"/>"#);
const EXTERNAL: &str = svg!(
    r#"<path d="M9 2.5h4.5V7"/><path d="M13.5 2.5L7.5 8.5"/><path d="M12 9.5v3a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3"/>"#
);
const PLUS: &str = svg!(r#"<path d="M8 3v10M3 8h10"/>"#);
const MINUS: &str = svg!(r#"<path d="M3 8h10"/>"#);
const COMMENT: &str = svg!(r#"<path d="M2.5 3.5h11v7h-6l-3 2.5v-2.5h-2z"/>"#);
const DEV_CHAT: &str = svg!(
    r#"<path d="M1.6 2.3h12.8v8.4H7.2l-2.9 2.7v-2.7H1.6z" stroke-width="1.35"/><path d="M5.1 4.9L3.3 6.5l1.8 1.6M9.0 4.3l-2.0 4.4M10.9 4.9l1.8 1.6-1.8 1.6" stroke-width="1.15"/>"#
);
const COMMIT: &str = svg!(r#"<circle cx="8" cy="8" r="2.2"/><path d="M1.5 8h4.3M10.2 8h4.3"/>"#);
const CHECK: &str = svg!(r#"<path d="M3.5 8.5l3 3 6-7"/>"#);
const COPY: &str = svg!(
    r#"<rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 5.5V4a1.5 1.5 0 0 0-1.5-1.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5"/>"#
);
const CROSS: &str = svg!(r#"<path d="M4 4l8 8M12 4l-8 8"/>"#);
const CLOSE: &str = concat!(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" fill="none" stroke="white" "#,
    r#"stroke-width="2" stroke-linecap="round"><path d="M3.5 3.5l7 7M10.5 3.5l-7 7"/></svg>"#
);
const REFRESH: &str =
    svg!(r#"<path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9L13.5 5.7"/><path d="M13.5 2.5v3.2h-3.2"/>"#);
const EXPAND: &str = svg!(
    r#"<path d="M10 2.5h3.5V6"/><path d="M6 13.5H2.5V10"/><path d="M13.5 2.5l-4.2 4.2"/><path d="M2.5 13.5l4.2-4.2"/>"#
);
const PAUSE: &str = svg!(
    r#"<rect x="4" y="3" width="3" height="10" rx="1" fill="white" stroke="none"/><rect x="9" y="3" width="3" height="10" rx="1" fill="white" stroke="none"/>"#
);
const DOWNLOAD: &str =
    svg!(r#"<path d="M8 2.5v7.5"/><path d="M4.8 7.2L8 10.4l3.2-3.2"/><path d="M3 13h10"/>"#);
const MERGE: &str = svg!(
    r#"<circle cx="4.5" cy="3.5" r="1.8"/><circle cx="4.5" cy="12.5" r="1.8"/><circle cx="11.5" cy="8" r="1.8"/><path d="M4.5 5.3v5.4M4.5 5.3c0 2.2 2.4 2.7 5.2 2.7"/>"#
);
const UNLOCK: &str = svg!(
    r#"<rect x="3" y="7.5" width="10" height="6" rx="1.5"/><path d="M5.5 7.5V5a2.5 2.5 0 0 1 4.8-1"/>"#
);
const ARROW_UP: &str = svg!(r#"<path d="M8 13V3"/><path d="M4 7l4-4 4 4"/>"#);
const ARROW_DOWN: &str = svg!(r#"<path d="M8 3v10"/><path d="M4 9l4 4 4-4"/>"#);
const QUEUE: &str =
    svg!(r#"<path d="M2.5 4h11M2.5 8h7.5M2.5 12h5.5"/><path d="M11.5 10l2.5 2-2.5 2"/>"#);
const DETAIL: &str = svg!(
    r#"<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><path d="M9.5 2.5v11"/><path d="M4.5 6h2.5M4.5 9h2.5"/>"#
);
const LOGS: &str = svg!(r#"<path d="M2.5 4h11M2.5 8h11M2.5 12h7"/>"#);
const SESSIONS: &str = svg!(
    r#"<rect x="2" y="2.5" width="10" height="7" rx="1.5"/><path d="M4.5 6h5"/><path d="M4.5 11.5v1a1.5 1.5 0 0 0 1.5 1.5h6.5a1.5 1.5 0 0 0 1.5-1.5V6.5a1.5 1.5 0 0 0-1.5-1.5H12"/>"#
);
const SEND: &str = svg!(r#"<path d="M14 2L7.2 8.8"/><path d="M14 2L9.5 14L7.2 8.8L2 6.5Z"/>"#);
const UI_KIT: &str = svg!(
    r#"<path d="M8 1.8l2.2 2.2L8 6.2 5.8 4z"/><path d="M3.9 5.8L6.1 8 3.9 10.2 1.7 8z"/><path d="M12.1 5.8L14.3 8l-2.2 2.2L9.9 8z"/><path d="M8 9.8l2.2 2.2L8 14.2 5.8 12z"/>"#
);
const FOLD_LEFT: &str = svg!(r#"<path d="M8.5 4L4.5 8l4 4"/><path d="M12.5 4L8.5 8l4 4"/>"#);
const FOLD_RIGHT: &str = svg!(r#"<path d="M7.5 4l4 4-4 4"/><path d="M3.5 4l4 4-4 4"/>"#);
const PLAY: &str = svg!(r#"<polygon points="4 2 13.3 8 4 14 4 2"/>"#);
const STOP: &str = svg!(r#"<rect x="2.5" y="2.5" width="11" height="11" rx="1.5"/>"#);
const LEFT: &str = svg!(r#"<path d="M10 12L6 8l4-4"/>"#);
const RIGHT: &str = svg!(r#"<path d="M6 12l4-4-4-4"/>"#);
const UP: &str = svg!(r#"<path d="M4 10l4-4 4 4"/>"#);
const DOWN: &str = svg!(r#"<path d="M4 6l4 4 4-4"/>"#);
const ALL_SEEN: &str =
    svg!(r#"<path d="M12 4L4.7 11.3 1.3 8"/><path d="M14.7 6.7L9.7 11.7 8.7 10.7"/>"#);
const CLEAN_UP: &str = svg!(
    r#"<path d="M4.7 14L1.8 11.1a1.6 1.6 0 0 1 0-2.3l6.4-6.4a1.6 1.6 0 0 1 2.3 0l3.7 3.7a1.6 1.6 0 0 1 0 2.3L8.7 14"/><path d="M14.7 14H4.7"/><path d="M3.3 7.3l6 6"/>"#
);
const PARK: &str =
    svg!(r#"<circle cx="8" cy="8" r="6.5"/><path d="M6 11.3V4.7h2.7a2 2 0 0 1 0 4H6"/>"#);
const UNPARK: &str =
    svg!(r#"<path d="M6 9.3L2.7 6 6 2.7"/><path d="M2.7 6h7a3.6 3.6 0 0 1 0 7.3H7.3"/>"#);
const FINE: &str = svg!(r#"<circle cx="8" cy="8" r="6.5"/><path d="M6 8l1.4 1.4L10.7 6"/>"#);
const RELEASE: &str = svg!(
    r#"<path d="M8.4 1.7a1.3 1.3 0 0 0-.9-.4H2.7a1.3 1.3 0 0 0-1.4 1.4v4.8c0 .3.1.7.4.9l5.8 5.8a1.6 1.6 0 0 0 2.3 0l4.4-4.4a1.6 1.6 0 0 0 0-2.3z"/><circle cx="5" cy="5" r=".4" fill="white"/>"#
);
const PENDING: &str = svg!(
    r#"<path d="M6.7 1.5a6.5 6.5 0 0 1 2.6 0"/><path d="M9.3 14.5a6.5 6.5 0 0 1-2.6 0"/><path d="M11.7 2.5a6.5 6.5 0 0 1 1.8 1.8"/><path d="M1.5 9.3a6.5 6.5 0 0 1 0-2.6"/><path d="M13.5 11.7a6.5 6.5 0 0 1-1.8 1.8"/><path d="M14.5 6.7a6.5 6.5 0 0 1 0 2.6"/><path d="M2.5 4.3a6.5 6.5 0 0 1 1.8-1.8"/><path d="M4.3 13.5a6.5 6.5 0 0 1-1.8-1.8"/>"#
);
const FAILED: &str =
    svg!(r#"<circle cx="8" cy="8" r="6.5"/><path d="M8 5.3V8"/><path d="M8 10.7h.01"/>"#);
const INFO: &str =
    svg!(r#"<circle cx="8" cy="8" r="6.5"/><path d="M8 7.3v3.4"/><path d="M8 5.3h.01"/>"#);
const APP_WINDOW: &str = svg!(
    r#"<rect x="1.5" y="2.7" width="13" height="10.6" rx="1.4"/><path d="M6.7 2.7v2.6"/><path d="M1.5 5.3h13"/><path d="M4 2.7v2.6"/>"#
);
const BUG: &str = svg!(
    r#"<path d="M5.3 1.5l1.3 1.3"/><path d="M9.4 2.8l1.3-1.3"/><path d="M6 4.8v-.7a2 2 0 1 1 4 0v.7"/><path d="M8 13.3c-2.2 0-4-1.8-4-4V7.3a2.7 2.7 0 0 1 2.7-2.6h2.6A2.7 2.7 0 0 1 12 7.3v2c0 2.2-1.8 4-4 4"/><path d="M8 13.3V7.3"/><path d="M4.3 6C3 5.9 2 4.7 2 3.3"/><path d="M4 8.7H1.5"/><path d="M2 14c0-1.4 1.1-2.6 2.5-2.7"/><path d="M14 3.3c0 1.4-1.1 2.6-2.3 2.7"/><path d="M14.5 8.7H12"/><path d="M11.5 11.3c1.4.1 2.5 1.3 2.5 2.7"/>"#
);
const FLASK: &str = svg!(
    r#"<path d="M9.3 1.5v4c0 .2.1.4.2.6l3.7 6.7a1.3 1.3 0 0 1-1.2 2H4a1.3 1.3 0 0 1-1.2-2l3.7-6.7c.1-.2.2-.4.2-.6v-4"/><path d="M4.3 10h7.4"/><path d="M5.7 1.5h4.6"/>"#
);
const WRENCH: &str = svg!(
    r#"<path d="M9.8 4.2a.7.7 0 0 0 0 1l1 1a.7.7 0 0 0 1 0l2.5-2.5a4 4 0 0 1-5.3 5.3l-4.6 4.6a1.4 1.4 0 0 1-2-2l4.6-4.6a4 4 0 0 1 5.3-5.3z"/>"#
);
const GAUGE: &str = svg!(
    r#"<path d="M2.5 11.5a5.5 5.5 0 1 1 11 0"/><path d="M8 11.5l3-4"/><circle cx="8" cy="11.5" r="1"/>"#
);
const LIST: &str = svg!(
    r#"<circle cx="3" cy="4.5" r=".7"/><circle cx="3" cy="8" r=".7"/><circle cx="3" cy="11.5" r=".7"/><path d="M6 4.5h7.5M6 8h7.5M6 11.5h7.5"/>"#
);
const TERMINAL: &str = svg!(
    r#"<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><path d="M4.5 6l2 2-2 2"/><path d="M8 10h3.5"/>"#
);
const NOTEBOOK: &str = svg!(
    r#"<rect x="3.5" y="2.5" width="9.5" height="11" rx="1.5"/><path d="M2 5.5h2.5M2 8h2.5M2 10.5h2.5M6.5 6h4M6.5 9h4"/>"#
);
const MAGNIFIER: &str = svg!(r#"<circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5L14 14"/>"#);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Repos,
    PullRequest,
    Tickets,
    Review,
    Activity,
    Warning,
    BottomPanel,
    Moon,
    Bell,
    BellOff,
    Gear,
    Power,
    External,
    Plus,
    Minus,
    Comment,
    DevChat,
    Commit,
    Check,
    Copy,
    Cross,
    Close,
    Refresh,
    Pause,
    Expand,
    Download,
    Merge,
    Unlock,
    ArrowUp,
    ArrowDown,
    Queue,
    Detail,
    Logs,
    Sessions,
    Send,
    UiKit,
    FoldLeft,
    FoldRight,
    Play,
    Stop,
    Left,
    Right,
    Up,
    Down,
    AllSeen,
    CleanUp,
    Park,
    Unpark,
    Fine,
    Release,
    Pending,
    Failed,
    Info,
    AppWindow,
    Bug,
    Flask,
    Wrench,
    Gauge,
    List,
    Terminal,
    Notebook,
    Magnifier,
}

impl Icon {
    fn svg(self) -> &'static str {
        match self {
            Icon::Repos => REPOS,
            Icon::PullRequest => PULL_REQUEST,
            Icon::Tickets => TICKETS,
            Icon::Review => REVIEW,
            Icon::Activity => ACTIVITY,
            Icon::Warning => WARNING,
            Icon::BottomPanel => BOTTOM_PANEL,
            Icon::Moon => MOON,
            Icon::Bell => BELL,
            Icon::BellOff => BELL_OFF,
            Icon::Gear => GEAR,
            Icon::Power => POWER,
            Icon::External => EXTERNAL,
            Icon::Plus => PLUS,
            Icon::Minus => MINUS,
            Icon::Comment => COMMENT,
            Icon::DevChat => DEV_CHAT,
            Icon::Commit => COMMIT,
            Icon::Check => CHECK,
            Icon::Copy => COPY,
            Icon::Cross => CROSS,
            Icon::Close => CLOSE,
            Icon::Refresh => REFRESH,
            Icon::Expand => EXPAND,
            Icon::Pause => PAUSE,
            Icon::Download => DOWNLOAD,
            Icon::Merge => MERGE,
            Icon::Unlock => UNLOCK,
            Icon::ArrowUp => ARROW_UP,
            Icon::ArrowDown => ARROW_DOWN,
            Icon::Queue => QUEUE,
            Icon::Detail => DETAIL,
            Icon::Logs => LOGS,
            Icon::Sessions => SESSIONS,
            Icon::Send => SEND,
            Icon::UiKit => UI_KIT,
            Icon::FoldLeft => FOLD_LEFT,
            Icon::FoldRight => FOLD_RIGHT,
            Icon::Play => PLAY,
            Icon::Stop => STOP,
            Icon::Left => LEFT,
            Icon::Right => RIGHT,
            Icon::Up => UP,
            Icon::Down => DOWN,
            Icon::AllSeen => ALL_SEEN,
            Icon::CleanUp => CLEAN_UP,
            Icon::Park => PARK,
            Icon::Unpark => UNPARK,
            Icon::Fine => FINE,
            Icon::Release => RELEASE,
            Icon::Pending => PENDING,
            Icon::Failed => FAILED,
            Icon::Info => INFO,
            Icon::AppWindow => APP_WINDOW,
            Icon::Bug => BUG,
            Icon::Flask => FLASK,
            Icon::Wrench => WRENCH,
            Icon::Gauge => GAUGE,
            Icon::List => LIST,
            Icon::Terminal => TERMINAL,
            Icon::Notebook => NOTEBOOK,
            Icon::Magnifier => MAGNIFIER,
        }
    }

    pub fn image(self, size: f32) -> Image<'static> {
        let uri = format!("bytes://icon-{self:?}.svg");
        Image::from_bytes(uri, self.svg().as_bytes()).fit_to_exact_size(egui::Vec2::splat(size))
    }

    pub fn paint(self, ui: &Ui, rect: Rect, colour: Color32) {
        let uri = format!("bytes://icon-{self:?}.svg");
        Image::from_bytes(uri, self.svg().as_bytes())
            .tint(colour)
            .paint_at(ui, rect);
    }
}
