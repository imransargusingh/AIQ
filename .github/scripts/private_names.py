#!/usr/bin/env python3
"""Fail when the public repo names any part of the team tips repo's address.

The address is private. It reaches a release build from the repository secret AIQ_TEAM_TIPS_REPO and is never
written in this repo (docs/team-tips/README.md). It was written anyway, in a logged prompt, a test comment and a
pull request description (DC-099). This check reads the address from the environment, so it holds no private name
itself. It prints a file path and a line number, never the text it found.

It looks at every tracked file (content and path). When GitHub's event file is present it also looks at what people
wrote in the event: a pull request's title, description and the message of every commit it adds, or the messages of
pushed commits. A name in a pull request's commit message is caught there, before a merge takes it into main's
history, so the checkout must hold the whole history (fetch-depth: 0).

Usage:
    AIQ_TEAM_TIPS_REPO=https://<host>/<owner>/<repo>.git python3 .github/scripts/private_names.py

Exit: 0 no private name found; 1 found; 2 the check could not run (no address, one it cannot read, or a pull request
whose commits it cannot read).
"""
import json
import os
import re
import subprocess
import sys

ADDRESS_ENV = "AIQ_TEAM_TIPS_REPO"
# A part shorter than this would match ordinary words, so it is not checked (the run says how many were skipped).
MIN_LEN = 4
COMMIT_ID = re.compile(r"[0-9a-f]{40,64}")


class CommitsNotRead(Exception):
    """The commits a pull request adds could not be listed. A shallow checkout does not hold them."""


def names_of(address: str) -> tuple[list[str], int]:
    """The parts of an https git address that must not be written down, and how many were too short to check."""
    a = address.strip()
    if not a.lower().startswith("https://"):
        raise ValueError("not an https address")
    rest = a[len("https://") :].split("?", 1)[0].split("#", 1)[0]
    host, _, path = rest.partition("/")
    host = host.rsplit("@", 1)[-1].split(":", 1)[0]
    if "." not in host:
        raise ValueError("no host")
    parts = [p[:-4] if p.lower().endswith(".git") else p for p in path.split("/") if p]
    names = [n.lower() for n in [host, *parts] if len(n) >= MIN_LEN]
    return names, 1 + len(parts) - len(names)


def tracked_files(root: str) -> list[str]:
    out = subprocess.run(["git", "ls-files", "-z"], cwd=root, check=True, capture_output=True).stdout
    return [p for p in out.decode("utf-8", "surrogateescape").split("\0") if p]


def places_in_files(root: str, files: list[str], names: list[str]) -> list[str]:
    """One error line for every place a tracked file's content or path holds a name, in any letter case."""
    found = []
    for rel in files:
        # A path that holds a name cannot be printed either.
        named_path = [k for k, name in enumerate(names, 1) if name in rel.lower()]
        for k in named_path:
            found.append(f"::error::The path of a tracked file holds a private name ({part(k)}). Rename the file.")
        full = os.path.join(root, rel)
        if not os.path.isfile(full):
            continue
        with open(full, "rb") as f:
            data = f.read().lower()
        for k, name in enumerate(names, 1):
            lines = []
            needle = name.encode("utf-8")
            at = data.find(needle)
            while at != -1:
                lines.append(data.count(b"\n", 0, at) + 1)
                at = data.find(needle, at + len(needle))
            # A file saved as UTF-16 (Windows tools write these) holds the same letters two bytes each.
            if not lines and name.encode("utf-16-le") in data:
                lines.append(1)
            for line in lines:
                where = "::error::In that file" if named_path else f"::error file={prop(rel)},line={line}::Here"
                found.append(
                    f"{where}, a private name is written ({part(k)}). Remove it, and do not paste it into a pull "
                    "request or a commit message."
                )
    return found


def commits_of_pull_request(root: str, pr: dict) -> list[tuple[str, str]]:
    """The id and message of every commit the pull request adds: all of them, or CommitsNotRead."""
    base, head = str((pr.get("base") or {}).get("sha")), str((pr.get("head") or {}).get("sha"))
    if not (COMMIT_ID.fullmatch(base) and COMMIT_ID.fullmatch(head)):
        raise CommitsNotRead
    log = subprocess.run(["git", "log", "-z", "--format=%H%n%B", f"{base}..{head}"], cwd=root, capture_output=True)
    if log.returncode != 0:
        raise CommitsNotRead
    entries = [e.partition("\n") for e in log.stdout.decode("utf-8", "replace").split("\0") if e.strip()]
    return [(commit_id, message) for commit_id, _, message in entries]


def places_in_event(root: str, event_path: str | None, names: list[str]) -> list[str]:
    """One error line for each text people wrote in this GitHub event (a pull request, pushed commits) with a name."""
    if not event_path or not os.path.isfile(event_path):
        return []
    with open(event_path, encoding="utf-8") as f:
        event = json.load(f)
    texts = []  # What the text is, the text, and what to do about a name in it.
    pr = event.get("pull_request") or {}
    if pr:
        texts.append(("The pull request's title", pr.get("title") or "", "Edit it out."))
        texts.append(("The pull request's description", pr.get("body") or "", "Edit it out."))
        for commit_id, message in commits_of_pull_request(root, pr):
            what = f"The message of commit {commit_id[:9]} in this pull request"
            texts.append((what, message, "Reword that commit before the pull request merges."))
    for c in event.get("commits") or []:
        what = f"The message of pushed commit {str(c.get('id', ''))[:9]}"
        texts.append((what, c.get("message") or "", "It is in this branch's history now. Tell the repo's owner."))
    return [
        f"::error::{what} holds a private name ({part(k)}). {to_do}"
        for what, text, to_do in texts
        for k, name in enumerate(names, 1)
        if name in text.lower()
    ]


def part(k: int) -> str:
    return f"part {k} of the team tips address"


def prop(value: str) -> str:
    """A value inside a GitHub workflow command, with the characters that end it escaped."""
    for raw, safe in (("%", "%25"), ("\r", "%0D"), ("\n", "%0A"), (":", "%3A"), (",", "%2C")):
        value = value.replace(raw, safe)
    return value


def main() -> int:
    address = os.environ.get(ADDRESS_ENV, "").strip()
    if not address:
        if os.environ.get("FROM_FORK", "").lower() == "true":
            print("::notice::private names: not checked. A pull request from a fork cannot read the address.")
            return 0
        print(f"::error::private names: {ADDRESS_ENV} is not set for this run, so the check cannot run.")
        return 2
    try:
        names, skipped = names_of(address)
    except ValueError:
        print(f"::error::private names: {ADDRESS_ENV} is not an https git address, so the check cannot run.")
        return 2
    root = os.getcwd()
    files = tracked_files(root)
    try:
        found = places_in_files(root, files, names) + places_in_event(root, os.environ.get("GITHUB_EVENT_PATH"), names)
    except CommitsNotRead:
        print(
            "::error::private names: could not read the commits of this pull request, so the check cannot run. "
            "The checkout needs the whole history (fetch-depth: 0)."
        )
        return 2
    for line in found:
        print(line)
    print(
        f"private names: checked {len(names)} names ({skipped} too short to check) in {len(files)} tracked files: "
        f"{len(found)} place{'' if len(found) == 1 else 's'} found"
    )
    return 1 if found else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as e:
        # No traceback and no message: an error's text can quote a path or bytes of the file being read.
        print(f"::error::private names: the check stopped ({type(e).__name__}).")
        sys.exit(2)
