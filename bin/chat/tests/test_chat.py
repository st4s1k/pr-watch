"""The chat feature on the test kit (tests/kit.py), with a made-up spec and a fake Acts: what a spec alone gives a use
(the session, its tools, the thread, the idle end), and what two specs never share. Seconds: no tmux, no Claude Code."""
import base64
import io
import os
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from chat import api, spec as specs, thread  # noqa: E402
from kit import Kit  # noqa: E402

ECHO = specs.Spec(name="echo", skill="writing-std", kind="planning", tools=("note",), buttons={"note": ["Keep it"]},
                  context=lambda config, args: f"You echo {args.get('what', 'things')}.", first="Say hello.",
                  undo=lambda config, chat, token: f"put back {token}" if token == "t1" else None)
OTHER = specs.Spec(name="other", skill="writing-std", kind="planning", tools=("card",), ctl_words=("other-word",),
                   first="Ask what they want.")

ONCE = specs.Spec(name="once", skill="writing-std", kind="planning", keeps_thread=False)
CUTTER = specs.Spec(name="cutter", clean=lambda text: (text.replace("TOKEN-1", "[cut]"), ["one line that looked like a token"]
                                                       if "TOKEN-1" in text else []))


class Acts:
    """The real Acts' stand-in: what it was asked, in order."""

    def __init__(self):
        self.launched, self.told, self.closed, self.gone, self.sends = [], [], [], "", True
        self.refuse_resume = False

    def ctl(self):
        return "/pr-watch/bin/pr-watch-ctl.sh"

    def launch(self, config, chat, prompt, tools, resume=""):
        self.launched.append({"chat": chat["id"], "prompt": prompt, "tools": tools, "resume": resume})
        if resume and self.refuse_resume:
            raise api.Refused("Claude no longer has it")
        return {"session": resume or f"s{len(self.launched)}", "tmux": f"pr-watch+chat-{chat['id']}", "model": "m", "effort": "e"}

    def tell(self, config, chat, text):
        self.told.append((chat["id"], text))
        return (True, "") if self.sends else (False, "its window is gone")

    def ended(self, config, chat):
        return self.gone

    def close(self, config, chat, why):
        self.closed.append((chat["id"], why))

    def live(self, state_dir, chat):
        return "reading the ticket"


