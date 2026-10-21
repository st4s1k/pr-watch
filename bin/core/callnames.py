"""What a gh call is called on the check's Read GitHub panel: "PR list", "main branch CI", "reviews"."""
import re

REPO = r"repos/[^/\s]+/[^/\s?]+"
NAMES = ((r"api graphql\b", "GraphQL"),
         (r"pr list\b", "PR list"),
         (rf"api {REPO}/commits/\S+/check-runs", "main branch CI"),
         (rf"api {REPO}/branches/", "main branch"),
         (rf"api {REPO}/compare/", "compare"),
         (r"api users/", "authors' names"),
         (rf"api {REPO}/pulls/\d+/reviews", "reviews"),
         (rf"api {REPO}/issues/\d+/comments", "comments"),
         (rf"api {REPO}(?:\s|\?|$)", "repo"),
         (r"pr view\b", "PR"))                          # first match wins


def of(args):
    """The name of the call `gh <args>`; one the table does not know is its first two words, with no query and a PR's
    number as N: "api repos/o/n/pulls/N/comments"."""
    text = " ".join(str(arg) for arg in args)
    return next((name for pattern, name in NAMES if re.match(pattern, text)),
                re.sub(r"/\d+", "/N", " ".join(text.split()[:2]).split("?")[0]))
