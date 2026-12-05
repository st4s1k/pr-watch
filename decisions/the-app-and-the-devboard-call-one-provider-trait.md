---
name: the-app-and-the-devboard-call-one-provider-trait
date: 2026-12-05
section: how-we-build
state: in force
---

# The app and the devboard call one provider trait, and each model provider implements it.

The trait lives in `crates/core/src/cli/`. Its signatures say what the app needs, in the app's words. Examples are
start a session, resume it and send it a message. Others ask a one-shot question, read events and the transcript, list
models and read usage. Claude Code and agy each implement the trait in a file of their own. The app and the devboard
call only the trait and never ask which provider runs. A new provider is one new implementation plus its choice in
Settings. A test fails when code outside the folder names a provider's program, flag or file.

The AI SDK's providers for ACP and for Claude Code were weighed on 2026-12-05. They are TypeScript, and the host draws
the chat, so a session would lose its terminal. They cover no hooks and no skills.

Why: the maintainer, 2026-12-05, "there should be an abstraction layer, allowing for easy switching from one model
provider to another", then "abstraction contains app oriented signatures, any model provider can have their own
implementation of those signatures, but the app doesn't care about it" (topic agy-compat-questions). The app item
`item-pr-watchs-sessions-run-on` builds the trait, and a tools item moves the devboard onto it.

Then (2026-12-05, 02:42): an implementation may drive a terminal or speak a protocol from Rust, so PR Watch needs no TypeScript. The protocols are ACP (`agy acp`) and the NDJSON of `--input-format stream-json`, which `claude` and `agy` both take and the Agent SDK uses. No signature names a terminal. Why: the maintainer, 2026-12-05, "this way we need no typescript, just teach the app to understand different providers, be it ACP or Agent SDK".

Then (2026-12-05, 02:58): three ways work, all on Claude Code, all on agy, or mixed. The app has a global AI provider pick and, below it, a list of provider rules. A rule names a repo, an author or a session kind, and the most specific one wins, as in Repos & rules. The devboard keeps its mixed source order, and a pick of one provider holds for every session it covers, with no fallback to the other. Why: the maintainer, 2026-12-05, "most users will use one or the other, some, more advanced, users will want to mix and match, it all should work", then "like repos and rules", then "there are global configs, but more specific rules allow to override them".

Then (2026-12-05, 03:01): a provider rule also picks that provider's model and effort. So a plan can run on Fable and a build on Orchestrator (Neon). Both CLIs may be signed in at once, and the checks cover every provider in use. Why: the maintainer, 2026-12-05, "one provider models are more suited for some work, another for different kind of work, someone likes fable as the planner, but orchesrator neon as the implementer, for example".

Then (2026-12-05, 03:02): the default provider is the one signed in first. The pick and the rules show only once both are signed in, and every list offers only what can run. A session whose provider signed out starts on the default and says why. Why: the maintainer, 2026-12-05, "defaults to whatever is authenticated first, if another auth is added, there's now the ability to switch default providers", and "your job is to make it simple, intuitive and fool-proof".

Then (2026-12-05, 03:14): work never stops on one provider's usage. When a provider runs out, the week or its 5-hour window, sessions go on with the other provider and go back once it resets. This holds for the app's sessions, the devboard's runners and the dev chat. In away mode the devboard starts the dev chat's hand-over session on the other provider by itself. This ends "no fallback to the other" of 02:58. Why: at 03:06 the maintainer asked that work go on with the other provider during the night. At 03:08 they said a lost night of work must never happen. At 03:14 they added that Claude can stand in while the Gemini 5-hour window resets.

Then (2026-12-05, 09:42): a provider rule names one session kind and nothing else, with at most one rule per kind. The kinds are the ones PR Watch starts. The repo and author fields and the "most specific wins" order go. Why: the maintainer, 2026-12-05, "the rules are stupid, sessions should be specific not by user and repo, but by type of session".
