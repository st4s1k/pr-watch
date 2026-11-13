// `prw-dev run inbox-take <app|bugs|tests|refactor>` (it replaced node's inbox-take.mjs): the lane's inbox into dev/queue/<lane>/
// (the maintainer, 2026-10-21: "queue as a folder, ok"). Each .item file becomes one pair <slug>.json + items/<slug>.md, its words
// unchanged; one with no Queued line gets one from its file's time. The inbox files used go to <inbox>/done/. The counts go in queue.log;
// a count that does not match removes the files made and exits 1: nothing taken. An item whose title is in the folder already is not
// written twice. Prints "took <N>", or "nothing to take" (exit 0) when the inbox has no file.
use super::files::with_lock;
use super::queueadd::Said;
use super::queuedir;
use crate::error::Error;
use crate::queue::inbox::has_inbox;
use crate::queue::Queue;
use std::path::Path;

pub const ARGS: &str = "<app|bugs|tests>";
pub const HELP: &str = "the lane's inbox into dev/queue/<lane>/ (the maintainer, 2026-10-21: \"queue as a folder, ok\"). Each .item file becomes one pair, its words unchanged; used files go to <inbox>/done/. Prints \"took <N>\", or \"nothing to take\".";

/// The call on the queue `q`: what it said and how it ended
pub fn take_on(q: &Queue, args: &[String]) -> Said {
    let mut told = Said::default();
    let lane = args.first().map_or("", String::as_str);
    if args.len() != 1 || !has_inbox(lane) {
        told.err = format!("usage: prw-dev run inbox-take {ARGS}\n");
        told.code = 1;
        return told;
    }
    if !q.ensure() {
        told.err = "inbox-take: the queue folder is not there (see queue.log)\n".to_string();
        told.code = 1;
        return told;
    }
    if let Err(why) = queuedir::run_on(q, &["sync".to_string()]) { // the branch as origin has it: another Mac may have moved it
        told.err = format!("{why}\n");
    }
    if !q.inbox_has_files(lane) {
        told.out = "nothing to take\n".to_string();
        return told;
    }
    let taken = with_lock(&q.tools.join("state/queue-folder.lock.d"), || { // the runner's sync waits: no half-made folder is committed
        let count = q.take_inbox(lane)?;
        q.save(&format!("inbox: {count} items from the {lane} inbox"));
        Ok::<_, Error>(count)
    })
    .and_then(|r| r);
    match taken {
        Ok(count) => told.out = format!("took {count}\n"),
        Err(why) => {
            told.err.push_str(&format!("{why}\n"));
            told.code = 1;
        }
    }
    told
}

/// `prw-dev run inbox-take <lane>`: the exit status
pub fn main(tools: &Path, args: &[String]) -> i32 {
    let told = take_on(&Queue::at(tools), args);
    print!("{}", told.out);
    eprint!("{}", told.err);
    told.code
}
