"""Tests for private_names.py: it catches a planted name wherever one was written before, and never prints it.

Run: python3 -m unittest discover -s .github/scripts -p "test_*.py"
The address here is made up. No real private name belongs in this file.
"""
import json
import os
import subprocess
import sys
import tempfile
import unittest

import private_names

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "private_names.py")
HOST, OWNER, REPO = "code.corp-example.test", "platform-team", "Tips_Data"
ADDRESS = f"https://{HOST}/{OWNER}/{REPO}.git"


class Repo:
    """A throwaway git repo. Files are added to the index, which is what the check reads."""

    def __init__(self, test: unittest.TestCase):
        self.tmp = tempfile.TemporaryDirectory()
        test.addCleanup(self.tmp.cleanup)
        self.root = self.tmp.name
        subprocess.run(["git", "init", "-q", self.root], check=True)
        self.write("README.md", "A coach for AI use.\n")

    def write(self, rel: str, text: str, encoding: str = "utf-8", track: bool = True) -> None:
        full = os.path.join(self.root, rel)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding=encoding, newline="\n") as f:
            f.write(text)
        if track:
            subprocess.run(["git", "add", "--", rel], cwd=self.root, check=True)

    def commit(self, message: str) -> str:
        """Commit what is in the index and return the commit's id."""
        who = ["-c", "user.name=test", "-c", "user.email=test@example.test", "-c", "commit.gpgsign=false"]
        subprocess.run(["git", *who, "commit", "-q", "--allow-empty", "-m", message], cwd=self.root, check=True)
        head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=self.root, check=True, capture_output=True, text=True)
        return head.stdout.strip()

    def pull_request(self, title: str, body: str) -> dict:
        """A pull request event over what is committed now. It adds no commit of its own."""
        at = self.commit("Start")
        return {"pull_request": {"title": title, "body": body, "base": {"sha": at}, "head": {"sha": at}}}

    def check(self, address: str | None = ADDRESS, event: dict | None = None, fork: bool = False):
        env = {k: v for k, v in os.environ.items() if k not in ("AIQ_TEAM_TIPS_REPO", "GITHUB_EVENT_PATH", "FROM_FORK")}
        if address is not None:
            env["AIQ_TEAM_TIPS_REPO"] = address
        if fork:
            env["FROM_FORK"] = "true"
        if event is not None:
            path = os.path.join(self.root, ".event.json")
            with open(path, "w", encoding="utf-8") as f:
                json.dump(event, f)
            env["GITHUB_EVENT_PATH"] = path
        run = subprocess.run([sys.executable, SCRIPT], cwd=self.root, env=env, capture_output=True, text=True)
        return run.returncode, run.stdout + run.stderr


