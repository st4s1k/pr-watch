"""Reviews' contract (api.py): what it gives, each name typed, and pyright finds no fault in its modules
(tests/typecheck.py: on this Mac only, skipped where pyright is not). Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from reviews import api  # noqa: E402
import layers  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["SessionLog", "TellHands", "actions_per_step", "after_look", "again_candidates", "again_line", "again_number", "already_read", "arrived", "asked_ahead", "background_running", "begin_pass",
         "begin_status", "busy_prs", "by_author", "call_changes", "carried_findings", "checkout", "claims_of", "claude_defaults",
         "clean_models", "close_why", "closing", "ctl_script", "ctl_tools", "died_words", "drop_copy",
         "drop_first_prompt", "drop_hidden", "drop_status", "each_pass_once", "end_pass", "end_private", "end_rogue",
         "end_when_clean", "entry_reads", "event_lines", "exclude_claude", "final_body", "final_steps", "finish_pass",
         "finished_line", "finished_steps", "first_prompt_command", "folder_of", "forget_ended", "forget_runs",
         "found_marks", "held_by", "held_card", "held_copies", "held_sessions", "history_lines", "history_path", "home", "hook_settings",
         "hurry", "in_line", "in_order", "job_ended", "job_scripts", "keep_for_jobs", "keep_going", "keep_silent",
         "keep_steps", "kind_of", "last_decisions", "latest", "libfile_path", "link_scripts", "load", "load_plan", "load_starts",
         "lock_shows", "map_routes", "mark_of", "memory_per_review", "minutes_of", "model_chosen", "model_defaults", "model_flags", "model_of",
         "model_rules", "model_word", "models_as_read", "name_in", "needs_of", "no_mark_refused", "nothing_new", "off_since",
         "others_since", "own_copy", "own_parts", "pane_path", "pass_begun", "pass_closing", "pass_ended",
         "pass_found", "pass_minutes", "pass_noun", "pass_progress", "pass_reads", "pass_record", "pass_reviewed",
         "past_session", "placed", "private_folder", "private_pass", "private_record", "private_record_path",
         "project_flags", "prompt_of", "prune_links", "put_in_line", "queue_events", "read_status", "reads_now",
         "recheck_ended", "record_stamp", "refused", "register", "reopened_name", "reopened_why", "reorder",
         "repo_of", "review_moved", "review_plan", "rogue_check", "rogue_count", "rogue_look", "rogue_rows", "rogue_scan",
         "rogue_windows", "running_body", "running_jobs", "sample_memory", "save_run", "save_starts", "say_mended",
         "script_tools", "session_at", "session_book", "session_ended", "session_env", "session_folder",
         "session_name", "session_started", "sessions_of", "sessions_on", "settle", "settle_one", "shown_in_line",
         "since_line", "skill_path", "skipped_steps", "slots", "spelled", "standing_paragraph", "start_decision",
         "start_due", "start_next", "start_session", "start_stepped", "status_line", "status_path", "stop_jobs",
         "stop_pass", "stop_status_loops", "story_footer", "switched_off", "take_next", "tell", "thread_busy", "thread_reads",
         "tick", "tidy_history", "tool_results", "trust_folder", "twinned", "unshortened", "utc_time",
         "waiting_short", "why_refusal", "window_ended", "window_of", "window_wait", "worker_free", "worker_freed",
         "workflow_tables"]
CONSTANTS = ["ANSWERING", "ASK_MINUTES", "BUILDING", "EDITS", "FAILING", "FREED", "KEEP_GOING_LIMIT", "KEPT_VERSIONS",
             "KIND_LABELS", "MEMORY_LEAST", "MISSING_TOOLS", "MODULES", "NAMED_MODELS", "NO_LOCK", "NO_LONGER_HELD",
             "OWN_MODEL", "OWN_STEPS", "PASS_STATES", "PLANNING", "PRIVATE_KINDS", "PRIVATE_SKIPS", "QUEUE",
             "REVIEW_PROMPT", "REVIEW_STATES", "REVIEW_STEPS", "SESSIONS", "SESSION_KINDS", "STANDING_PARAGRAPH",
             "STEPS_SUFFIX", "THREAD_FILES", "TIMER", "TOLD", "UNKNOWN", "UNREACHED", "WAITS", "WHY_REFUSED",
             "WINDOW_GONE", "run_routes"]


class Contract(unittest.TestCase):

    def test_it_gives_these_names_each_function_typed(self):
        given = {name: value for name, value in vars(api).items()
                 if not name.startswith("_") and not isinstance(value, type(api))}
        self.assertEqual(sorted(name for name, value in given.items() if callable(value)), GIVES,
                         "a new name is part of the contract: README.md says it")
        self.assertEqual(sorted(name for name, value in given.items() if not callable(value)), CONSTANTS)
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")

    def test_the_names_its_callers_keep_reading(self):
        """What a running review session and the records already on a Mac name: they do not change with the move."""
        self.assertEqual(api.session_name("api", 215), "review-api-215", "a session's tmux name")
        self.assertEqual(api.reopened_name("api", 215), "review-api-215-2")
        self.assertEqual(api.NO_LOCK, "-", "a loop with no lock, as start-pass and self-start pass it")
        self.assertEqual([name for name, _ in api.REVIEW_STEPS], ["Lock", "Ticket", "Code", "Find", "Comments",
                                                                  "Verdict"])
        self.assertIn("review-status.py", api.OWN_STEPS, "its own scripts need no why: their paths are unchanged")

    def test_it_imports_no_part_of_the_top(self):
        self.assertEqual([found for found in layers.violations() if found.startswith("bin/reviews/")], [],
                         "a feature gets what it needs from core, the host or an argument")

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("reviews")
        self.assertEqual(code, 0, said)


if __name__ == "__main__":
    unittest.main()
