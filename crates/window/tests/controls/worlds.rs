// The worlds a scene stands over: `Fixed` answering the world files of `tests/worlds/`, with one thing changed where a control
// needs a state the file does not hold.
use crate::common::fixed::*;
use prw_window::accounts::Accounts;
use prw_window::appearance::Appearance;
use prw_window::busyask::{BusyQuestion, BusyWay};
use prw_window::myprs::{Cover, MyPrs};
use prw_window::reviewnow::Pressed;
use prw_window::updateline::{Show, UpdateLine};

const RUNNING: &str = include_str!("../worlds/my-prs-review-running.json");
pub const GROUPED: &str = include_str!("../worlds/my-prs-story-folded.json");

pub struct Worlds;

impl Worlds {
    pub fn my_prs() -> MyPrs {
        Self::signed_in(MyPrs::parse(WORLD).expect("valid my-prs world fixture"))
    }

    /// The band as `prw` gives it with Jira signed in, so that My tickets stays.
    fn signed_in(mut world: MyPrs) -> MyPrs {
        world.jira_signed_in = true;
        world
    }

    /// My PRs over the plain world.
    pub fn prs() -> Fixed {
        Fixed::new(Self::my_prs(), TICKETS_WORLD, REVIEWS_WORLD)
    }

    /// My PRs over another band.
    pub fn prs_of(band: &'static str) -> Fixed {
        Fixed::new(
            Self::signed_in(MyPrs::parse(band).expect("valid my-prs world fixture")),
            TICKETS_WORLD,
            REVIEWS_WORLD,
        )
    }

    /// My PRs whose first card has Auto-fix on, so that Auto-push can be pressed.
    pub fn prs_fixing() -> Fixed {
        let mut world = Self::my_prs();
        world.band.cards[0].auto_fix = true;
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

    /// My PRs whose first card shows the press `word` (its button's `words`) on its row that waits for you.
    pub fn prs_offering(word: &'static str, words: &'static str) -> Fixed {
        let mut world = Self::my_prs();
        let press = world.band.cards[0]
            .fold
            .as_mut()
            .expect("the world has a fold")
            .rows[2]
            .owner
            .again
            .as_mut()
            .expect("the world offers a press on its third row");
        press.word = word.into();
        press.words = words.into();
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

    /// My PRs whose first card runs a private review, with the presses `prw` gives it (Pause and Stop).
    pub fn running_prs() -> Fixed {
        Self::prs_of(RUNNING)
    }

    /// The running review with its first press changed to `word` (its words are `words`).
    pub fn running_press(word: &'static str, words: &'static str) -> Fixed {
        let mut world =
            Self::signed_in(MyPrs::parse(RUNNING).expect("valid running world fixture"));
        let press = &mut world.band.cards[0]
            .review
            .as_mut()
            .expect("a running review")
            .run
            .presses[0];
        press.word = word.into();
        press.words = words.into();
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

    /// My PRs whose first card has a call that no session holds, so that Start a fix session shows.
    pub fn prs_unheld() -> Fixed {
        let mut world = Self::my_prs();
        let owner = &mut world.band.cards[0]
            .fold
            .as_mut()
            .expect("the world has a fold")
            .rows[2]
            .owner;
        owner.again = None;
        owner.start = true;
        owner.holds = String::new();
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

    /// My PRs with the offline cover over its list.
    pub fn prs_offline() -> Fixed {
        let mut world = Self::my_prs();
        world.cover = Some(Cover {
            line: "Can't reach github.com".into(),
            sub: "VPN or network?".into(),
            retry: true,
            spin: false,
        });
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

    /// The tickets world `tickets` (a file of `tests/worlds/`), with the plain My PRs.
    pub fn tickets(tickets: &'static str) -> Fixed {
        Fixed::new(Self::my_prs(), tickets, REVIEWS_WORLD)
    }

    /// My tickets over the world of tickets that ask: a question to answer, a plan to build, a dialog to pick in, a question for
    /// others, and the asks for a ticket.
    pub fn asks() -> Fixed {
        let mut fixed = Self::tickets(ASKS_WORLD);
        fixed.needed = Some(NEEDED_WORLD);
        fixed
    }

    /// PR reviews over the world `reviews`.
    pub fn reviews(reviews: &'static str) -> Fixed {
        Fixed::new(Self::my_prs(), TICKETS_WORLD, reviews)
    }

    /// PR reviews of the buttons world, where Review now is answered with the question every busy worker asks.
    pub fn busy_reviews() -> Fixed {
        let way = |title: &str, text: &str| {
            Some(BusyWay {
                title: title.into(),
                text: text.into(),
            })
        };
        let mut fixed = Self::reviews(REVIEWS_GO_WORLD);
        fixed.pressed = Pressed {
            message: "api #212: waits at the front, its queue's workers are busy".into(),
            busy: Some(BusyQuestion {
                key: "api#212".into(),
                queue: "prs".into(),
                title: "All 2 PR-review workers are busy".into(),
                sub: "Start api #212 now?".into(),
                pause: way(
                    "Pause web #81 and start it",
                    "It keeps its work and goes on next.",
                ),
                add: way(
                    "Add another worker and start it",
                    "3 reviews at the same time.",
                ),
                wait: way("Wait at the front", "It starts when a worker is free."),
                kept: None,
            }),
        };
        fixed
    }

    /// Settings with GitHub signed out, so that its Sign in shows.
    pub fn github_signed_out() -> Fixed {
        let mut accounts = Accounts::parse(include_str!("../worlds/settings.json"))
            .expect("valid accounts world fixture");
        accounts.github.signed_in = String::new();
        accounts.github.why = "gh is not signed in".into();
        let mut fixed = Self::prs();
        fixed.accounts = Some(accounts);
        fixed
    }

    /// The plain world with a look kept, so that Settings › Appearance shows its lists.
    pub fn appearance() -> Fixed {
        let mut fixed = Self::prs();
        fixed.look = Some(Appearance::default());
        fixed
    }

    /// The plain world with the update line as the Update button.
    pub fn update_button() -> Fixed {
        let mut line = UpdateLine::parse(UPDATE_WORLD).expect("valid update line world fixture");
        line.show = Show::Button;
        line.why = None;
        let mut fixed = Self::prs();
        fixed.update = Some(line);
        fixed
    }
}
