#!/usr/bin/env python3
"""Protected files: a pull request may not change the checks, the test data, the expected
results, the legacy jobs or the migration rules unless a code owner has added the
`protected-change-approved` label.

Usage: python3 checks/protected_paths.py <base-ref>     (labels come from $PR_LABELS)
"""
import fnmatch
import os
import subprocess
import sys

from common import ROOT, write_summary

PROTECTED = [
    "test-data/*",
    "checks/*",
    "old-jobs/*",
    "docs/MIGRATION_RULES.md",
    "docs/DEFINITION_OF_DONE.md",
    ".github/*",
    "CODEOWNERS",
    "AGENTS.md",
]
APPROVAL_LABEL = "protected-change-approved"


def main():
    base = sys.argv[1] if len(sys.argv) > 1 else "origin/main"
    changed = subprocess.run(
        ["git", "diff", "--name-only", f"{base}...HEAD"], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout.split()
    touched = [f for f in changed if any(fnmatch.fnmatch(f, p) for p in PROTECTED)]
    labels = [l.strip() for l in os.environ.get("PR_LABELS", "").split(",") if l.strip()]

    if not touched:
        print(f"OK: {len(changed)} files changed, none protected")
        write_summary("### Protected files\n\nNo protected files changed.")
        return
    listing = "\n".join(f"  {f}" for f in touched)
    if APPROVAL_LABEL in labels:
        print(f"OK: protected files changed with '{APPROVAL_LABEL}':\n{listing}")
        write_summary(f"### Protected files\n\nChanged with code-owner approval label:\n\n```\n{listing}\n```")
        return
    print(f"FAIL: protected files changed without code-owner approval ('{APPROVAL_LABEL}' label):\n{listing}")
    write_summary(f"### Protected files\n\n**FAIL**: changed without approval:\n\n```\n{listing}\n```")
    sys.exit(1)


if __name__ == "__main__":
    main()
