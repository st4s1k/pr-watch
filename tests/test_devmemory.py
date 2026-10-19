"""dev/memory/: Claude's memory notes for this project, kept in the repo (the maintainer, 2026-10-13: "In the repo").
Claude Code reads and writes them through a link from its own project folder, so a note it just wrote is on disk before
anyone commits it. Each file there, tracked or not, passes the check of tests/strings.sh ("no personal or company strings
in tracked files"), its pattern read from strings.sh itself so the two never differ; and each [[link]] in a note, and each
line of the MEMORY.md index, names a note that is there. Reads files only, nothing runs. Seconds."""
import os
import re
import shutil
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def company_words(repo):
    """The pattern of tests/strings.sh's company-word check, as it is written there; None when strings.sh has none."""
    with open(os.path.join(repo, "tests", "strings.sh")) as source:
        found = (re.search(r'git grep .* -i -E "([^"]+)"', line) for line in source)
        return next((m.group(1) for m in found if m), None)


def notes(repo):
    """{name: text} of every file under dev/memory/, tracked or not."""
    folder = os.path.join(repo, "dev", "memory")
    found = {}
    for top, _, names in os.walk(folder):
        for name in names:
            path = os.path.join(top, name)
            with open(path, encoding="utf-8", errors="replace") as source:
                found[os.path.relpath(path, folder)] = source.read()
    return found


def words_left(repo):
    """["<note>:<line>: <text>"] for each line the company-word check finds."""
    pattern = re.compile(company_words(repo), re.I)
    return [f"{name}:{number}: {line.strip()[:100]}" for name, text in sorted(notes(repo).items())
            for number, line in enumerate(text.split("\n"), 1) if pattern.search(line)]


def links_to_nothing(repo):
    """["<note>: <link>"] for each [[link]] and each MEMORY.md line's (<note>.md) that names no note there."""
    found = notes(repo)
    there = {name[:-3] for name in found if name.endswith(".md")}
    broken = [f"{name}: [[{link}]]" for name, text in sorted(found.items())
              for link in re.findall(r"\[\[([^\]|#]+)", text) if link.strip() not in there]
    broken += [f"MEMORY.md: ({file})" for file in re.findall(r"\]\(([^)]+\.md)\)", found.get("MEMORY.md", ""))
               if file[:-3] not in there]
    return broken


class DevMemory(unittest.TestCase):

    def setUp(self):
        if not os.path.isdir(os.path.join(REPO, "dev", "memory")):
            self.skipTest("no dev/memory/ in this copy")

    def test_no_note_holds_a_company_or_personal_word(self):
        self.assertIsNotNone(company_words(REPO), "tests/strings.sh has no company-word check to read")
        self.assertEqual(words_left(REPO), [], "write the note with the neutral names (acme, api, API-123)")

    def test_every_link_and_index_line_names_a_note_that_is_there(self):
        self.assertEqual(links_to_nothing(REPO), [])


class Planted(unittest.TestCase):
    """The checks above find what they look for: a copy with a note of each kind planted in it."""

    def setUp(self):
        self.root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.root)
        os.makedirs(os.path.join(self.root, "tests"))
        shutil.copy(os.path.join(REPO, "tests", "strings.sh"), os.path.join(self.root, "tests", "strings.sh"))
        self.memory = os.path.join(self.root, "dev", "memory")
        os.makedirs(self.memory)
        self.write("MEMORY.md", "- [Queue order](queue-order.md): size first\n")
        self.write("queue-order.md", "---\nname: queue-order\n---\nSize first. Related: [[queue-order]].\n")

    def write(self, name, text):
        with open(os.path.join(self.memory, name), "w") as out:
            out.write(text)

    def test_a_clean_copy_passes(self):
        self.assertEqual((words_left(self.root), links_to_nothing(self.root)), ([], []))

    def test_a_note_not_committed_with_a_company_word_is_named(self):
        self.write("new-note.md", "Agreed with the " + "t" + "heunit team.\n")     # in two parts: no hit in this file
        self.assertEqual([hit.split(":")[0] for hit in words_left(self.root)], ["new-note.md"])

    def test_a_link_and_an_index_line_to_no_note_are_named(self):
        self.write("MEMORY.md", "- [Queue order](queue-order.md)\n- [Gone](gone.md)\n")
        self.write("other.md", "See [[gone-too]].\n")
        self.assertEqual(links_to_nothing(self.root), ["other.md: [[gone-too]]", "MEMORY.md: (gone.md)"])


if __name__ == "__main__":
    unittest.main()