class Chat(unittest.TestCase):

    def setUp(self):
        for one in (ECHO, OTHER, CUTTER, ONCE):
            api.add_spec(one)
        self.addCleanup(lambda: [specs.SPECS.pop(name, None) for name in ("echo", "other", "cutter", "once")])

    def kit(self):
        self.acts = Acts()
        kit = Kit()
        api.register(kit, self.acts)
        self.addCleanup(kit.close)
        return kit

    def open(self, kit, name="echo", **args):
        return api.open_chat(kit, kit.config(), name, args, self.acts)

    def ctl(self, kit, *argv):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = api.run_ctl(kit, list(argv), {})
        return code, out.getvalue(), err.getvalue()

    def thread(self, kit, chat, kind=None):
        return [one for one in thread.read(kit.state_dir, chat["id"]) if kind in (None, one["kind"])]

    def test_made_up_spec_gets_session_box_and_changed_line(self):
        kit = self.kit()
        chat = self.open(kit, what="a ticket")
        [launch] = self.acts.launched
        for word in ("say", "ask", "changed", "working", "note", "You echo a ticket.", "Say hello."):
            self.assertIn(word, launch["prompt"])
        self.assertEqual(launch["tools"], ("say", "ask", "changed", "working", "note"))
        self.assertIn(f"{chat['id']}", launch["prompt"])
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["state"], "started")
        code, out, _ = self.ctl(kit, chat["id"], "changed", "Estimate", "--old", "10", "--new", "20",
                                "--undo", "t1")
        self.assertEqual(code, 0)
        [line] = self.thread(kit, chat, "changed")
        self.assertEqual((line["who"], line["text"], line["fields"]["old"], line["fields"]["new"],
                          line["fields"]["undo"]), ("session", "Estimate", "10", "20", "t1"))
        self.assertIn("changed", out)

    def test_tool_not_in_spec_refused(self):
        kit = self.kit()
        chat = self.open(kit, "other")
        code, _, err = self.ctl(kit, chat["id"], "note", "hello")
        self.assertEqual(code, 2)
        self.assertIn("note is not a tool of this chat", err)
        self.assertEqual(self.thread(kit, chat), [])

    def test_two_specs_never_see_each_others_tools(self):
        kit = self.kit()
        first, second = self.open(kit, "echo"), self.open(kit, "other")
        prompts = {one["chat"]: one["prompt"] for one in self.acts.launched}
        self.assertIn("note", prompts[first["id"]])
        self.assertNotIn("card", prompts[first["id"]])
        self.assertIn("card", prompts[second["id"]])
        self.assertNotIn("note", prompts[second["id"]])
        self.assertEqual(self.ctl(kit, first["id"], "card", "x")[0], 2)
        self.assertEqual(self.ctl(kit, second["id"], "note", "x")[0], 2)
        self.assertEqual(self.ctl(kit, second["id"], "card", "x")[0], 0)
        self.assertEqual(specs.ctl_words_of(ECHO), ("chat",))
        self.assertEqual(specs.ctl_words_of(OTHER), ("chat", "other-word"))

    def test_thread_survives_restart(self):
        kit = self.kit()
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "say", "Hello **there**")
        api.send(kit, kit.config(), chat["id"], self.acts, text="Hi")
        again = Kit(config={"state_dir": kit.state_dir})
        self.addCleanup(again.close)
        self.assertEqual([(one["who"], one["text"]) for one in thread.read(kit.state_dir, chat["id"])],
                         [("session", "Hello **there**"), ("you", "Hi")])
        self.assertEqual(thread.get(again.config()["state_dir"], chat["id"])["spec"], "echo")
        self.assertEqual([one["n"] for one in thread.read(kit.state_dir, chat["id"], since=1)], [2])

    def test_idle_30_min_ends_session(self):
        kit = self.kit()
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "say", "Hello")
        kit.clock.move(minutes=29)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(self.acts.closed, [])
        kit.clock.move(minutes=2)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(len(self.acts.closed), 1)
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["state"], "held")
        self.assertEqual(len(self.thread(kit, chat, "say")), 1, "the thread stays")

    def test_a_message_either_side_keeps_it_awake(self):
        kit = self.kit()
        chat = self.open(kit)
        kit.clock.move(minutes=25)
        api.send(kit, kit.config(), chat["id"], self.acts, text="still here")
        kit.clock.move(minutes=25)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(self.acts.closed, [])

    def test_window_that_ended_ends_the_chat(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.gone = "exited with status 1"
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["state"], "held")

    def test_usage_hold_waits(self):
        kit = self.kit()
        kit.on("pass.start", lambda config, kind, now: {"limit": "week budget", "until": "2026-10-06T21:30:00Z"})
        chat = self.open(kit)
        self.assertEqual(self.acts.launched, [])
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["state"], "held")
        [line] = self.thread(kit, chat)
        self.assertEqual((line["who"], line["kind"]), ("app", "status"))
        self.assertTrue(line["text"].startswith("Waits: week budget · "), line["text"])
        api.send(kit, kit.config(), chat["id"], self.acts, text="when there is room")
        kit.clock.move(minutes=40)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["state"], "held", "a hold is no idle chat: it waits")
        kit.hooks["pass.start"].clear()
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(len(self.acts.launched), 1, "the room came: the session starts")
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["state"], "started")
        self.assertIn("You: when there is room", self.acts.launched[0]["prompt"], "what you wrote meanwhile is in it")
        self.assertEqual(self.acts.told, [], "and is not sent a second time")
        [mine] = self.thread(kit, chat, "say")
        self.assertTrue(mine["fields"]["sent"])

    def test_send_to_gone_session_not_sent(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.sends = False
        api.send(kit, kit.config(), chat["id"], self.acts, text="are you there?")
        [mine] = self.thread(kit, chat, "say")
        self.assertEqual(mine["fields"]["sent"], False)
        [line] = self.thread(kit, chat, "status")
        self.assertTrue(line["text"].startswith("Not sent"), line["text"])
        self.assertEqual(line["fields"]["action"], "start-and-send")
        self.acts.sends = True
        api.send(kit, kit.config(), chat["id"], self.acts, start=True)
        self.assertEqual(len(self.acts.launched), 1, "its session runs: nothing starts, the unsent one is sent")
        self.assertEqual(self.acts.told[-1], (chat["id"], "are you there?"))

    def test_a_session_that_ended_starts_again_with_the_thread_and_once(self):
        kit = self.kit()
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "say", "The ticket says 90 days.")
        self.acts.gone = "its window is gone"
        api.send(kit, kit.config(), chat["id"], self.acts, text="Which table?")
        record = thread.get(kit.state_dir, chat["id"])
        self.assertEqual((record["state"], record["session"], self.acts.closed), ("held", "", [(chat["id"], "its window ended")]))
        [line] = self.thread(kit, chat, "status")
        self.assertTrue(line["text"].startswith("Not sent"), "the chat stays; the message waits")
        self.acts.gone = ""
        api.send(kit, kit.config(), chat["id"], self.acts, start=True)
        api.send(kit, kit.config(), chat["id"], self.acts, start=True)
        self.assertEqual(len(self.acts.launched), 2, "started again once, a second press finds it running")
        again = self.acts.launched[1]["prompt"]
        self.assertEqual(self.acts.launched[1]["resume"], "s1", "the conversation goes on")
        self.assertIn("Which table?", again)
        self.assertEqual(self.acts.told, [], "the prompt carries it")

    def test_end_chat_session_keeps_the_chat_and_the_next_message_resumes_it(self):
        kit = self.kit()
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "say", "The ticket says 90 days.")
        routes = api.routes(kit, self.acts)
        routes["POST", "/api/chat/close"]({"id": chat["id"]}, kit.state_dir)
        self.assertEqual(self.open(kit)["id"], chat["id"], "the chat button finds the same chat")
        record = thread.get(kit.state_dir, chat["id"])
        self.assertEqual((record["state"], record["hold"], record["last_session"]), ("held", "stopped", "s1"))
        [line] = self.thread(kit, chat, "status")
        self.assertEqual(line["text"], "You ended its session. Your next message starts it again.")
        api.send(kit, kit.config(), chat["id"], self.acts, text="Which table?")
        self.assertEqual([(one["resume"], one["prompt"]) for one in self.acts.launched[1:]], [("s1", "Which table?")])
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["state"], "started")
        [mine] = self.thread(kit, chat, "say")[-1:]
        self.assertEqual(mine["fields"]["sent"], True)

    def test_a_resume_that_fails_starts_a_new_session_with_the_thread_and_says_so(self):
        kit = self.kit()
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "say", "The ticket says 90 days.")
        api.routes(kit, self.acts)["POST", "/api/chat/close"]({"id": chat["id"]}, kit.state_dir)
        self.acts.refuse_resume = True
        api.send(kit, kit.config(), chat["id"], self.acts, text="Which table?")
        self.assertEqual(self.acts.launched[-1]["resume"], "")
        self.assertIn("Session: The ticket says 90 days.", self.acts.launched[-1]["prompt"])
        self.assertIn("Its old session was gone; this one has read the thread.", [one["text"] for one in self.thread(kit, chat, "status")])

    def test_a_chat_that_does_not_keep_its_thread_ends(self):
        kit = self.kit()
        chat = self.open(kit, "once")
        api.routes(kit, self.acts)["POST", "/api/chat/close"]({"id": chat["id"]}, kit.state_dir)
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["state"], "ended")
        self.assertNotEqual(self.open(kit, "once")["id"], chat["id"], "a new chat opens")

    def test_stop_ends_the_session_once_and_the_idle_end_does_not_close_it_again(self):
        kit = self.kit()
        chat = self.open(kit)
        routes = api.routes(kit, self.acts)
        routes["POST", "/api/chat/stop"]({"id": chat["id"]}, kit.state_dir)
        kit.clock.move(minutes=31)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(self.acts.closed, [(chat["id"], "stopped by you")])
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["state"], "held")
        self.assertEqual(len(self.thread(kit, chat, "status")), 1, "the idle sweep adds no second line")

    def test_attachments_are_kept_under_their_own_messages_number(self):
        kit = self.kit()
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "working", "reading")
        self.ctl(kit, chat["id"], "working", "reading more")        # the first working line is gone: numbers are not counts
        added = api.send(kit, kit.config(), chat["id"], self.acts, text="a", texts=[{"name": "n", "text": "t"}])
        [mine] = [one for one in added if one["who"] == "you"]
        self.assertEqual(mine["n"], 3)
        self.assertTrue(mine["fields"]["attachments"][0]["path"].endswith(os.path.join("attach", "3.txt")), mine["fields"])

    def test_open_twice_same_chat(self):
        kit = self.kit()
        first = self.open(kit, what="x")
        again = self.open(kit, what="x")
        other = self.open(kit, what="y")
        self.assertEqual(first["id"], again["id"])
        self.assertNotEqual(first["id"], other["id"])
        self.assertEqual(len(self.acts.launched), 2)

    def test_undo_calls_spec_undo(self):
        kit = self.kit()
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "changed", "Estimate", "--old", "10", "--new", "20", "--undo", "t1")
        self.ctl(kit, chat["id"], "changed", "Title", "--old", "a", "--new", "b", "--undo", "nope")
        done, said = api.undo(kit.config(), chat["id"], 1)
        self.assertEqual((done, said), (True, "put back t1"))
        self.assertTrue(self.thread(kit, chat, "changed")[0]["fields"]["undone"])
        self.assertFalse(api.undo(kit.config(), chat["id"], 2)[0], "the spec said no")
        self.assertFalse(api.undo(kit.config(), chat["id"], 1)[0], "once")

    def test_working_keeps_only_the_newest_line(self):
        kit = self.kit()
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "working", "reading the ticket")
        self.ctl(kit, chat["id"], "say", "found it")
        self.ctl(kit, chat["id"], "working", "writing")
        self.assertEqual([one["text"] for one in self.thread(kit, chat, "working")], ["writing"])
        self.assertEqual([one["n"] for one in self.thread(kit, chat)], [2, 3])

    def test_a_session_posts_only_to_its_own_chat(self):
        kit = self.kit()
        first, second = self.open(kit, "echo"), self.open(kit, "echo", what="other")
        mine = {"CLAUDE_CODE_SESSION_ID": thread.get(kit.state_dir, first["id"])["session"]}
        for chat_id, code in ((first["id"], 0), (second["id"], 2)):
            err = io.StringIO()
            with redirect_stdout(io.StringIO()), redirect_stderr(err):
                self.assertEqual(api.run_ctl(kit, [chat_id, "say", "hi"], mine), code, err.getvalue())
        self.assertEqual(self.thread(kit, second), [])

    def test_a_file_over_the_limit_is_refused(self):
        kit = self.kit()
        chat = self.open(kit)
        path = os.path.join(kit.folder, "big.bin")
        with open(path, "wb") as out:
            out.truncate(thread.MAX_FILE + 1)
        self.assertEqual(self.ctl(kit, chat["id"], "say", "x", "--file", path)[0], 2)
        self.assertEqual(self.thread(kit, chat), [])

    def test_unknown_or_ended_chat_refused(self):
        kit = self.kit()
        chat = self.open(kit, "once")
        self.assertEqual(self.ctl(kit, "nope", "say", "x")[0], 2)
        api.close(kit, kit.config(), chat["id"], self.acts)
        self.assertEqual(self.ctl(kit, chat["id"], "say", "x")[0], 2)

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

    def test_post_adds_a_message_as_the_session_or_the_app(self):
        kit = self.kit()
        chat = self.open(kit)
        api.post(kit, chat["id"], "changed", "Changed: a", undo="1")
        api.post(kit, chat["id"], "status", "Created.", who="app")
        [changed, status] = self.thread(kit, chat)
        self.assertEqual((changed["who"], changed["fields"]["undo"], status["who"]), ("session", "1", "app"))

    def test_the_seen_mark_is_kept_with_the_chat_and_only_rises(self):
        kit = self.kit()
        routes = api.routes(kit, self.acts)
        chat = self.open(kit)
        self.ctl(kit, chat["id"], "say", "a")
        self.ctl(kit, chat["id"], "say", "b")
        seen = lambda n: routes["POST", "/api/chat/seen"]({"id": chat["id"], "n": n}, kit.state_dir)  # noqa: E731
        read = lambda: routes["GET", "/api/chat"]({"id": [chat["id"]]}, kit.state_dir)[1]["seen"]  # noqa: E731
        self.assertEqual(read(), 0)
        self.assertEqual(seen(1), (200, {"ok": True, "seen": 1}))
        self.assertEqual((read(), thread.get(kit.state_dir, chat["id"])["seen"]), (1, 1))
        self.assertEqual(seen(0)[1]["seen"], 1, "it only rises")
        self.assertEqual(seen(99)[1]["seen"], 2, "never past the last message")
        self.assertEqual(seen("x")[0], 400)
        self.assertEqual(routes["POST", "/api/chat/seen"]({"id": "zz", "n": 1}, kit.state_dir)[0], 404)

    def test_routes(self):
        kit = self.kit()
        routes = api.routes(kit, self.acts)
        self.assertEqual(sorted(routes), [("GET", "/api/chat"), ("POST", "/api/chat/close"),
                                          ("POST", "/api/chat/open"), ("POST", "/api/chat/seen"),
                                          ("POST", "/api/chat/send"), ("POST", "/api/chat/stop"),
                                          ("POST", "/api/chat/undo")])
        status, bad = routes["POST", "/api/chat/open"]({"spec": "nothing", "args": {}}, kit.state_dir)
        self.assertEqual((status, bad["ok"]), (400, False))
        status, opened = routes["POST", "/api/chat/open"]({"spec": "echo", "args": {}}, kit.state_dir)
        self.assertEqual(status, 200)
        chat_id = opened["chat"]["id"]
        self.ctl(kit, chat_id, "say", "Hello")
        status, read = routes["GET", "/api/chat"]({"id": [chat_id], "since": ["0"]}, kit.state_dir)
        self.assertEqual((status, read["chat"]["state"], [one["text"] for one in read["messages"]], read["live"]),
                         (200, "started", ["Hello"], "reading the ticket"))
        self.assertEqual(read["chat"]["buttons"], {"note": ["Keep it"]})
        self.assertFalse(read["noAnswer"])
        status, sent = routes["POST", "/api/chat/send"]({"id": chat_id, "text": "Hi"}, kit.state_dir)
        self.assertEqual(status, 200)
        kit.clock.move(minutes=11)
        self.assertTrue(routes["GET", "/api/chat"]({"id": [chat_id]}, kit.state_dir)[1]["noAnswer"], "no answer in 10 min")
        self.ctl(kit, chat_id, "say", "Hello again")
        self.assertFalse(routes["GET", "/api/chat"]({"id": [chat_id]}, kit.state_dir)[1]["noAnswer"])
        self.assertEqual(routes["GET", "/api/chat"]({"id": ["zz"]}, kit.state_dir)[0], 404)


if __name__ == "__main__":
    unittest.main()
