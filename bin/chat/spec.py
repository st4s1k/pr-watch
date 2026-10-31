"""A chat's spec: what one use of the chat part gives, in code, never a setting. The part does the rest (the thread, the
session, the box). The session shows messages only through the tools of its spec: the four every chat has, then the
use's own kinds."""
import sys
from dataclasses import dataclass, field
from typing import Any, Callable, Dict, List, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

BASE_TOOLS = ("say", "ask", "changed", "working")
# what the session is told of each tool; a use's own kinds are told by its context
TOOL_WORDS = {
    "say": 'a message: **bold**, lists, `code`, links; `--source "<label>=<link>"` names where you read it',
    "ask": "one question your user answers by typing; then wait, it has no answer buttons",
    "changed": 'a change you made: the text names it, `--old "<before>" --new "<after>"`; `--undo <token>` only where '
               "the change can be undone",
    "working": "what you do now, one short line; the newest replaces the one before",
}
CTL_WORD = "chat"                                      # pr-watch-ctl.sh's word every chat's session may run


def no_context(config: Mapping[str, Any], args: Mapping[str, Any]) -> str:
    return ""


def no_undo(config: Mapping[str, Any], chat: Mapping[str, Any], token: str) -> Optional[str]:
    return None


def keep_all(text: str) -> Tuple[str, List[str]]:
    return text, []


@dataclass(frozen=True)
class Borrow:
    """A use whose chat has no session of its own: it borrows one that runs anyway (a ticket's), never starts or ends it.
    session(config, args) -> {session, tmux, name, where, model, effort} of the one to borrow, None when none runs.
    told(config, chat, text, ctl) -> the message that session gets for your text. deliver(config, chat, text) -> (sent, why)
    when the use sends the text itself, None to let `told` go through the messenger. waiting(config, args) -> True while
    the session is about to be there (a move's): the chat holds with no line, not the one for no session."""
    session: Callable[[Mapping[str, Any], Mapping[str, Any]], Optional[Mapping[str, Any]]]
    told: Callable[[Mapping[str, Any], Mapping[str, Any], str, str], str]
    deliver: Callable[[Mapping[str, Any], Mapping[str, Any], str], Optional[Tuple[bool, str]]]
    waiting: Optional[Callable[[Mapping[str, Any], Mapping[str, Any]], bool]] = None


@dataclass(frozen=True)
class Spec:
    """name: what the use is called (the chat's title, its window's name). skill: the skill its session follows.
    kind: its row of Settings › Reviews › Model (bin/reviews/models.py), which also names its usage hold. context(config,
    args) -> the text its session starts with. tools: its own message kinds, after BASE_TOOLS. ctl_words: its own
    words of pr-watch-ctl.sh, after "chat". view: the name of the page's slot above the box ("" for none). buttons:
    {kind: [labels]} of its cards, drawn only while the card waits: no message of yours and none of the kinds in settles
    comes after it. first: its first message to the session. undo(config, chat, token) -> what it
    undid, or None when it cannot. clean(text) -> (the text its session may read, what it cut: short phrases, [] for
    nothing); every text of yours goes through it before the thread or the session has it. borrow: a Borrow, for a use
    that talks to a session that is not the chat's own (the chat never starts, stops or ends it). keeps_thread: the
    chat stays when its session ends (stopped, idle, window gone) and the next message starts it again; False: the
    chat ends."""
    name: str
    skill: str = ""
    kind: str = "planning"
    context: Callable[[Mapping[str, Any], Mapping[str, Any]], str] = no_context
    tools: Tuple[str, ...] = ()
    ctl_words: Tuple[str, ...] = ()
    view: str = ""
    buttons: Mapping[str, Tuple[str, ...]] = field(default_factory=dict)
    settles: Tuple[str, ...] = ()
    first: str = ""
    undo: Callable[[Mapping[str, Any], Mapping[str, Any], str], Optional[str]] = no_undo
    clean: Callable[[str], Tuple[str, List[str]]] = keep_all
    borrow: Optional[Borrow] = None
    keeps_thread: bool = True


SPECS: Dict[str, Spec] = {}


def add_spec(spec: Spec) -> Spec:
    """A use's spec, kept by its name (it replaces one of the same name)."""
    SPECS[spec.name] = spec
    return spec


def spec_of(name: str) -> Spec:
    """The spec called `name`. Raises KeyError for a name no use gave."""
    return SPECS[name]


def tools_of(spec: Spec) -> Tuple[str, ...]:
    """The kinds its session may show: BASE_TOOLS and the spec's own."""
    return BASE_TOOLS + tuple(spec.tools)


def ctl_words_of(spec: Spec) -> Tuple[str, ...]:
    """The words of pr-watch-ctl.sh its session may run."""
    return (CTL_WORD,) + tuple(spec.ctl_words)
