"""The local time zone of the test's process, for tests that say times as the pages do: tests/sandbox.py's tests and
the features' own (a feature's tests do not load the sandbox)."""
import os
import time


def local_zone(test, zone):
    """This process's local time zone (TZ) is `zone` until the test ends, e.g. Asia/Tokyo: no summer time there."""
    was = os.environ.get("TZ")

    def back():
        if was is None:
            os.environ.pop("TZ", None)
        else:
            os.environ["TZ"] = was
        time.tzset()
    test.addCleanup(back)
    os.environ["TZ"] = zone
    time.tzset()
