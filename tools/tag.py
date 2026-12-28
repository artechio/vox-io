#!/usr/bin/env python3
"""Puts labels on an issue from what was chosen in the form: the subject and the version. Run by .github/workflows/tag.yml.

Anybody can write an issue, so nothing of its text is trusted: a subject counts only if it is one of ours,
a version only if there is a release of it."""
import json
import os
import re
import subprocess

SUBJECTS = {
    "Sound": "sound", "Chat": "chat", "Music and soundboard": "music", "Connecting": "connecting",
    "Overlay": "overlay", "Look and settings": "interface", "Something else": None,
}
COLOR = {"subject": "00c49a", "version": "c9d1cd"}


def field(body, head):
    """The answer below a heading of the form. The first one counts: the forms ask for subject and version before any free text."""
    m = re.search(rf"^### {re.escape(head)}[ \t]*\n+(?!### )([^\n]*)", (body or "").replace("\r\n", "\n"), re.M)
    return m.group(1).strip() if m else ""


def wanted(body):
    """(label of the subject or None, version or None)"""
    # The app writes "Vox I/O 0.20.0", and that is what people copy.
    v = re.search(r"(?<![\d.])(\d{1,3}\.\d{1,3}\.\d{1,3})(?!\.?\d)", field(body, "Version of Vox I/O"), re.A)
    return SUBJECTS.get(field(body, "What is it about?")), v and v.group(1)


def api(path, data=None, method=None):
    cmd = ["gh", "api", f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"] + (["-X", method] if method else [])
    r = subprocess.run(cmd + (["--input", "-"] if data else []), input=data and json.dumps(data), capture_output=True, text=True)
    return r.returncode == 0, r.stdout, r.stderr


def main():
    issue = json.load(open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8"))["issue"]
    n, has = int(issue["number"]), {l["name"] for l in issue["labels"]}
    subject, version = wanted(issue["body"])
    trouble = ""
    if version:
        there, _, err = api(f"releases/tags/v{version}")
        if not there:
            version, trouble = None, "" if "HTTP 404" in err else err or "no answer"
    want = {}
    if subject:
        want[subject] = "subject"
    if version:
        want["v" + version] = "version"
    for name, kind in want.items():
        # It may be there already; then this fails and changes nothing.
        api("labels", {"name": name, "color": COLOR[kind]})
    new = [w for w in want if w not in has]
    if new:
        ok, _, err = api(f"issues/{n}/labels", {"labels": new})
        if not ok:
            raise SystemExit(err)
    print("labels:", ", ".join(want) or "none")
    if trouble:
        # The run turns red and can be started again; labels that are there already do no harm.
        raise SystemExit(trouble)


if __name__ == "__main__":
    main()
