use crate::reader::holds::{By, Holds, How, Pause};

pub struct HoldWords<'a>(pub &'a Holds);

impl HoldWords<'_> {
    pub fn stop(&self) -> Vec<String> {
        let Some(st) = self.0.stop.as_ref() else {
            return vec![];
        };
        if !st.ended.is_empty() {
            return vec![
                format!("by you at {}: nothing runs", st.ended),
                "press Start (or prw-dev run start) to go on; interrupted items build again".into(),
            ];
        }
        let how = if st.how == How::Now {
            "now"
        } else {
            "after the current items"
        };
        vec![format!(
            "{how}, pressed at {}{}",
            st.since,
            if st.waits.is_empty() {
                String::new()
            } else {
                format!(" · waits for {}", st.waits)
            }
        )]
    }

    pub fn paused(&self) -> Vec<String> {
        let mut out = self.0.pause.as_ref().map_or(vec![], HoldWords::pause);
        out.extend(self.own());
        out
    }

    fn pause(p: &Pause) -> Vec<String> {
        let since = p
            .since
            .clone()
            .unwrap_or_else(|why| format!("an unknown time ({why})"));
        let mut out = vec![match p.by {
            By::You => format!("by you since {since}: no session starts until Resume"),
            By::Watchdog => format!("by the watchdog since {since}: {}", p.why),
            By::Network => format!(
                "no network since {since}: it goes on by itself when the health check is green"
            ),
        }];
        if !p.waiting_for.is_empty() {
            out.push(format!("not answering: {}", p.waiting_for.join(", ")));
        }
        out
    }

    fn own(&self) -> Vec<String> {
        let names = [
            ("queue", "the runner"),
            ("bugs", "the bug runner"),
            ("testfix", "the tests runner"),
            ("tools", "the tools runner"),
            ("refactor", "the Refactor runner"),
            ("tests", "the tests job"),
        ];
        names
            .iter()
            .filter_map(|(key, name)| {
                let since = self.0.lanes.get(*key)?;
                let since = since
                    .clone()
                    .unwrap_or_else(|why| format!("an unknown time ({why})"));
                Some(format!("{name} by you since {since}: it goes on at Resume"))
            })
            .collect()
    }
}
