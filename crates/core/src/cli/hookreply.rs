pub enum HookReply<'a> {
    Ok {
        id: &'a str,
        word: &'a str,
    },
    Ended {
        id: &'a str,
        word: &'a str,
        story: &'a str,
    },
    Start {
        id: &'a str,
        story: &'a str,
    },
    Ask {
        id: &'a str,
    },
    Prompt {
        story: &'a str,
        task: &'a str,
    },
    StopOwed {
        reason: &'a str,
    },
    Context {
        event: &'a str,
        text: &'a str,
    },
}
