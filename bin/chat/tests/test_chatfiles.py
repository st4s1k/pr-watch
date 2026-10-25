"""What a chat keeps of what you attach (bin/chat/): a file or a text under its message's number, a file over the limit
refused, a spec's clean() cutting a secret from a text or leaving a picture. Seconds: no tmux, no Claude Code."""
import base64
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from chat import api, thread  # noqa: E402
from chat.tests.chatcase import ChatCase  # noqa: E402


class Files(ChatCase):

    def test_attachments_are_kept_under_their_own_messages_number(self):
        kit = self.kit()
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "working", "reading")
        self.ctl(kit, chat["id"], "working", "reading more")        # the first working line is gone: numbers are not counts
        added = api.send(kit, kit.config(), chat["id"], self.acts, text="a", texts=[{"name": "n", "text": "t"}])
        [mine] = [one for one in added if one["who"] == "you"]
        self.assertEqual(mine["n"], 3)
        self.assertTrue(mine["fields"]["attachments"][0]["path"].endswith(os.path.join("attach", "3.txt")), mine["fields"])

    def test_a_file_over_the_limit_is_refused(self):
        kit = self.kit()
        chat = self.open(kit)
        path = os.path.join(kit.folder, "big.bin")
        with open(path, "wb") as out:
            out.truncate(thread.MAX_FILE + 1)
        self.assertEqual(self.ctl(kit, chat["id"], "say", "x", "--file", path)[0], 2)
        self.assertEqual(self.thread(kit, chat), [])

    def test_a_source_and_a_file_are_kept(self):
        kit = self.kit()
        chat = self.open(kit)
        path = os.path.join(kit.folder, "log.txt")
        with open(path, "w") as out:
            out.write("the log")
        self.ctl(kit, chat["id"], "say", "Read it", "--source", "ticket=https://x/1", "--file", path)
        [line] = self.thread(kit, chat, "say")
        self.assertEqual(line["fields"]["sources"], [{"label": "ticket", "link": "https://x/1"}])
        self.assertTrue(os.path.isfile(os.path.join(kit.state_dir, "chats", chat["id"], "attach", "1.txt")))

    def test_your_texts_and_files_are_kept_and_named_to_the_session(self):
        kit = self.kit()
        chat = self.open(kit)
        data = base64.b64encode(b"\x89PNG").decode()
        api.send(kit, kit.config(), chat["id"], self.acts, text="see these",
                 texts=[{"name": "Jira comments", "text": "long text"}], files=[{"name": "shot.png", "b64": data}])
        [mine] = self.thread(kit, chat, "say")
        self.assertEqual([one["name"] for one in mine["fields"]["attachments"]], ["Jira comments", "shot.png"])
        told = self.acts.told[-1][1]
        self.assertIn("see these", told)
        for one in mine["fields"]["attachments"]:
            self.assertIn(one["path"], told)
            self.assertTrue(os.path.isfile(one["path"]))
        with open(mine["fields"]["attachments"][0]["path"]) as kept:
            self.assertEqual(kept.read(), "long text")

    def test_clean_cuts_secret(self):
        kit = self.kit()
        chat = self.open(kit, "cutter")
        api.send(kit, kit.config(), chat["id"], self.acts, text="my key is TOKEN-1", texts=[{"name": "Log", "text": "a TOKEN-1 b"}])
        [mine] = self.thread(kit, chat, "say")
        with open(mine["fields"]["attachments"][0]["path"]) as kept:
            self.assertEqual(kept.read(), "a [cut] b")
        self.assertNotIn("TOKEN-1", mine["text"] + self.acts.told[-1][1])
        self.assertEqual([one["text"] for one in self.thread(kit, chat, "status")],
                         ["Cut from what the session reads: one line that looked like a token"], "said once, not twice")

    def test_clean_cuts_a_secret_in_an_attached_text_file_and_leaves_a_picture(self):
        kit = self.kit()
        chat = self.open(kit, "cutter")
        log = base64.b64encode(b"start\nTOKEN-1\nend").decode()
        picture = base64.b64encode(b"\x89PNG TOKEN-1").decode()
        api.send(kit, kit.config(), chat["id"], self.acts, text="see", files=[{"name": "server.log", "b64": log},
                                                                                {"name": "shot.png", "b64": picture}])
        [mine] = self.thread(kit, chat, "say")
        with open(mine["fields"]["attachments"][0]["path"], "rb") as kept:
            self.assertEqual(kept.read(), b"start\n[cut]\nend")
        with open(mine["fields"]["attachments"][1]["path"], "rb") as kept:
            self.assertEqual(kept.read(), b"\x89PNG TOKEN-1", "binary files are not read as text")
        self.assertEqual(len(self.thread(kit, chat, "status")), 1)


if __name__ == "__main__":
    unittest.main()
