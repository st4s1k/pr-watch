"""Which of a check's lines is news (bin/pr-watchd.py's watch step): a line not reported before. A resolved-comments
line is news only when someone new resolved: one more comment resolved by the same people is not, as a second reply
from the same person is not."""
import re

RESOLVED = re.compile(r"(PR \d+) \(\d+ lines\): ([^\s,]+(?:, [^\s,]+)*) resolved "
                      r"(?:your comment on |\d+ of your comments$)")


def news(line):
    """What makes a line news: the line itself; for resolved comments, the PR and who resolved them
    ("lena resolved 2 of your comments" after "lena resolved your comment on a.py" is not news)."""
    found = RESOLVED.match(line)
    return f"{found.group(1)} resolved by {found.group(2)}" if found else line
