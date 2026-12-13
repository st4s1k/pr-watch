use prw_pr::picture::{Picture, Said};

use super::WordsRead;
use crate::claim::Claim;
use crate::pass::ReviewPass;
use crate::sessionworld::{World, KEY, NOW};

const HEAD: &str = "abc1230";

fn said(by: &str, anchor: &str) -> Said {
    Said {
        by: by.into(),
        at: "2026-12-10T14:04:28Z".into(),
        kind: "reply".into(),
        url: format!("https://github.com/acme/orders/pull/301#{anchor}"),
    }
}

#[test]
fn only_the_words_the_pass_was_shown_start_no_second_pass() {
    let mut w = World::new("words-read");
    w.picture(&Picture {
        key: KEY.into(),
        head: HEAD.parse().ok(),
        said: vec![
            said("vic", "discussion_r18050"),
            said("lena", "issuecomment-55580"),
        ],
        ..Picture::default()
    });
    w.running("s1");
    Claim::take(&mut w.conn, KEY, &Claim::new("s1", HEAD, "ann", NOW), false).unwrap();

    let news = w.ctx(|_, _, _, ctx| {
        let words = WordsRead::of(KEY);
        words.add(ctx.conn, "s1", NOW, [18050]).unwrap();
        words.add(ctx.conn, "s2", NOW, [55580]).unwrap();
        ReviewPass::of(KEY).settle(ctx, "s1", HEAD).unwrap();
        ctx.picture(KEY).unwrap().news()
    });

    assert_eq!(news, ["lena"]);
}
