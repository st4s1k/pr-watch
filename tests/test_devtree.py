"""The dev tools (dev/: the queue runner, the dev board, specs, Claude's memory notes) and the plugins kept beside the
app (plugins/: the ticket board) live in the repo, never in the app (the maintainer, 2026-10-13: "I want to be able to
continue development from any github host or machine, so pr-watch-tools has to become part of the repo"): the desktop
app's copy of the runtime files (bin/build-app.sh) names neither, and install.sh, the release and the update read
neither. One exception: the ticket board's plugin itself, which the app ships so Setup › Extras can install it
(DECISIONS, "Two optional extras", 2026-10-22). Reads files only, nothing runs. Seconds."""
import os
import re
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUTSIDE = ("dev", "plugins")
SHIPPED_PLUGIN = "plugins/ticketboard/ticketboard"   # the Extras install it from the app
NOTES_ONLY = "^(DECISIONS\\.md|WORK\\.md|dev/)"   # the release's filter: main moved by notes alone, it reads nothing from dev/


def read(*parts):
    with open(os.path.join(REPO, *parts)) as source:
        return source.read()


def shipped():
    """The folders and files bin/build-app.sh copies into the app: its `git ls-files ... -- <these>` list."""
    found = re.search(r"git ls-files -z --cached --others --exclude-standard -- (.*?)\)", read("bin", "build-app.sh"), re.S)
    return found.group(1).replace("\\\n", " ").split() if found else []


class DevTree(unittest.TestCase):

    def test_the_app_ships_its_own_folders_and_never_dev_or_plugins(self):
        listed = shipped()
        self.assertIn("dashboard", listed)
        self.assertIn("skills-prw", listed)
        self.assertNotIn("bin", listed, "since the switch the app carries only what prw reads: no script of the old app")
        self.assertEqual([name for name in listed if name.split("/")[0] in OUTSIDE and name != SHIPPED_PLUGIN], [])

    def test_install_the_release_and_the_update_name_neither_folder(self):
        for script in (("install.sh",), ("bin", "release.sh"), ("bin", "update.py"), ("bin", "build-app.sh")):
            text = read(*script).replace(SHIPPED_PLUGIN, "").replace(NOTES_ONLY, "")
            for folder in OUTSIDE:
                named = re.search(rf"(?<![\w.-]){folder}/(?!(null|stderr|stdout|tty|zero|u?random)\b)", text)   # /dev/null: none
                self.assertIsNone(named, f"{'/'.join(script)} names {folder}/")


if __name__ == "__main__":
    unittest.main()
