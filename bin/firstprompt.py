"""A first prompt's old names (bin/reviews/firstprompt.py: a new session's first prompt, kept off tmux's command
line), for their callers until they move."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from reviews import api as reviews  # noqa: E402

command, drop = reviews.first_prompt_command, reviews.drop_first_prompt
