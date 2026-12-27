use crate::common::fixed::*;
use crate::common::watching::fields_with;
use prw_window::accounts::{Accounts, Login, SignIn, SignInPrompt};
use prw_window::appearance::Appearance;
use prw_window::busyask::{BusyQuestion, BusyWay};
use prw_window::health::Check;
use prw_window::myprs::{Cover, MyPrs};
use prw_window::reviewnow::Pressed;
use prw_window::updateline::{Show, UpdateLine};

const RUNNING: &str = include_str!("../worlds/my-prs-review-running.json");
pub const GROUPED: &str = include_str!("../worlds/my-prs-story-folded.json");

pub struct Worlds;

impl Worlds {
    pub fn my_prs() -> MyPrs {
        Self::signed_in(serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture"))
    }

    fn signed_in(mut world: MyPrs) -> MyPrs {
        world.jira_signed_in = true;
        world
    }

    pub fn prs() -> Fixed {
        Fixed::new(Self::my_prs(), TICKETS_WORLD, REVIEWS_WORLD)
    }

    pub fn sessions_stops() -> Fixed {
        Self::prs().answering("/api/sessions", SESSIONS_STOP_WORLD)
    }

    pub fn prs_of(band: &'static str) -> Fixed {
        Fixed::new(
            Self::signed_in(
                serde_json::from_str::<MyPrs>(band).expect("valid my-prs world fixture"),
            ),
            TICKETS_WORLD,
            REVIEWS_WORLD,
        )
    }

    pub fn prs_fixing() -> Fixed {
        let mut world = Self::my_prs();
        world.band.cards[0].auto.auto_fix = true;
        Fixed::new(world, TICKETS_WORLD, REVIEWS_WORLD)
    }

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

    pub fn running_prs() -> Fixed {
        Self::prs_of(RUNNING)
    }

    pub fn running_press(word: &'static str, words: &'static str) -> Fixed {
        let mut world = Self::signed_in(
            serde_json::from_str::<MyPrs>(RUNNING).expect("valid running world fixture"),
        );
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

    pub fn tickets(tickets: &'static str) -> Fixed {
        Fixed::new(Self::my_prs(), tickets, REVIEWS_WORLD)
    }

    pub fn pictured(name: &'static str) -> Fixed {
        let mut world: serde_json::Value =
            serde_json::from_str(STAGES_TICKETS_WORLD).expect("a valid stages world");
        world["groups"][0]["rows"][0]["side"]["doc"] = serde_json::json!({
            "type": "doc", "version": 1, "content": [
                {"type": "mediaSingle", "content": [{"type": "media", "attrs": {"alt": name}}]}
            ]
        });
        let mut fixed = Self::tickets(Box::leak(world.to_string().into_boxed_str()));
        fixed.picture = Some(name);
        fixed
    }

    pub fn asks() -> Fixed {
        let mut fixed = Self::tickets(ASKS_WORLD);
        fixed.needed = Some(NEEDED_WORLD);
        fixed
    }

    pub fn reviews(reviews: &'static str) -> Fixed {
        Fixed::new(Self::my_prs(), TICKETS_WORLD, reviews)
    }

    pub fn switched_reviews(on: bool) -> Fixed {
        let mut world: serde_json::Value =
            serde_json::from_str(REVIEWS_GO_WORLD).expect("a valid reviews go world");
        let card = &mut world["band"]["bands"][0]["rows"][0]["card"];
        card["autoReview"] = serde_json::json!({"on": on, "words": "From the repo rule"});
        card["go"]["asks"] = serde_json::json!(!on);
        Self::reviews(Box::leak(world.to_string().into_boxed_str()))
    }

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

    pub fn self_acting_off() -> Fixed {
        let mut fixed = Self::prs();
        fixed.fields = fields_with("auto_merge.on", "false");
        fixed
    }

    pub fn both_providers() -> Fixed {
        let mut accounts: Accounts = serde_json::from_str(include_str!("../worlds/settings.json"))
            .expect("valid accounts world fixture");
        accounts.provider.claude = Login {
            signed_in: true,
            why: String::new(),
            ..Default::default()
        };
        accounts.provider.agy = Some(Login {
            signed_in: true,
            why: String::new(),
            ..Default::default()
        });
        let mut fixed = Self::prs();
        fixed.accounts = Some(accounts);
        fixed
    }

    pub fn claude_signed_out() -> Fixed {
        let mut accounts: Accounts = serde_json::from_str(include_str!("../worlds/settings.json"))
            .expect("valid accounts world fixture");
        accounts.provider.claude = Login {
            signed_in: false,
            installed: true,
            install_url: None,
            why: "Not signed in".into(),
            ..Default::default()
        };
        let mut fixed = Self::prs();
        fixed.accounts = Some(accounts);
        fixed
    }

    pub fn agy_signed_out() -> Fixed {
        let mut accounts: Accounts = serde_json::from_str(include_str!("../worlds/settings.json"))
            .expect("valid accounts world fixture");
        accounts.provider.agy = Some(Login {
            signed_in: false,
            why: "Not signed in".into(),
            ..Default::default()
        });
        let mut fixed = Self::prs();
        fixed.accounts = Some(accounts);
        fixed
    }

    pub fn agy_signing_in_enter() -> Fixed {
        let mut accounts: Accounts = serde_json::from_str(include_str!("../worlds/settings.json"))
            .expect("valid accounts world fixture");
        let sign_in: SignIn = serde_json::from_str(
            r#"{"target":"agy","link":"https://auth.acme.test/agy/login","asksEnter":true,"said":["Press Enter to continue"]}"#,
        )
        .expect("valid sign-in fixture");
        accounts.provider.agy = Some(Login {
            signed_in: false,
            installed: true,
            install_url: None,
            why: "Not signed in".into(),
            account: String::new(),
            sign_in: Some(sign_in),
            no_answer: None,
        });
        let mut fixed = Self::prs();
        fixed.accounts = Some(accounts);
        fixed
    }

    pub fn claude_signing_in() -> Fixed {
        let mut accounts: Accounts = serde_json::from_str(include_str!("../worlds/settings.json"))
            .expect("valid accounts world fixture");
        accounts.provider.claude = Login {
            signed_in: false,
            installed: true,
            install_url: None,
            why: "Not signed in".into(),
            account: String::new(),
            sign_in: Some(SignIn {
                target: "claude".into(),
                link: "https://auth.acme.test/login/9f3k".into(),
                prompt: SignInPrompt {
                    asks_code: true,
                    ..Default::default()
                },
                ..Default::default()
            }),
            no_answer: None,
        };
        let mut fixed = Self::prs();
        fixed.accounts = Some(accounts);
        fixed
    }

    pub fn appearance() -> Fixed {
        let mut fixed = Self::prs();
        fixed.look = Some(Appearance::default());
        fixed
    }

    pub fn update_button() -> Fixed {
        let mut line: UpdateLine =
            serde_json::from_str(UPDATE_WORLD).expect("valid update line world fixture");
        line.show = Show::Button;
        line.why = None;
        let mut fixed = Self::prs();
        fixed.update = Some(line);
        fixed
    }

    pub fn welcome_pick_provider() -> Fixed {
        let mut fixed = Self::prs();
        fixed.welcome = Some(prw_window::welcome::Welcome {
            rows: vec![prw_window::welcome::MissingRow {
                key: "provider-pick".into(),
                title: "Pick the default provider".into(),
                say: "Claude Code and Antigravity are both signed in.".into(),
                button: String::new(),
                link: String::new(),
                after: String::new(),
                choices: vec![
                    prw_window::welcome::Choice {
                        value: "claude".into(),
                        label: "Use Claude Code".into(),
                    },
                    prw_window::welcome::Choice {
                        value: "agy".into(),
                        label: "Use Antigravity".into(),
                    },
                ],
                ..Default::default()
            }],
        });
        fixed
    }

    pub fn welcome_no_provider() -> Fixed {
        let mut fixed = Self::prs();
        fixed.welcome = Some(prw_window::welcome::Welcome {
            rows: vec![prw_window::welcome::MissingRow {
                key: "provider-none".into(),
                title: "No AI provider signed in".into(),
                say: "Sign in to Claude Code or Antigravity to run PR Watch's sessions.".into(),
                button: "Open Settings › AI provider".into(),
                link: String::new(),
                after: String::new(),
                choices: Vec::new(),
                ..Default::default()
            }],
        });
        fixed
    }

    pub fn welcome_github_token() -> Fixed {
        let mut fixed = Self::prs();
        fixed.welcome = Some(prw_window::welcome::Welcome {
            rows: vec![prw_window::welcome::MissingRow {
                key: "login".into(),
                title: "GitHub: not signed in".into(),
                say: "Paste a token so PR Watch can read your PRs.".into(),
                token: "github.com".into(),
                token_page: "https://github.com/settings/tokens/new".into(),
                ..Default::default()
            }],
        });
        fixed
    }

    pub fn health_sign_in() -> Fixed {
        let mut fixed = Self::prs();
        let mut health = health_of(false);
        health.checks.push(Check {
            id: "background".into(),
            level: "red".into(),
            name: "Background reviews".into(),
            text: "Claude Code cannot be used".into(),
            fix: "Run claude auth login in a terminal.".into(),
            sign_in: "claude".into(),
            command: "claude auth login".into(),
        });
        fixed.health = Some(health);
        fixed
    }

    pub fn activity_learned() -> Fixed {
        Self::prs().answering(
            "/api/activity",
            r#"{"items":[{"at":"2026-11-23T14:40:00Z","kind":"learned","repo":"api","number":215,"text":"api: added parameterized SQL rule","detail":"add: Keep SQL queries parameterized","url":"https://github.com/acme/api/pull/215","rev_id":"rev-1","undone":false,"repeat":true,"promote_id":"rev-1"}],"page":1,"pages":1,"total":1,"kinds":{"learned":1},"repos":["api"],"models":[]}"#,
        )
    }

    pub fn settings_learned() -> Fixed {
        Self::prs().answering(
            "/api/settings/ai-provider",
            r#"{"switches":[{"which":"review_skills","on":true,"status":"Installed.","how":["prw-pr-review"]}],"rules":[],"instructions":{"items":[],"learned":[{"scope":"api","place":"api","watched":true,"steps":"Plan and build, Private review, Fix","text":"- Keep SQL queries parameterized\n","count":1}],"repos":["api"],"skills":["ticket-workflow"],"mine":{"skill":"","gone":"","said":"","choices":[["","None"]]}}}"#,
        )
    }
}
