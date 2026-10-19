"""queue-add.py's with_record: an item the errors triage queues (error-<id>) names its error record, so the dev board's
Errors card follows it by the record when it ships under another title or is dropped (the maintainer, 2026-10-19: "are
these always here?").

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import importlib.util
import os
import sys
import unittest

TOOLS = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def load():
    sys.path.insert(0, os.path.join(TOOLS, "runner"))
    spec = importlib.util.spec_from_file_location("queue_add", os.path.join(TOOLS, "runner", "queue-add.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


ITEM = "**A pass is refused a read.** *(S · bug)*\nWhat the record says."


class WithRecord(unittest.TestCase):
    def test_an_error_item_gets_its_record_once(self):
        qa = load()
        self.assertEqual(qa.with_record("error-1247a2c96ec2", ITEM), ITEM + "\nError record: 1247a2c96ec2.")
        named = ITEM + " Errors records 1247a2c96ec2 (2026-10-16)."
        self.assertEqual(qa.with_record("error-1247a2c96ec2", named), named)
        longer = ITEM + " Errors records 1247a2c96ec2f."               # another record's longer id is not this one
        self.assertTrue(qa.with_record("error-1247a2c96ec2", longer).endswith("Error record: 1247a2c96ec2."))

    def test_other_items_stay_as_written(self):
        self.assertEqual(load().with_record("tmux-long", ITEM), ITEM)


if __name__ == "__main__":
    unittest.main()
