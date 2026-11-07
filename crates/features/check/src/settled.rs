//! A review's note that approves the PR and that your session settled with "not changed" is muted: the approval asks
//! nothing more, so the note is no open comment and Merge does not wait for it.
use prw_core::keep;
use prw_core::store::Connection;
use prw_pr::closed::UNCHANGED;
use prw_pr::picture::Picture;

/// Take out of each picture the approving notes settled with "not changed", and their count.
pub fn mute(conn: &Connection, pictures: &mut [Picture]) {
    for picture in pictures {
        let key = picture.key.clone();
        let settled = |id: &str| {
            keep::note_get(conn, "said", &format!("{key}/{id}"))
                .ok()
                .flatten()
                .is_some_and(|word| word.starts_with(UNCHANGED))
        };
        let (muted, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut picture.threads)
            .into_iter()
            .partition(|thread| thread.approved && settled(&thread.id));
        picture.threads = kept;
        let counted =
            u32::try_from(muted.iter().filter(|thread| !thread.answered).count()).unwrap_or(0);
        picture.teammate_comments = picture.teammate_comments.saturating_sub(counted);
    }
}
