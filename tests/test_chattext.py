"""The one markdown renderer (dashboard/ui/chat/chattext.js), used by the chat bubbles and the New ticket draft card:
a body shows what bin/newticket/adf.py sends to Jira, with no raw `#`, `*`, backtick or `|` marks left. One test per
kind (heading, single stars, code, list, table); each compares the blocks of the HTML with the blocks of the ADF for the same
body. Runs the file in node, no browser; skipped without node."""
import json
import os
import re
import shutil
import subprocess
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from newticket import adf  # noqa: E402

COMMON = os.path.join(REPO, "dashboard", "common.js")
CHATTEXT = os.path.join(REPO, "dashboard", "ui", "chat", "chattext.js")
DRIVER = """const fs = require('fs'); const vm = require('vm');
const ctx = vm.createContext({});
vm.runInContext(fs.readFileSync(process.argv[1], 'utf8') + ';\\n' + fs.readFileSync(process.argv[2], 'utf8') + ';\\nthis.chatText = chatText;', ctx);
process.stdout.write(ctx.chatText.html(JSON.parse(fs.readFileSync(0, 'utf8'))));"""
BLOCK_TAGS = {"heading": "h", "paragraph": "p", "bulletList": "ul", "orderedList": "ol", "table": "table", "codeBlock": "pre"}


def render(body):
    done = subprocess.run(["node", "-e", DRIVER, COMMON, CHATTEXT], input=json.dumps(body), capture_output=True, text=True)
    assert done.returncode == 0, done.stderr
    return done.stdout


def top_tags(html):
    """The tags of the top-level blocks of a rendered body, in order (headings as h + level)."""
    tags, depth = [], 0
    for closing, tag in re.findall(r"<(/?)(h[1-6]|p|ul|ol|table|pre|blockquote|li|tr|td|th|strong|code|a|br)\b[^>]*>", html):
        if tag in ("li", "tr", "td", "th", "strong", "em", "code", "a", "br") and tag != "pre":
            continue
        if closing:
            depth -= 1
        else:
            if depth == 0:
                tags.append(tag)
            depth += 1
    return tags


def sent(body):
    """What adf.py sends for the body: the block kinds, headings with their level."""
    return [BLOCK_TAGS[block["type"]] if block["type"] != "heading" else f"h{block['attrs']['level']}"
            for block in adf.markdown_to_adf(body)["content"]]


BODY = """## Context

A voided order keeps its payment check open, so *finance* sees **two** charges for `ORD-1`.

## Acceptance criteria

1. **Void a paid order**
2. **Void a free order**

- first thing
- second thing

| Case | Result |
|---|---|
| paid | refund |
| free | none |

```json
{"voided": true}
```
"""


@unittest.skipUnless(shutil.which("node"), "node is not installed")
class ChatText(unittest.TestCase):
    def test_the_blocks_are_those_adf_sends(self):
        self.assertEqual(top_tags(render(BODY)), sent(BODY))

    def test_a_heading_has_no_hash_marks(self):
        html = render("## Context\n\ntext")
        self.assertIn("<h2>Context</h2>", html)
        self.assertNotIn("#", html)

    def test_single_stars_show_as_jira_shows_them_bold_with_no_stars(self):
        html = render("a *finance* team and **bold**")
        self.assertEqual(html.count("<strong>"), 2)
        self.assertNotIn("*", html)
        marks = adf.markdown_to_adf("a *finance* team")["content"][0]["content"][1]["marks"]
        self.assertEqual(marks, [{"type": "strong"}])

    def test_code_inline_and_fenced_have_no_backticks(self):
        html = render("use `ORD-1`\n\n```json\n{\"a\": 1}\n```")
        self.assertIn("<code>ORD-1</code>", html)
        self.assertIn("<pre>", html)
        self.assertIn("{&quot;a&quot;: 1}", html)
        self.assertNotIn("`", html)

    def test_a_list_has_no_dashes_or_numbers_in_its_text(self):
        html = render("1. one\n2. two\n\n- red\n- blue")
        self.assertEqual(top_tags(html), ["ol", "ul"])
        self.assertEqual(re.findall(r"<li>(.*?)</li>", html), ["one", "two", "red", "blue"])

    def test_a_table_is_a_table_without_pipes_or_the_dash_line(self):
        html = render("| Case | Result |\n|---|---|\n| paid | refund |")
        self.assertEqual(re.findall(r"<th>(.*?)</th>", html), ["Case", "Result"])
        self.assertEqual(re.findall(r"<td>(.*?)</td>", html), ["paid", "refund"])
        self.assertNotIn("|", html)
        self.assertNotIn("---", html)

    def test_nothing_a_body_wrote_runs(self):
        self.assertNotIn("<script", render("## <script>x</script>\n\n| <img onerror=1> |\n|---|"))
