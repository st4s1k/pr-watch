use crate::queueworld::{self, World, LANDED};
use crate::shipmark::{a_queued_part_item, parked_why, REFUSED_PART};
use prw_dev::cmds::queuedir;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use prw_dev::toolsland::queue::LandQueue as _;
use prw_dev::toolsland::world::Real;
use prw_dev::toolsland::ToolsLand;
use prw_dev::Error;
use serde_json::json;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

const ITEM: &str = "Big item";
const NOT_PUSHED: &str = "  queuedir: committed here, not on origin: queue.log says why";
const ALL_BUILT: &str =
    "**Big item.** *(S · bug)* Words.\nBuilt in 2 parts.\nPart 1 built.\nPart 2 built.\n";

struct Marked {
    real: Real,
    tmp: PathBuf,
    clone: PathBuf,
}

impl Marked {
    fn new(name: &str) -> Marked {
        let World { tmp, clone, q, .. } = a_queued_part_item(name);
        queueworld::git(&clone, &["update-ref", "refs/parked/big-item", "HEAD"]);
        fs::create_dir_all(q.tools.join("state/items")).unwrap();
        let mut real = Real::at(&q.tools);
        real.ship = RefCell::new(Ship::on(q, Lane::of("tools", "", "", "")));
        Marked { real, tmp, clone }
    }

    fn land(&self) -> ToolsLand<'_> {
        let real = &self.real;
        ToolsLand::new(real, real, real, real, real)
    }

    fn items(&self) -> PathBuf {
        self.clone.join("dev/state/items")
    }

    fn part(&self, text: &str) -> PathBuf {
        let part = self.items().join("tools-big-item.part-1.item");
        fs::write(&part, text).unwrap();
        part
    }

    fn kept(&self) -> PathBuf {
        self.items().join("tools-big-item.part-1.refused")
    }

    fn offline(&self) {
        let nowhere = self.tmp.join("nowhere.git");
        queueworld::git(
            &self.clone,
            &["remote", "set-url", "origin", nowhere.to_str().unwrap()],
        );
    }

    fn refusal(&self, words: &[&str]) -> String {
        let words: Vec<String> = words.iter().map(ToString::to_string).collect();
        match queuedir::run_on(&self.real.ship.borrow().q, &words) {
            Err(Error::Refused(why)) => why,
            taken => panic!("the queue takes {words:?}: {taken:?}"),
        }
    }

    fn files(&self, sub: &str) -> Vec<String> {
        queueworld::files(&self.real.ship.borrow().q, sub)
    }

    fn said(&self) -> Vec<String> {
        self.real.ship.borrow().said.borrow().clone()
    }

    fn parked_ref(&self) -> String {
        queueworld::git(&self.clone, &["for-each-ref", "refs/parked"])
    }

    fn is_parked_with_its_words(&self, text: &str, why: &str) {
        assert_eq!(self.files("tools"), Vec::<String>::new());
        assert_eq!(self.files("parked/tools"), ["big.json"]);
        let note = parked_why(&self.real.ship.borrow());
        assert!(note.contains(why), "{note}");
        assert!(note.contains(self.kept().to_str().unwrap()), "{note}");
        assert!(note.contains(LANDED), "{note}");
        assert_eq!(fs::read_to_string(self.kept()).unwrap(), text);
        assert_eq!(
            self.said(),
            [
                format!("  {why}"),
                format!("  parked \"{ITEM}\": {note} (dev/queue/parked; the queue goes on)"),
            ]
        );
        assert_eq!(self.parked_ref(), "");
    }
}

#[test]
fn a_part_whose_words_the_queue_refuses_parks_its_item_and_keeps_the_words() {
    let m = Marked::new("tools-part-refused");
    let part = m.part(REFUSED_PART);
    let why = m.refusal(&["replace", "tools", "big", part.to_str().unwrap()]);

    assert_eq!(m.real.queue_done(ITEM, LANDED), "");

    m.is_parked_with_its_words(REFUSED_PART, &why);
}

#[test]
fn refused_words_of_two_parts_built_in_one_go_are_kept_too() {
    let m = Marked::new("tools-parts-refused");
    let text = format!("{ALL_BUILT}Needs: item nosuch done\n");
    let part = m.part(&text);
    let why = m.refusal(&["replace", "tools", "big", part.to_str().unwrap()]);

    assert_eq!(m.real.queue_done(ITEM, LANDED), "");

    m.is_parked_with_its_words(&text, &why);
}

#[test]
fn a_last_part_marked_here_but_not_pushed_is_done() {
    let m = Marked::new("tools-last-part-offline");
    let part = m.part(ALL_BUILT);
    m.offline();

    assert_eq!(m.real.queue_done(ITEM, LANDED), "");

    assert_eq!(m.files("tools"), Vec::<String>::new());
    assert_eq!(m.files("done/tools"), ["big.json"]);
    assert_eq!(m.said(), [NOT_PUSHED, NOT_PUSHED]);
    assert_eq!(m.parked_ref(), "");
    assert!(!part.exists(), "the words are in the item");
}

#[test]
fn an_item_without_parts_marked_here_but_not_pushed_is_done() {
    let m = Marked::new("tools-done-offline");
    let q = &m.real.ship.borrow().q.clone();
    queueworld::put(q, "queued", "tools", "big", "Big item.", json!({}), true);
    m.offline();

    assert_eq!(m.real.queue_done(ITEM, LANDED), "");

    assert_eq!(m.files("tools"), Vec::<String>::new());
    assert_eq!(m.files("done/tools"), ["big.json"]);
    assert_eq!(m.said(), [NOT_PUSHED]);
    assert_eq!(m.parked_ref(), "");
}

#[test]
fn an_item_parked_here_but_not_pushed_is_parked() {
    let m = Marked::new("tools-park-offline");
    m.offline();

    m.land().park_item(ITEM, "tools/big-item", "red main");

    assert_eq!(m.files("tools"), Vec::<String>::new());
    assert_eq!(m.files("parked/tools"), ["big.json"]);
    let said = m.said();
    assert!(said.contains(&NOT_PUSHED.to_string()), "{said:?}");
    assert!(
        !said.iter().any(|line| line.contains("did not park")),
        "{said:?}"
    );
}

#[test]
fn words_and_park_both_refused_leave_the_item_queued_with_its_words_file() {
    let m = Marked::new("tools-part-park-refused");
    let part = m.part(REFUSED_PART);
    let why = m.refusal(&["replace", "tools", "big", part.to_str().unwrap()]);
    let q = m.real.ship.borrow().q.clone();
    queueworld::put(&q, "parked", "tools", "big", "Big item.", json!({}), false);
    let not = m.refusal(&["park", "tools", "big", "a try"]);

    assert_eq!(
        m.real.queue_done(ITEM, LANDED),
        "the queue folder refused the part's new words (see queue.log)"
    );

    assert_eq!(m.files("tools"), ["big.json"]);
    assert_eq!(fs::read_to_string(&part).unwrap(), REFUSED_PART);
    assert!(!m.kept().exists());
    assert_eq!(m.said(), [format!("  {why}"), format!("  {not}")]);
    assert_ne!(m.parked_ref(), "", "its parked build is still of use");
}
