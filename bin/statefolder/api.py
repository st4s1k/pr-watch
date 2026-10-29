"""The statefolder plugin: the table of every path PR Watch writes in its state folder (README.md beside it: what it
takes, what it gives, the files it owns). Nothing runs it: tests and the sandbox read it."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from statefolder import table  # noqa: E402

TABLE = table.TABLE                                    # [(pattern, owner, lifetime)]
LIFETIMES = table.LIFETIMES                            # lifetime -> its plain line
unlisted = table.unlisted                              # (state_dir) -> the sorted files no rule lists
