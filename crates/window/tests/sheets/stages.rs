use super::framed::{Act, Anchor, Cut, Stage};
use crate::common::fixed::{RUNNING_WORLD, WORLD};
use prw_window::pane::Pane;

const ROTATE: &str = "Rotate the keys of the upload client";
const RETRY: &str = "Retry upload on timeout";
const CACHE: &str = "Cache the ledger totals";
const SESSIONS_BOTTOM: f32 = 420.0;

pub struct Stages;

impl Stages {
    pub fn all() -> Vec<Stage> {
        vec![
            Stage {
                name: "tickets",
                pane: Pane::Tickets,
                world: WORLD,
                bottom: None,
                acts: const {
                    &[
                        Act::Click(ROTATE),
                        Act::Cut(Cut {
                            id: "detail-panel",
                            anchors: &[
                                Anchor::first("Chat about API-31"),
                                Anchor::every("Expand ticket"),
                            ],
                            air: 60.0,
                        }),
                        Act::Cut(Cut {
                            id: "tree-lines",
                            anchors: &[
                                Anchor::every(ROTATE),
                                Anchor::every("Keep the old keys for one release"),
                                Anchor::every("Write the rollback note"),
                            ],
                            air: 4.0,
                        }),
                        Act::Hover("Notifications"),
                        Act::Cut(Cut {
                            id: "tooltip-over-detail",
                            anchors: &[
                                Anchor::every("Notifications"),
                                Anchor::every("Expand ticket"),
                                Anchor::first("API-31 ↗"),
                            ],
                            air: 12.0,
                        }),
                    ]
                },
            },
            Stage {
                name: "prs",
                pane: Pane::List,
                world: WORLD,
                bottom: None,
                acts: const {
                    &[
                        Act::Click(RETRY),
                        Act::Click("Automation"),
                        Act::Cut(Cut {
                            id: "card-bar",
                            anchors: &[
                                Anchor::every("Auto-fix"),
                                Anchor::every("Auto-push"),
                                Anchor::every("Stages"),
                            ],
                            air: 56.0,
                        }),
                        Act::Hover("Fix the header on small screens"),
                        Act::Cut(Cut {
                            id: "row-states",
                            anchors: &[
                                Anchor::last(RETRY),
                                Anchor::every("Split the ledger writer"),
                                Anchor::every("Fix the header on small screens"),
                                Anchor::every("Drop the v1 routes"),
                            ],
                            air: 4.0,
                        }),
                    ]
                },
            },
            Stage {
                name: "running",
                pane: Pane::List,
                world: RUNNING_WORLD,
                bottom: None,
                acts: const {
                    &[
                        Act::Click(CACHE),
                        Act::Cut(Cut {
                            id: "working-step",
                            anchors: &[
                                Anchor::last("Review"),
                                Anchor::within("no lock on GitHub"),
                                Anchor::within("reading 4 files · working"),
                                Anchor::every("Find"),
                            ],
                            air: 8.0,
                        }),
                    ]
                },
            },
            Stage {
                name: "chat",
                pane: Pane::Chat,
                world: WORLD,
                bottom: None,
                acts: const {
                    &[
                        Act::Click("New chat"),
                        Act::Cut(Cut {
                            id: "chat-bubble",
                            anchors: &[
                                Anchor::every("Clear this chat"),
                                Anchor::every("SHOP-8600"),
                                Anchor::every("Undo"),
                            ],
                            air: 60.0,
                        }),
                        Act::Cut(Cut {
                            id: "chat-box",
                            anchors: &[
                                Anchor::every("Create it"),
                                Anchor::every("Message"),
                                Anchor::every("Attach"),
                                Anchor::every("Send"),
                            ],
                            air: 10.0,
                        }),
                    ]
                },
            },
            Stage {
                name: "sessions",
                pane: Pane::Sessions,
                world: WORLD,
                bottom: Some(SESSIONS_BOTTOM),
                acts: const {
                    &[Act::Cut(Cut {
                        id: "sessions-row",
                        anchors: &[Anchor::within("web #77"), Anchor::within("api #209")],
                        air: 4.0,
                    })]
                },
            },
        ]
    }

    pub fn ids() -> Vec<&'static str> {
        Self::all().iter().flat_map(Stage::ids).collect()
    }
}
