"""The guard's reading of a Bash command (shell.py): its simple commands in the order they run, quotes and escapes as
Bash has them, comments, redirects (a stream number is no word), a heredoc's text skipped, the commands inside
$(…) and `…` read too, and a quote left open refused. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from guard import shell  # noqa: E402


def words(text):
    return [command.words for command in shell.commands(text)]


class Reading(unittest.TestCase):

    def test_commands_split_where_the_shell_splits_them(self):
        self.assertEqual(words("git add -A && git commit -m 'a; b' || echo no; ls | wc -l\npwd &"),
                         [["git", "add", "-A"], ["git", "commit", "-m", "a; b"], ["echo", "no"], ["ls"], ["wc", "-l"],
                          ["pwd"]])
        self.assertEqual(words("if git diff --quiet; then echo same; fi"),
                         [["git", "diff", "--quiet"], ["echo", "same"]])
        self.assertEqual(words("(cd src && make)"), [["cd", "src"], ["make"]])

    def test_quotes_and_escapes_make_one_word(self):
        self.assertEqual(words('echo "a b" \'c "d"\' e\\ f "g\\"h" \'it\'"\'"\'s\''),
                         [["echo", "a b", 'c "d"', "e f", 'g"h', "it's"]])
        self.assertEqual(words("echo a \\\n b"), [["echo", "a", "b"]], "a line continuation")
        self.assertEqual(words("echo ''"), [["echo", ""]], "an empty word is a word")

    def test_a_comment_runs_to_the_end_of_its_line_but_a_hash_in_a_word_stays(self):
        self.assertEqual(words("git status # it's a note > /etc/x\nls a#b"), [["git", "status"], ["ls", "a#b"]])

    def test_redirects_name_their_targets_and_a_stream_number_is_no_word(self):
        command = shell.commands("echo x > a.txt 2>/dev/null >>b.txt 2>&1 &>c.txt < in.txt")[0]
        self.assertEqual(command.words, ["echo", "x"])
        self.assertEqual(command.redirects, [(">", "a.txt"), (">", "/dev/null"), (">>", "b.txt"), (">&", "1"),
                                             ("&>", "c.txt"), ("<", "in.txt")])
        self.assertEqual(shell.commands("> empty.txt")[0].redirects, [(">", "empty.txt")], "a redirect alone")

    def test_names_set_in_front_are_kept_apart(self):
        command = shell.commands("A=1 B='two words' git push")[0]
        self.assertEqual((command.assigns, command.words), ([("A", "1"), ("B", "two words")], ["git", "push"]))
        self.assertEqual(shell.commands("OUT=/tmp/x")[0].assigns, [("OUT", "/tmp/x")])

    def test_a_heredocs_text_is_data_and_never_read(self):
        text = "cat > /tmp/b.md <<'EOF'\nIt's \"odd\" ) text > /etc/hosts\nrm -rf ~\nEOF\ngh pr comment 1 -F /tmp/b.md"
        self.assertEqual(words(text), [["cat"], ["gh", "pr", "comment", "1", "-F", "/tmp/b.md"]])
        self.assertEqual(words("cat <<-END\n\tit's\n\tEND\nls"), [["cat"], ["ls"]], "<<- and its tabs")

    def test_an_unquoted_heredocs_substitutions_run_and_a_quoted_ones_do_not(self):
        self.assertEqual(words("cat <<EOF\nsee $(gh pr merge 1) and `rm -rf ~/x` \\$(not this)\nEOF\nls"),
                         [["cat"], ["gh", "pr", "merge", "1"], ["rm", "-rf", "~/x"], ["ls"]])
        self.assertEqual(words("cat <<'EOF'\nsee $(gh pr merge 1)\nEOF"), [["cat"]])
        self.assertEqual(words("cat <<\"EOF\"\nsee `gh pr merge 1`\nEOF"), [["cat"]])
        self.assertEqual(words("cat <<\\EOF\nsee $(gh pr merge 1)\nEOF"), [["cat"]], "<<\\EOF is quoted too")
        self.assertEqual(words("echo \"$(cat <<'END-BODY'\nit's (odd)\nEND-BODY\n)\""), [["cat"], ["echo", "$"]],
                         "a delimiter with a hyphen, inside $(…)")

    def test_the_commands_inside_a_substitution_are_read_and_run_first(self):
        self.assertEqual(words("echo $(rm -rf ~/x) `touch ~/y` \"$(gh pr merge 1)\""),
                         [["rm", "-rf", "~/x"], ["touch", "~/y"], ["gh", "pr", "merge", "1"], ["echo", "$", "$", "$"]])
        body = "gh pr create --body \"$(cat <<'EOF'\nIt's (really) fine\nEOF\n)\""
        self.assertEqual(words(body), [["cat"], ["gh", "pr", "create", "--body", "$"]], "a body from a heredoc")
        self.assertEqual(words("f=$(mktemp -d)"), [["mktemp", "-d"], []], "mktemp, then only a name set")
        self.assertEqual(shell.commands("f=$(mktemp -d)")[-1].assigns, [("f", "${TMPDIR}/")], "mktemp's is temp")
        self.assertEqual(words("echo ${HOME}/a ${X:-b c}"), [["echo", "${HOME}/a", "${X:-b c}"]])

    def test_text_the_shell_could_not_read_raises(self):
        deep = "echo " + "$(echo " * 60 + "x" + ")" * 60
        for text in ("echo 'open", 'echo "open', "echo $(open", "echo `open", "echo ${open", deep):
            with self.subTest(text=text), self.assertRaises(ValueError):
                shell.commands(text)


if __name__ == "__main__":
    unittest.main()
