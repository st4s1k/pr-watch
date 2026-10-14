"""uninstall.sh's phone off: its command line. Phone access goes off in config.json and the network it was turned on
in is forgotten (the phone plugin's, bin/phone/): the running dashboard stops listening within a few seconds.

    phonectl.py off
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from phone import api as phone  # noqa: E402
import prwatch  # noqa: E402


def main():
    if sys.argv[1:] != ["off"]:
        sys.exit(__doc__)
    config = prwatch.load(allow_missing=True)
    phone.forget(config["state_dir"])
    broken = prwatch.config_broken()
    if broken:                                          # uninstall goes on: every dashboard is stopped all the same
        print(f"phone access: left as it is ({broken})")
        return
    if os.path.exists(prwatch.config_path()):
        raw = prwatch.read_raw()
        if raw.get("phone_access"):
            raw["phone_access"] = False
            prwatch.save_config(raw)
            print("phone access: off")
            return
    print("phone access: was off")


if __name__ == "__main__":
    main()
