"""A Bash command read as the shell reads it, enough for the guard: its simple commands in order, each with its words,
the targets of its redirects, and the NAME=value words in front. Quotes, escapes and comments as Bash has them; a
heredoc's text is data and skipped, but for an unquoted one's $(…) and `…`, which Bash runs. The commands inside
$(…), `…`, <(…) and >(…) are commands too, put before the one they sit in (they run first), and the word they sit in
keeps a `$` (paths.py cannot resolve it; mktemp's is the temp folder). Nothing runs: variables stay as written. Text
the shell could not read either (a quote left open) raises ValueError."""
from __future__ import annotations

import re
import sys
from typing import List, NamedTuple, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

SEPARATORS = ("&&", "||", ";;", "|&", ";", "|", "&", "(", ")")   # longest first; a newline is one too
REDIRECT = re.compile(r"&>>|&>|>>|>\||>&|<<<|<<-|<<|<&|<>|>|<")  # longest first
HEREDOC = ("<<", "<<-")
HEREDOC_WORD = re.compile(r"<<-?[ \t]*(['\"]?)([^\s'\"<>;|&()]+)\1")   # its delimiter, inside a $(…)
ASSIGN = re.compile(r"[A-Za-z_][A-Za-z0-9_]*=")
DEEPEST = 50                                           # $(…) inside $(…): past that, refused
KEYWORDS = {"if", "then", "else", "elif", "fi", "do", "done", "while", "until", "!", "{", "}", "esac"}


class Command(NamedTuple):
    """One simple command: its words (keywords and NAME=value words in front taken off), those NAME=value words, and
    each redirect as (operator, target)."""
    words: List[str]
    assigns: List[Tuple[str, str]]
    redirects: List[Tuple[str, str]]


def commands(text: str, depth: int = 0) -> List[Command]:
    """The simple commands of `text`, in the order they run; `depth`: how deep in $(…) it is."""
    if depth > DEEPEST:
        raise ValueError(f"$(…) inside more than {DEEPEST} others")
    found: List[Command] = []
    words: List[str] = []
    redirects: List[Tuple[str, str]] = []
    target = None
    for kind, value in _tokens(text):
        if kind == "inner":
            found.extend(commands(value, depth + 1))
        elif kind == "redirect":
            target = value
        elif kind == "word" and target is not None:
            redirects.append((target, value))
            target = None
        elif kind == "word":
            words.append(value)
        else:                                             # a separator ends the command
            found.extend(_command(words, redirects))
            words, redirects, target = [], [], None
    found.extend(_command(words, redirects))
    return found


def _command(words, redirects):
    while words and words[0] in KEYWORDS:
        words = words[1:]
    assigns = []
    while words and ASSIGN.match(words[0]):
        name, value = words[0].split("=", 1)
        assigns.append((name, value))
        words = words[1:]
    return [Command(words, assigns, redirects)] if words or assigns or redirects else []


def _tokens(text):
    """(kind, value) pairs: "word", "separator", "redirect" (its operator; the next word is its target) and "inner"
    (the text of a $(…) or `…`, read again as commands)."""
    out, word, quoted, i, heredocs, delimiter_next = [], [], False, 0, [], False

    def end():
        nonlocal word, quoted, delimiter_next
        if word or quoted:
            value = "".join(word)
            out.append(("word", value))
            if delimiter_next:
                heredocs.append((value, quoted))
                delimiter_next = False
        word, quoted = [], False

    while i < len(text):
        c, two = text[i], text[i:i + 2]
        if c == "\\":
            if text[i + 1:i + 2] != "\n":                  # a line continuation is nothing
                word.append(text[i + 1:i + 2])
                quoted = True                             # <<\EOF is a quoted delimiter
            i += 2
        elif c == "'":
            close = _single(text, i)
            word.append(text[i + 1:close])
            quoted, i = True, close + 1
        elif c == '"':
            i = _double(text, i + 1, word, out)
            quoted = True
        elif two in ("$(", "<(", ">(") or c == "`":
            i = _substitution(text, i, word, out)
        elif two == "${":
            close = text.find("}", i)
            if close < 0:
                raise ValueError("a ${ is left open")
            word.append(text[i:close + 1])
            i = close + 1
        elif c == "#" and not word and not quoted:
            while i < len(text) and text[i] != "\n":
                i += 1
        elif c in " \t\r":
            end()
            i += 1
        elif c == "\n":
            end()
            out.append(("separator", "\n"))
            i, bodies = _after_heredocs(text, i + 1, heredocs)
            out.extend(("inner", inner) for body in bodies for inner in _inners(body))
            heredocs = []
        elif c in "<>" or two == "&>":
            if word and not quoted and "".join(word).isdigit():
                word = []                                 # 2>…: the number names the stream, it is no word
            end()
            found = REDIRECT.match(text, i)
            operator = found.group(0) if found else c
            out.append(("redirect", operator))
            delimiter_next = operator in HEREDOC
            i += len(operator)
        else:
            separator = next((one for one in SEPARATORS if text.startswith(one, i)), None)
            if separator:
                end()
                out.append(("separator", separator))
                i += len(separator)
            else:
                word.append(c)
                i += 1
    end()
    return out


