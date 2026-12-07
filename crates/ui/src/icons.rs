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
    Commit,
    Check,
    Copy,
    Cross,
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
}

impl Icon {
    fn svg(self) -> &'static str {
        match self {
            Icon::Repos => svg!(
                r#"<path d="M2.5 5.5L8 3l5.5 2.5L8 8z"/><path d="M2.5 8.5L8 11l5.5-2.5"/><path d="M2.5 11.5L8 14l5.5-2.5"/>"#
            ),
            Icon::PullRequest => svg!(
                r#"<circle cx="4.5" cy="3.5" r="1.6"/><circle cx="4.5" cy="12.5" r="1.6"/><circle cx="11.5" cy="12.5" r="1.6"/><path d="M4.5 5.1v5.8"/><path d="M11.5 10.9V6.5a2 2 0 0 0-2-2H7.6"/><path d="M9.2 3L7.6 4.5 9.2 6"/>"#
            ),
            Icon::Tickets => svg!(
                r#"<rect x="2.5" y="2.5" width="11" height="11" rx="2"/><path d="M5.5 8.2l1.8 1.8 3.2-4"/>"#
            ),
            Icon::Review => svg!(
                r#"<path d="M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z"/><circle cx="8" cy="8" r="2"/>"#
            ),
            Icon::Activity => svg!(r#"<path d="M1.5 8h3l2-4.5 3 9 2-4.5h3"/>"#),
            Icon::Warning => {
                svg!(r#"<path d="M8 2.5l6 10.5H2z"/><path d="M8 6.6v3"/><path d="M8 11.3v.2"/>"#)
            }
            Icon::BottomPanel => svg!(
                r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><path d="M1.5 9.5h13"/>"#
            ),
            Icon::Moon => svg!(r#"<path d="M13 9.6A5.5 5.5 0 1 1 6.4 3a4.4 4.4 0 0 0 6.6 6.6z"/>"#),
            Icon::Bell => svg!(
                r#"<path d="M4 11V7.2a4 4 0 0 1 8 0V11l1.2 1.4H2.8z"/><path d="M6.6 14.2h2.8"/>"#
            ),
            Icon::BellOff => svg!(
                r#"<path d="M4 11V7.2a4 4 0 0 1 8 0V11l1.2 1.4H2.8z"/><path d="M6.6 14.2h2.8"/><path d="M2 2l12 12"/>"#
            ),
            Icon::Gear => svg!(
                r#"<circle cx="8" cy="8" r="2.1"/><path d="M6.88 3.13L7.08 1.46L8.92 1.46L9.12 3.13L10.65 3.76L11.97 2.73L13.27 4.03L12.24 5.35L12.87 6.88L14.54 7.08L14.54 8.92L12.87 9.12L12.24 10.65L13.27 11.97L11.97 13.27L10.65 12.24L9.12 12.87L8.92 14.54L7.08 14.54L6.88 12.87L5.35 12.24L4.03 13.27L2.73 11.97L3.76 10.65L3.13 9.12L1.46 8.92L1.46 7.08L3.13 6.88L3.76 5.35L2.73 4.03L4.03 2.73L5.35 3.76z"/>"#
            ),
            Icon::Power => svg!(r#"<path d="M8 2v5.5"/><path d="M4.6 4.3a5 5 0 1 0 6.8 0"/>"#),
            Icon::External => svg!(
                r#"<path d="M9 2.5h4.5V7"/><path d="M13.5 2.5L7.5 8.5"/><path d="M12 9.5v3a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3"/>"#
            ),
            Icon::Plus => svg!(r#"<path d="M8 3v10M3 8h10"/>"#),
            Icon::Minus => svg!(r#"<path d="M3 8h10"/>"#),
            Icon::Comment => svg!(r#"<path d="M2.5 3.5h11v7h-6l-3 2.5v-2.5h-2z"/>"#),
            Icon::Commit => {
                svg!(r#"<circle cx="8" cy="8" r="2.2"/><path d="M1.5 8h4.3M10.2 8h4.3"/>"#)
            }
            Icon::Check => svg!(r#"<path d="M3.5 8.5l3 3 6-7"/>"#),
            Icon::Copy => svg!(
                r#"<rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 5.5V4a1.5 1.5 0 0 0-1.5-1.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5"/>"#
            ),
            Icon::Cross => svg!(r#"<path d="M4 4l8 8M12 4l-8 8"/>"#),
            Icon::Refresh => svg!(
                r#"<path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9L13.5 5.7"/><path d="M13.5 2.5v3.2h-3.2"/>"#
            ),
            Icon::Expand => svg!(
                r#"<path d="M10 2.5h3.5V6"/><path d="M6 13.5H2.5V10"/><path d="M13.5 2.5l-4.2 4.2"/><path d="M2.5 13.5l4.2-4.2"/>"#
            ),
            Icon::Pause => svg!(
                r#"<rect x="4" y="3" width="3" height="10" rx="1" fill="white" stroke="none"/><rect x="9" y="3" width="3" height="10" rx="1" fill="white" stroke="none"/>"#
            ),
            Icon::Download => svg!(
                r#"<path d="M8 2.5v7.5"/><path d="M4.8 7.2L8 10.4l3.2-3.2"/><path d="M3 13h10"/>"#
            ),
            Icon::Merge => svg!(
                r#"<circle cx="4.5" cy="3.5" r="1.8"/><circle cx="4.5" cy="12.5" r="1.8"/><circle cx="11.5" cy="8" r="1.8"/><path d="M4.5 5.3v5.4M4.5 5.3c0 2.2 2.4 2.7 5.2 2.7"/>"#
            ),
            Icon::Unlock => svg!(
                r#"<rect x="3" y="7.5" width="10" height="6" rx="1.5"/><path d="M5.5 7.5V5a2.5 2.5 0 0 1 4.8-1"/>"#
            ),
            Icon::ArrowUp => svg!(r#"<path d="M8 13V3"/><path d="M4 7l4-4 4 4"/>"#),
            Icon::ArrowDown => svg!(r#"<path d="M8 3v10"/><path d="M4 9l4 4 4-4"/>"#),
            Icon::Queue => svg!(
                r#"<path d="M2.5 4h11M2.5 8h7.5M2.5 12h5.5"/><path d="M11.5 10l2.5 2-2.5 2"/>"#
            ),
            Icon::Detail => svg!(
                r#"<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><path d="M9.5 2.5v11"/><path d="M4.5 6h2.5M4.5 9h2.5"/>"#
            ),
            Icon::Logs => svg!(r#"<path d="M2.5 4h11M2.5 8h11M2.5 12h7"/>"#),
            Icon::Sessions => svg!(
                r#"<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><path d="M4.5 6l2 2-2 2"/><path d="M8 10h3.5"/>"#
            ),
            Icon::Send => {
                svg!(r#"<path d="M14 2L7.2 8.8"/><path d="M14 2L9.5 14L7.2 8.8L2 6.5Z"/>"#)
            }
            Icon::UiKit => svg!(
                r#"<path d="M8 1.8l2.2 2.2L8 6.2 5.8 4z"/><path d="M3.9 5.8L6.1 8 3.9 10.2 1.7 8z"/><path d="M12.1 5.8L14.3 8l-2.2 2.2L9.9 8z"/><path d="M8 9.8l2.2 2.2L8 14.2 5.8 12z"/>"#
            ),
            Icon::FoldLeft => {
                svg!(r#"<path d="M8.5 4L4.5 8l4 4"/><path d="M12.5 4L8.5 8l4 4"/>"#)
            }
            Icon::FoldRight => {
                svg!(r#"<path d="M7.5 4l4 4-4 4"/><path d="M3.5 4l4 4-4 4"/>"#)
            }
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
