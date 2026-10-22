"""A scan's report as a failing-check pass reads it (`checks-artifact`, bin/failingchecks/checkread.py): a Trivy JSON report's
findings, one line each, highest severity first, every one listed. Why: checks-artifact gave a Trivy report's path and
size only, so a pass wrote its own python3 to list the findings and was refused (Errors 69f845310dc7, 2026-10-12);
inline code stays off its list, so the listing is code here. Any other file: its path and size."""
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

SEVERITIES = ("CRITICAL", "HIGH", "MEDIUM", "LOW", "UNKNOWN")   # Trivy's, highest first
KINDS = {   # a target's lists of findings in a Trivy report: (the key of a finding's ID, of what it is found in)
    "Vulnerabilities": ("VulnerabilityID", "PkgName"),
    "Misconfigurations": ("ID", "Title"),
    "Secrets": ("RuleID", "Title"),
    "Licenses": ("Name", "PkgName"),
}
REPORT_BYTES = 50 * 1024 * 1024                        # a .json bigger than this is not read: no report is that big
NOT_FOUND = ("PASS", "EXCEPTION")                      # a misconfiguration's Status that is no finding


def report(path):
    """A Trivy JSON report's top level (a .json whose top level has SchemaVersion and Results), None for another
    file."""
    if not path.endswith(".json") or os.path.getsize(path) > REPORT_BYTES:
        return None
    try:
        with open(path, encoding="utf-8") as text:
            found = json.load(text)
    except (OSError, ValueError):                      # not JSON, or not UTF-8 (UnicodeDecodeError is a ValueError)
        return None
    return found if isinstance(found, dict) and {"SchemaVersion", "Results"} <= set(found) else None


def objects(value):
    """The objects of a report's list; nothing for a list that is null or not a list (a report of another shape)."""
    return [one for one in value if isinstance(one, dict)] if isinstance(value, list) else []


def severity(finding):
    return str(finding.get("Severity") or "UNKNOWN")


def rank(finding):
    """Where a finding sorts by its severity: CRITICAL first, one Trivy does not name after UNKNOWN."""
    return SEVERITIES.index(severity(finding)) if severity(finding) in SEVERITIES else len(SEVERITIES)


def line(target, finding, kind):
    """One finding: its severity, ID, package (a misconfiguration's or secret's title), the version installed and the
    one that fixes it, and its target (a lock file, the image). A part the finding lacks is left out."""
    id_key, name_key = KINDS[kind]
    installed, fixed = finding.get("InstalledVersion"), finding.get("FixedVersion")
    versions = f"installed {installed}, " + (f"fixed in {fixed}" if fixed else "no fixed version") if installed else ""
    parts = (severity(finding), finding.get(id_key), finding.get(name_key), versions, target)
    return "  " + " · ".join(str(part) for part in parts if part)


def findings(found):
    """Every finding of a report, one line each, highest severity first (the report's order within one severity). A
    misconfiguration that passed or is excepted (`trivy --include-non-failures`) is no finding."""
    each = [(rank(finding), line(result.get("Target"), finding, kind))
            for result in objects(found.get("Results")) for kind in KINDS for finding in objects(result.get(kind))
            if finding.get("Status") not in NOT_FOUND]
    return [said for _, said in sorted(each, key=lambda one: one[0])]


def described(path):
    """A file of an artifact as checks-artifact prints it: its path and size; a Trivy report also its findings, or "no
    findings"."""
    said, found = f"{path} ({os.path.getsize(path)} bytes)", report(path)
    if found is None:
        return [said]
    lines = findings(found)
    counted = f"its {len(lines)} findings, highest severity first:" if len(lines) > 1 else "its one finding:"
    return [f"{said}: a Trivy report, " + (counted if lines else "no findings")] + lines
