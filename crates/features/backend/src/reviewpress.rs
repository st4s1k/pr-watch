use prw_action::action::{Button, ReviewButton};
use prw_answers::actions::{BusyQuestion, Pressed, ReviewRefusal};
use prw_answers::queue::{QueueOutcome, QueuePress, Raise, Way};
use prw_answers::refusal::Refusal;
use prw_types::prkey::PrKey;
use prw_types::AskFor;
use serde_json::Value;

use crate::cardbuttons::CardButtons;
use crate::runtime::AppRuntime;

pub struct ReviewPress;

impl ReviewPress {
    fn message(body: &Value) -> String {
        body["message"].as_str().unwrap_or_default().to_string()
    }

    fn pressed_from_body(body: &Value) -> Pressed {
        let busy = (!body["busy"].is_null())
            .then(|| serde_json::from_value::<BusyQuestion>(body["busy"].clone()).ok())
            .flatten();
        Pressed {
            message: Self::message(body),
            busy,
        }
    }

    pub fn review_now_typed(
        runtime: &AppRuntime,
        pr: PrKey,
        auto: bool,
        ask: AskFor,
    ) -> Result<Pressed, ReviewRefusal> {
        let outcome =
            CardButtons::held_button(runtime, Button::Review(ReviewButton::Now { pr, auto, ask }));
        match outcome {
            Ok(Some((true, body))) => {
                runtime.nudge();
                Ok(Self::pressed_from_body(&body))
            }
            Ok(Some((false, body))) => Err(ReviewRefusal {
                message: Self::message(&body),
                line: body["line"].as_str().map(str::to_string),
            }),
            Ok(None) => Err(ReviewRefusal {
                message: "not a press of the review queue".into(),
                line: None,
            }),
            Err(why) => Err(ReviewRefusal {
                message: why.to_string(),
                line: None,
            }),
        }
    }

    pub fn queue_press_typed(
        runtime: &AppRuntime,
        press: &QueuePress,
    ) -> Result<QueueOutcome, Refusal> {
        let button = match press {
            QueuePress::Order { key, way } => ReviewButton::Move {
                key,
                dir: match way {
                    Way::Up => "up",
                    Way::Down => "down",
                },
            },
            QueuePress::Reset => ReviewButton::Order {
                keys: Vec::new(),
                reset: true,
                moved: None,
            },
            QueuePress::Workers { queue, n, ack } => ReviewButton::AtOnce {
                queue,
                n: Some(u64::from(*n)),
                ack: *ack,
            },
        };
        match CardButtons::held_button(runtime, Button::Review(button)) {
            Ok(Some((true, body))) => {
                runtime.nudge();
                Ok(QueueOutcome::Done(Self::message(&body)))
            }
            Ok(Some((false, body))) if body["ask"].is_object() => {
                let raise = serde_json::from_value::<Raise>(body["ask"].clone())
                    .map_err(|why| Refusal::failed(why.to_string()))?;
                runtime.nudge();
                Ok(QueueOutcome::Raise(raise))
            }
            Ok(Some((false, body))) => Err(Refusal::bad_input(Self::message(&body))),
            Ok(None) => Err(Refusal::bad_input("not a press of the review queue")),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }

    pub fn resume_typed(
        runtime: &AppRuntime,
        pr: PrKey,
        force: bool,
    ) -> Result<QueueOutcome, Refusal> {
        match CardButtons::held_button(runtime, Button::Review(ReviewButton::Resume { pr, force }))
        {
            Ok(Some((true, body))) => {
                runtime.nudge();
                Ok(QueueOutcome::Done(Self::message(&body)))
            }
            Ok(Some((false, body))) if body["ask"].is_object() => {
                let ask = &body["ask"];
                runtime.nudge();
                Ok(QueueOutcome::Ask {
                    title: ask["title"].as_str().unwrap_or_default().into(),
                    sub: ask["sub"].as_str().unwrap_or_default().into(),
                    yes: ask["yes"].as_str().unwrap_or_default().into(),
                })
            }
            Ok(Some((false, body))) => Err(Refusal::bad_input(Self::message(&body))),
            Ok(None) => Err(Refusal::bad_input("not a press of the review queue")),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }

    pub fn button_typed(
        runtime: &AppRuntime,
        button: ReviewButton<'_>,
    ) -> Result<Pressed, Refusal> {
        match CardButtons::held_button(runtime, Button::Review(button)) {
            Ok(Some((true, body))) => {
                runtime.nudge();
                Ok(Self::pressed_from_body(&body))
            }
            Ok(Some((false, body))) => Err(Refusal::bad_input(Self::message(&body))),
            Ok(None) => Err(Refusal::bad_input("not a press of the review queue")),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }
}
