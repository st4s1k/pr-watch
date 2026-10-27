"""New ticket's spec for the chat part (bin/chat/): its skill, its words for the session, what its session may run
(`ticket-draft` and the reading words of bin/chatreads/), the card and the one button of its draft, and Undo of a change
to the draft. The session drafts; PR Watch's server creates or edits the ticket, only on your press."""
import sys
from typing import Any, Mapping, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import api as chat  # noqa: E402
from chatreads import api as chatreads  # noqa: E402
from newticket import clean, draft, needed  # noqa: E402

NAME = "New ticket"
WORD = "ticket-draft"                                  # pr-watch-ctl.sh's word of this chat's session (bin/ticketdraftctl.py)
FIRST = "Ask what the ticket is about, unless the context above already says."
CONTEXT = """Your user wants a Jira ticket drafted. You only draft: never create or edit a ticket yourself, and never run
jira-create.py or jira-description.py here. PR Watch's server creates or edits it when your user presses Create in Jira…
Write the ticket with the write-ticket skill (its layout and its sections 1 to 8, not section 9), every sentence to the
writing-std skill.

Your app tools for the draft (the chat id is the one above): `<the script above> ticket-draft <id> <word>`
- `set <field>=<value>...`: a field of the draft, many in one call (one Changed line in the chat). Fields: type (Task,
  Story, Bug, a subtask's type), project, parent, summary, assignee, sprint, labels (comma list), priority, like (the
  ticket whose fields Create copies), looks-like (a ticket that may be the same), any `customfield_<n>`, `link=<kind> <KEY>`
  (for example `link=is blocked by SHOP-12`), `unlink=<KEY>`. A value Jira knows by an id is `<id> (<words>)`, for
  example `"sprint=1234 (Sprint 42)"`; `assignee=me` is your user.
  Links: every ticket the body names under Dependencies, other than the parent, is one `link=`, said the same in both.
  By meaning: must finish first → "is blocked by"; this one must finish first → "blocks"; same area, no order → "relates
  to"; a looks-like ticket your user creates anyway → "relates to", unless they pick another. The parent of a subtask is
  `parent`, never a link. The words must be a link type of the site: `set` refuses others and names the site's; ask your
  user which one, never guess.
- `body "<markdown>"`: the draft's body, the whole markdown in one quoted argument on ONE line, with each line break
  written as `\\n` (a real newline before a `#` heading is refused), one plain command, nothing piped or substituted
  (a first line `# <title>` becomes the summary while it has none).
- `edit <KEY>`: change the ticket <KEY> instead of creating one: reads it, so the preview shows its before and after.
- `needs`: the fields Jira requires on the create screen that nothing fills yet, with their allowed values. Ask your
  user for each one in the chat as a numbered question; never guess.
- `show`: the draft card, after the draft is complete. Run it last.
A change that makes Jira need more (a Story needs its user story) is done or asked in the same answer.

{defaults}{about}

Before you draft, read: what your user pasted; the open tickets of their board and the story named (Jira, read-only);
their open PRs and the team's in the configured repos; the code they touch at main; the reference repos at their latest
main. You have no Grep or Glob tool and no other command: you read only with these, the same script, read-only
- `board open`: the open tickets of the board (key, summary, state, assignee); `board "<words>"`: tickets with those
  words, done ones too: search for a duplicate before you draft.
- `prs all` or `prs <repo>`: the open PRs; `pr-checks <repo> <number>`: that PR and the checks failing on it.
- `code <repo> "<pattern>" [-- <path>...]`: a search in the repo's code at main; `code <repo> show <path>`: one file there.
- `refs grep "<pattern>" [<repo>]`, `refs show <repo> <path>`, `refs ls <repo> [<dir>]`: the reference repos at their latest
  main (`refs sync` fetches them first).
Jira site: {site}; team: {team}; repos: {repos}; reference repos: {references}.
Answer in this order: what you read (with `--source` links), possible duplicates first (then `set looks-like=<KEY>`),
numbered questions for what you are unsure of, then the draft with `body` and `set`, and `show` last."""
DEFAULTS = """Defaults for the New ticket button: a Task, assignee and sprint empty (planning's choices), the project and the epic
from the story named, team, work-stream and labels copied from the newest ticket of that epic (`like`)."""
NEEDED = """{key}'s session says a ticket is needed.
What: {what}
Why: {why}
Story: {story}
Its notes: {notes}
The draft is already a subtask of {story}, assigned to your user; any of it changes on your user's word (`set`).
{how}"""
HOW = {"open": "Draft it now, then show.",
       "chat": "Talk first: say what you understood and ask; draft only when your user says so."}


def defaults(config: Mapping[str, Any], args: Mapping[str, Any]) -> str:
    """The paragraph on what the draft starts as: a ticket's ask, when the chat was opened for one, else the button's."""
    found = needed.get(config["state_dir"], str(args.get("needed") or ""))
    if not found:
        return DEFAULTS
    return NEEDED.format(key=found["key"], what=found["what"], why=found["why"], story=found["story"],
                         notes=found["notes"] or "none", how=HOW.get(found["how"], HOW["chat"]))


def context(config: Mapping[str, Any], args: Mapping[str, Any]) -> str:
    about = args.get("about")
    return CONTEXT.format(defaults=defaults(config, args), about=f"\nWhat it is about: {about}" if about else "",
                          site=config.get("jira_site") or "none", team=config.get("jira_team") or "none",
                          repos=", ".join(str(one.get("repo") or one.get("name")) for one in config.get("repos") or []) or "none",
                          references=", ".join(map(str, config.get("reference_repos") or [])) or "none")


def undo(config: Mapping[str, Any], record: Mapping[str, Any], token: str) -> Optional[str]:
    return draft.undo(config["state_dir"], record["id"], token)


SPEC = chat.Spec(name=NAME, skill="write-ticket", kind="planning", tools=(), ctl_words=(WORD, *chatreads.WORDS),
                 view="ticket-draft", buttons={"draft": ("Create in Jira…",)}, context=context, first=FIRST, undo=undo, clean=clean.clean,
                 keeps_thread=False)
