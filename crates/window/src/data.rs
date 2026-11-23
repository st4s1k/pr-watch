// The remaining sample data for the pane that has not moved to `prw serve` yet (Recent). My PRs reads from `/api/my-prs`,
// My tickets from `/api/tickets`, Errors from `/api/errors`, Activity from `/api/activity`, Logs from `/api/logs` and
// Sessions from `/api/sessions`; this file goes when Recent moves.

#[derive(Clone, Copy)]
pub enum Kind {
    NewPr,
    Held,
    Reply,
    Push,
}

pub const RECENT: [(Kind, &str, &str); 5] = [
    (Kind::NewPr, "api #215: new PR by Lena Kim", "14:30"),
    (Kind::Held, "web #80 held (old Stale-main guard)", "13:44"),
    (Kind::Reply, "api #209: reply from James Okafor", "13:42"),
    (Kind::Push, "web #80: new push by James Okafor", "09:30"),
    (Kind::NewPr, "web #81: new PR by Lena Kim", "08:30"),
];