def _single(text, i):
    """Where the '…' opened at `i` closes."""
    close = text.find("'", i + 1)
    if close < 0:
        raise ValueError("a ' is left open")
    return close


def _double(text, i, word, out):
    """Reads a "…" from `i` (after its quote) into `word`; returns where it ends."""
    while i < len(text):
        c = text[i]
        if c == '"':
            return i + 1
        if c == "\\" and text[i + 1:i + 2] in ('"', "\\", "$", "`", "\n"):
            word.append(text[i + 1] if text[i + 1] != "\n" else "")
            i += 2
        elif text.startswith("$(", i) or c == "`":
            i = _substitution(text, i, word, out)
        else:
            word.append(c)
            i += 1
    raise ValueError('a " is left open')


def _substitution(text, i, word, out):
    """The $(…), <(…), >(…) or `…` at `i`: its text goes out as an inner command, its word gets what it stands for;
    returns where it ends."""
    tick = text[i] == "`"
    close = _backtick(text, i + 1) if tick else _closing(text, i + 1)
    inner = text[i + 1:close] if tick else text[i + 2:close]
    out.append(("inner", inner))
    word.append(_stands_for(inner))
    return close + 1


def _stands_for(inner):
    """What a $(…) leaves in its word: mktemp's file is in the temp folder; any other output is not known."""
    return "${TMPDIR}/" if inner.split()[:1] == ["mktemp"] else "$"


def _inners(body):
    """The $(…) and `…` of an unquoted heredoc's text: Bash runs them."""
    found, i = [], 0
    while i < len(body):
        if body[i] == "\\":
            i += 2
        elif body.startswith("$(", i) or body[i] == "`":
            i = _substitution(body, i, [], found)
        else:
            i += 1
    return [inner for _, inner in found]


def _closing(text, i):
    """Where the ( at `i` closes, past quotes, heredocs (gh pr create --body "$(cat <<'EOF' …) and inner ones."""
    depth, heredocs = 0, []
    while i < len(text):
        c = text[i]
        if c == "\\":
            i += 2
            continue
        marker = HEREDOC_WORD.match(text, i) if c == "<" else None
        if marker:
            heredocs.append((marker.group(2), True))
            i = marker.end()
            continue
        if c == "\n" and heredocs:
            i, heredocs = _after_heredocs(text, i + 1, heredocs)[0], []
            continue
        if c == "'":
            i = _single(text, i)
        elif c == '"':
            i = _double(text, i + 1, [], []) - 1
        elif c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise ValueError("a ( is left open")


def _backtick(text, i):
    while i < len(text):
        if text[i] == "\\":
            i += 2
            continue
        if text[i] == "`":
            return i
        i += 1
    raise ValueError("a ` is left open")


def _after_heredocs(text, i, heredocs):
    """Past each heredoc's lines (from the line after its command to its delimiter's line), in order: (where they
    end, the text of each whose delimiter was not quoted: Bash runs its $(…) and `…`)."""
    bodies = []
    for delimiter, quoted in heredocs:
        lines = []
        while i < len(text):
            end = text.find("\n", i)
            line, i = (text[i:], len(text)) if end < 0 else (text[i:end], end + 1)
            if line.strip() == delimiter:
                break
            lines.append(line)
        if not quoted:
            bodies.append("\n".join(lines))
    return i, bodies