class PrivateNames(unittest.TestCase):
    def assert_no_name(self, out: str) -> None:
        for name in (HOST, OWNER, REPO):
            self.assertNotIn(name.lower(), out.lower())

    def test_a_tree_with_no_private_name_passes(self):
        code, out = Repo(self).check()
        self.assertEqual(code, 0, out)
        self.assertIn("checked 3 names (0 too short to check) in 1 tracked files: 0 places found", out)

    def test_the_host_in_a_logged_prompt_fails_with_its_file_and_line_and_is_not_printed(self):
        repo = Repo(self)
        lines = ['{"prompt": "add a test"}', '{"prompt": "fix it"}', f'{{"prompt": "get the file from the {HOST} repo"}}']
        repo.write("log/audit/audit-log.jsonl", "\n".join(lines) + "\n")
        code, out = repo.check()
        self.assertEqual(code, 1, out)
        self.assertIn("::error file=log/audit/audit-log.jsonl,line=3::", out)
        self.assertIn("part 1 of the team tips address", out)
        self.assert_no_name(out)

    def test_each_part_fails_in_any_letter_case(self):
        repo = Repo(self)
        repo.write("src/tips.rs", f"fn f() {{}}\n/// a local repo stands in for {HOST.upper()}\n")
        repo.write("docs/notes.md", f"The file lives in {OWNER.upper()}.\n\nIts repo is {REPO.lower()}.\n")
        code, out = repo.check()
        self.assertEqual(code, 1, out)
        self.assertIn("::error file=src/tips.rs,line=2::", out)
        self.assertIn("::error file=docs/notes.md,line=1::", out)
        self.assertIn("::error file=docs/notes.md,line=3::", out)
        self.assertIn("3 places found", out)
        self.assert_no_name(out)

    def test_a_file_saved_as_utf16_fails(self):
        repo = Repo(self)
        repo.write("logs/out.txt", f"cloning {HOST}\n", encoding="utf-16-le")
        code, out = repo.check()
        self.assertEqual(code, 1, out)
        self.assertIn("::error file=logs/out.txt,line=1::", out)
        self.assert_no_name(out)

    def test_a_path_that_holds_a_name_fails_and_the_path_is_not_printed(self):
        repo = Repo(self)
        repo.write(f"notes/{REPO}/plan.md", f"see {HOST}\n")
        code, out = repo.check()
        self.assertEqual(code, 1, out)
        self.assertIn("The path of a tracked file holds a private name (part 3 of the team tips address)", out)
        self.assertIn("In that file, a private name is written (part 1 of the team tips address)", out)
        self.assert_no_name(out)

    def test_a_file_that_is_not_tracked_is_not_read(self):
        repo = Repo(self)
        repo.write("scratch.txt", f"{HOST}\n", track=False)
        code, out = repo.check()
        self.assertEqual(code, 0, out)

    def test_a_pull_request_description_with_a_name_fails(self):
        repo = Repo(self)
        event = repo.pull_request("Team tips download", f"Signed in to {HOST} first.\nThe {REPO} repo.")
        code, out = repo.check(event=event)
        self.assertEqual(code, 1, out)
        self.assertIn("The pull request's description holds a private name (part 1 of the team tips address)", out)
        self.assertIn("The pull request's description holds a private name (part 3 of the team tips address)", out)
        self.assertNotIn("title holds", out)
        self.assert_no_name(out)

    def test_a_pushed_commit_message_with_a_name_fails(self):
        event = {"commits": [{"id": "0123456789abcdef", "message": "ok"}, {"id": "fedcba9876543210", "message": OWNER}]}
        code, out = Repo(self).check(event=event)
        self.assertEqual(code, 1, out)
        self.assertIn("The message of pushed commit fedcba987 holds a private name (part 2 of the team tips", out)
        self.assert_no_name(out)

    def test_a_commit_message_in_the_pull_request_with_a_name_fails_before_it_merges(self):
        repo = Repo(self)
        base = repo.commit("Start")
        repo.write("src/a.rs", "fn a() {}\n")
        clean = repo.commit("Add a")
        repo.write("src/b.rs", "fn b() {}\n")
        named = repo.commit(f"Get the tips from {HOST.upper()}\n\nThe {REPO} repo holds them.")
        pr = {"title": "Add a and b", "body": "Two functions.", "base": {"sha": base}, "head": {"sha": named}}
        code, out = repo.check(event={"pull_request": pr})
        self.assertEqual(code, 1, out)
        for k in (1, 3):
            want = f"The message of commit {named[:9]} in this pull request holds a private name (part {k} of the team"
            self.assertIn(want, out)
        self.assertNotIn(clean[:9], out)
        self.assertNotIn(base[:9], out)
        self.assertIn("2 places found", out)
        self.assert_no_name(out)

    def test_a_pull_request_whose_commits_cannot_be_read_stops_the_check(self):
        repo = Repo(self)
        head = repo.commit("Start")
        # A shallow checkout does not hold the base commit. The check must not pass on what it could not read.
        for base in ("1" * 40, "--all", None):
            pr = {"title": "Add a", "body": "", "base": {"sha": base}, "head": {"sha": head}}
            code, out = repo.check(event={"pull_request": pr})
            self.assertEqual(code, 2, out)
            self.assertIn("could not read the commits of this pull request", out)

    def test_no_address_stops_the_check_except_on_a_fork(self):
        code, out = Repo(self).check(address=None)
        self.assertEqual(code, 2, out)
        self.assertIn("is not set for this run", out)
        code, out = Repo(self).check(address=None, fork=True)
        self.assertEqual(code, 0, out)
        self.assertIn("::notice::private names: not checked", out)

    def test_an_address_it_cannot_read_stops_the_check(self):
        for bad in (f"git@{HOST}:{OWNER}/{REPO}.git", "https://localhost/x/y", "tips"):
            code, out = Repo(self).check(address=bad)
            self.assertEqual(code, 2, out)
            self.assert_no_name(out)

    def test_the_parts_of_an_address(self):
        want = ([HOST, OWNER, REPO.lower()], 0)
        self.assertEqual(private_names.names_of(ADDRESS), want)
        self.assertEqual(private_names.names_of(f"  https://{HOST}/{OWNER}/{REPO}/ \n"), want)
        self.assertEqual(private_names.names_of(f"https://someone:secret@{HOST}:8443/{OWNER}/{REPO}.git?x=1"), want)
        # A two-letter owner would match ordinary words: it is skipped, and the run reports one part skipped.
        self.assertEqual(private_names.names_of(f"https://{HOST}/ab/{REPO}.git"), ([HOST, REPO.lower()], 1))


if __name__ == "__main__":
    unittest.main()
