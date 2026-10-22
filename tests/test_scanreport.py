"""checks-artifact lists a Trivy report's findings (bin/failingchecks/scanreport.py, bin/failingchecks/checkread.py). Errors 69f845310dc7
(2026-10-12): checks-artifact gave a Trivy report's path and size only, so a failing-check pass wrote its own python3
to list the findings and was refused; python3 stays off its list. No sandbox: the artifact's files in a temporary
folder, gh answered here (nothing reaches GitHub). Seconds."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
import checkpass  # noqa: E402
from failingchecks import checkread  # noqa: E402
import prwatch  # noqa: E402
import ghfake  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
TRIVY = {"SchemaVersion": 2, "ArtifactName": "api", "Results": [
    {"Target": "pom.xml", "Vulnerabilities": [
        {"VulnerabilityID": "CVE-2024-0001", "PkgName": "org.slf4j:slf4j-api", "InstalledVersion": "1.7.30",
         "FixedVersion": "1.7.36", "Severity": "LOW"},
        {"VulnerabilityID": "CVE-2022-1471", "PkgName": "org.yaml:snakeyaml", "InstalledVersion": "1.33",
         "FixedVersion": "2.0", "Severity": "CRITICAL"}]},
    {"Target": "app.jar", "Vulnerabilities": None},
    {"Target": "app.jar", "Vulnerabilities": [
        {"VulnerabilityID": "CVE-2023-0002", "PkgName": "io.netty:netty-codec", "InstalledVersion": "4.1.94",
         "FixedVersion": "", "Severity": "HIGH"}]}]}


class Artifact(unittest.TestCase):

    def setUp(self):
        self.own = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.own, True)
        self.folder = os.path.join(self.own, "artifacts", "trivy_result")
        os.makedirs(self.folder)

    def saved(self, name, content):
        """A file of the artifact, as gh run download leaves it; its path."""
        path = os.path.join(self.folder, name)
        with open(path, "w", encoding="utf-8") as out:
            out.write(content if isinstance(content, str) else json.dumps(content, indent=2))
        return path

    def read(self):
        with ghfake.gh("gh_text", return_value="") as gh:
            said = checkread.READS["checks-artifact"](API, ["407195", "trivy_result"], self.own)
        self.assertEqual(gh.call_args.args, ("github.com", "run", "download", "407195", "-R", "acme/api", "-n",
                                             "trivy_result", "-D", self.folder))
        return said.splitlines()

    def test_a_trivy_report_s_findings_one_line_each_with_six_fields_highest_severity_first(self):
        path = self.saved("trivy-report.json", TRIVY)
        said = self.read()
        self.assertEqual(said[0], f"{path} ({os.path.getsize(path)} bytes): a Trivy report, its 3 findings, highest "
                                  "severity first:")
        self.assertEqual(said[1:], [
            "  CRITICAL · CVE-2022-1471 · org.yaml:snakeyaml · installed 1.33, fixed in 2.0 · pom.xml",
            "  HIGH · CVE-2023-0002 · io.netty:netty-codec · installed 4.1.94, no fixed version · app.jar",
            "  LOW · CVE-2024-0001 · org.slf4j:slf4j-api · installed 1.7.30, fixed in 1.7.36 · pom.xml"],
            "every finding, a target with none (null) left out, a finding with no fix says so")

    def test_a_report_with_an_empty_results_says_no_findings(self):
        path = self.saved("trivy-report.json", {"SchemaVersion": 2, "Results": []})
        self.assertEqual(self.read(), [f"{path} ({os.path.getsize(path)} bytes): a Trivy report, no findings"])
        self.saved("trivy-report.json", {"SchemaVersion": 2, "Results": [{"Target": "pom.xml"}]})
        self.assertEqual(self.read()[0][-len("no findings"):], "no findings", "a target with no list: none either")

    def test_a_failed_misconfiguration_is_listed_with_its_title_one_that_passed_or_is_excepted_is_not(self):
        path = self.saved("trivy-config.json", {"SchemaVersion": 2, "Results": [{"Target": "Dockerfile",
                                                                                 "Misconfigurations": [
            {"ID": "DS001", "Title": "':latest' tag used", "Severity": "MEDIUM", "Status": "PASS"},
            {"ID": "DS005", "Title": "ADD instead of COPY", "Severity": "LOW", "Status": "EXCEPTION"},
            {"ID": "DS002", "Title": "Image user should not be 'root'", "Severity": "HIGH", "Status": "FAIL"}]}]})
        self.assertEqual(self.read(), [f"{path} ({os.path.getsize(path)} bytes): a Trivy report, its one finding:",
                                       "  HIGH · DS002 · Image user should not be 'root' · Dockerfile"])

    def test_secrets_and_licenses_are_findings_too_sorted_with_the_rest_by_severity(self):
        self.saved("trivy-report.json", {"SchemaVersion": 2, "Results": [{"Target": "app.jar", "Vulnerabilities": [
            {"VulnerabilityID": "CVE-2024-0003", "PkgName": "commons-io", "InstalledVersion": "2.7",
             "FixedVersion": "2.14", "Severity": "MEDIUM"}], "Secrets": [
            {"RuleID": "aws-access-key-id", "Title": "AWS Access Key ID", "Severity": "CRITICAL"}], "Licenses": [
            {"Name": "GPL-3.0", "PkgName": "libfoo", "Severity": "HIGH"},
            {"Name": "Custom", "PkgName": "libbar", "Severity": "SEVERE"}]}]})
        self.assertEqual(self.read()[1:], [
            "  CRITICAL · aws-access-key-id · AWS Access Key ID · app.jar",
            "  HIGH · GPL-3.0 · libfoo · app.jar",
            "  MEDIUM · CVE-2024-0003 · commons-io · installed 2.7, fixed in 2.14 · app.jar",
            "  SEVERE · Custom · libbar · app.jar"], "a severity Trivy does not name sorts last")

    def test_a_report_of_another_shape_lists_what_it_can_and_never_breaks(self):
        for results in (None, "none", {"Target": "pom.xml"}, ["pom.xml", {"Target": "pom.xml",
                                                                           "Vulnerabilities": [3, "CVE"]}]):
            path = self.saved("trivy-report.json", {"SchemaVersion": 2, "Results": results})
            self.assertEqual(self.read(), [f"{path} ({os.path.getsize(path)} bytes): a Trivy report, no findings"],
                             results)

    def test_a_file_that_is_not_a_trivy_report_gives_its_path_and_size_only(self):
        files = [self.saved("coverage.json", {"lines": 82, "Results": []}), self.saved("summary.txt", "3 HIGH\n"),
                 self.saved("broken.json", '{"SchemaVersion": 2, "Res'), self.saved("list.json", [1, 2])]
        self.assertEqual(sorted(self.read()), sorted(f"{path} ({os.path.getsize(path)} bytes)" for path in files),
                         "no SchemaVersion, not .json, not JSON, not an object: path and size, as before")

    def test_an_artifact_with_no_files_says_so(self):
        self.assertEqual(self.read(), ["the artifact has no files"])

    def test_the_pass_s_prompt_says_checks_artifact_lists_a_report_s_findings(self):
        text = checkpass.prompt({"state_dir": "/s"}, API, 12, "s1", "pr-watch-api-12", "/s/own", False, 20, 30, "/h")
        self.assertIn("a Trivy report's findings listed one per line", " ".join(text.split()))
        self.assertIn("/h/watch-prs.py checks-artifact api 12 s1 <run> <name>", text)


if __name__ == "__main__":
    unittest.main()
