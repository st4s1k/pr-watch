# Tests

The failing tests of the tests job, worked by the tests runner (tmux pr-watch-testfix) beside the Queue's, the Bugs' and
the tools' runners. The tests job adds an item for each test that fails in a release and again in its rerun, and for
each flaky one; this runner fixes one at a time, running that test's file and nothing more. The items are like WORK.md's
(a bold title, *(size · kind)*, the words), and the order is the queue rule's. This file goes when "The queue is a folder
of item files" ships: the items are files in dev/queue/tests/ then.

## Queue (in order)


1. **rebase.tests.test_api.Contract.test_it_gives_these_functions_each_typed fails on v1.259.0.** *(S · bug)* Found by the tests job on release v1.259.0 (2026-10-25 06:36), and it fails in the rerun too. First error: AssertionError: Lists differ: ['bus[19 chars], 'committer', 'conflict_card', 'con…. Alone: `tests/run.sh rebase.tests.test_api.Contract.test_it_gives_these_functions_each_typed`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 07:24

2. **settings.tests.test_switchhelp fails on v1.259.0: 2 tests.** *(S · bug)* Found by the tests job on release v1.259.0 (2026-10-25 06:36), and each fails in the rerun too. One build for the file (the maintainer, 2026-10-13: "yes I want fast development"): run each test alone, find why (the item that brought it: its release notes, a test written but never run, or a real break), and fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose. The tests: `tests/run.sh settings.tests.test_switchhelp.Words.test_every_switch_says_what_on_gives_what_off_means_and_its_default` (AssertionError: Lists differ: ['aut[167 chars]ic…); `tests/run.sh settings.tests.test_switchhelp.Words.test_the_default_is_the_config_s_or_the_switch_s_own` (AssertionError: {'aut[446 chars]ull': 'Off by default.', 'ticke…).
   Queued: 2026-10-25 07:24

3. **test_ticketrows.TicketRows.test_a_subtask_with_a_jira_move_asked_shows_it_open_with_move_and_not_now fails on v1.259.0.** *(S · bug)* Found by the tests job on release v1.259.0 (2026-10-25 06:36), and it fails in the rerun too. First error: AssertionError: never true: !!document.querySelector…. Alone: `tests/run.sh test_ticketrows.TicketRows.test_a_subtask_with_a_jira_move_asked_shows_it_open_with_move_and_not_now`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 07:24

4. **test_ticketctl.Commands.test_decided_command fails on v1.259.4.** *(S · bug)* Found by the tests job on release v1.259.4 (2026-10-25 07:43), and it fails in the rerun too. First error: IndexError: list index out of range. Alone: `tests/run.sh test_ticketctl.Commands.test_decided_command`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 08:12

5. **tickets.tests.test_api fails on v1.259.4: 2 tests.** *(S · bug)* Found by the tests job on release v1.259.4 (2026-10-25 07:43), and each fails in the rerun too. One build for the file (the maintainer, 2026-10-13: "yes I want fast development"): run each test alone, find why (the item that brought it: its release notes, a test written but never run, or a real break), and fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose. The tests: `tests/run.sh tickets.tests.test_api.Contract.test_pyright_finds_no_fault_in_its_modules` (AssertionError: 1 != 0 : ~/Workspace/pr-watch-work.noindex/test/b…); `tests/run.sh tickets.tests.test_api.Routes.test_get_answers_from_the_kept_read_and_post_reads_jira_when_due` (AssertionError: 5 != 4 : the fields, the statuses, your ti…).
   Queued: 2026-10-25 08:12

6. **tickets.tests.test_flow.Follow.test_an_old_config_with_ready_on_marks_no_draft_ready_at_the_pr_step fails on v1.259.4.** *(S · bug)* Found by the tests job on release v1.259.4 (2026-10-25 07:43), and it fails in the rerun too. First error: AssertionError: Lists differ: [('github.com', ('pr', …. Alone: `tests/run.sh tickets.tests.test_flow.Follow.test_an_old_config_with_ready_on_marks_no_draft_ready_at_the_pr_step`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 08:12

7. **tickets.tests.test_read.Read.test_another_sites_read_is_none_of_yours fails on v1.259.4.** *(S · bug)* Found by the tests job on release v1.259.4 (2026-10-25 07:43), and it fails in the rerun too. First error: AssertionError: Tuples differ: (0, '') != (0, 'Reading Jira…'). Alone: `tests/run.sh tickets.tests.test_read.Read.test_another_sites_read_is_none_of_yours`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 08:12

8. **tickets.tests.test_readcheck.AtCheck.test_a_check_reads_when_the_last_read_is_61_s_old_two_checks_5_s_apart_once_and_the_fields_once_a_day fails on v1.259.4.** *(S · bug)* Found by the tests job on release v1.259.4 (2026-10-25 07:43), and it fails in the rerun too. First error: AssertionError…. Alone: `tests/run.sh tickets.tests.test_readcheck.AtCheck.test_a_check_reads_when_the_last_read_is_61_s_old_two_checks_5_s_apart_once_and_the_fields_once_a_day`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 08:12

9. **tickets.tests.test_statemap.Map.test_a_running_state_is_running_and_the_pushing_switch_names_auto_push fails on v1.259.4.** *(S · bug)* Found by the tests job on release v1.259.4 (2026-10-25 07:43), and it fails in the rerun too. First error: KeyError: 'Pushing'. Alone: `tests/run.sh tickets.tests.test_statemap.Map.test_a_running_state_is_running_and_the_pushing_switch_names_auto_push`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 08:12

10. **tickets.tests.test_states fails on v1.259.4: 2 tests.** *(S · bug)* Found by the tests job on release v1.259.4 (2026-10-25 07:43), and each fails in the rerun too. One build for the file (the maintainer, 2026-10-13: "yes I want fast development"): run each test alone, find why (the item that brought it: its release notes, a test written but never run, or a real break), and fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose. The tests: `tests/run.sh tickets.tests.test_states.Page.test_every_state_has_its_place_and_nothing_crosses_a_box` (AssertionError: Lists differ: ['pr: the arrow Draft to Waits for …); `tests/run.sh tickets.tests.test_states.Page.test_the_committed_page_and_picture_are_the_ones_the_tables_draw` (AssertionError: '<svg[227 chars]">\n<title>A ticket&#x27;…).
    Queued: 2026-10-25 08:12

11. **tickets.tests.test_view.View.test_no_start_and_no_session_of_pr_watch_s_on_a_done_row fails on v1.259.4.** *(S · bug)* Found by the tests job on release v1.259.4 (2026-10-25 07:43), and it fails in the rerun too. First error: TypeError: 'NoneType' object is not subscriptable. Alone: `tests/run.sh tickets.tests.test_view.View.test_no_start_and_no_session_of_pr_watch_s_on_a_done_row`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
    Queued: 2026-10-25 08:12

12. **test_ticketrows.TicketRows.test_the_row_and_card_share_one_surface fails on v1.259.5.** *(S · bug)* Found by the tests job on release v1.259.5 (2026-10-25 09:32), and it fails in the rerun too. First error: AssertionError: Lists differ: [True, True, '8px', '8px', '0px', '0px', '8px', '8px', T…. Alone: `tests/run.sh test_ticketrows.TicketRows.test_the_row_and_card_share_one_surface`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
    Queued: 2026-10-25 09:46

13. **test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before fails on v1.259.6.** *(S · bug)* Found by the tests job on release v1.259.6 (2026-10-25 12:37), and it fails in the rerun too. First error: AssertionError: 1107426 not less than or equal to 1107396 : the page's always…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
    Queued: 2026-10-25 13:05
