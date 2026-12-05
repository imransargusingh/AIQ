#!/usr/bin/env python3
"""Check that the defect register keeps its own promises.

Usage:
    python3 docs/tools/register_check.py    # exit 0 when clean; exit 1 with one line for each finding

The register (docs/lessons/defect-classes.md) is prose that later work relies on. This check reads it and
fails when (DC-179; test-gap review R1-1, 2026-12-04):
    1. an id heads two entries;
    2. an entry has no Signature, no "Why it survives" or no Control;
    3. a Control names a test or a file that is no longer in the repository;
    4. a sentence says that something is knowingly left open (PROMISE holds the wordings) and no marker follows
       it: `open(P-n)` for a row of the "Open promises" table, `closed(DC-n)` or `closed(#pr)` for what closed
       it, or `accepted(reason)` for a limit that stays;
    5. a marker names a row or an entry that does not exist, a row is named by no marker, or a row's Entry cell
       and the entries that point at the row differ.
It also fails when it read less than a whole register (FLOOR), so a change to the register's layout cannot
turn it into a check of nothing.

CI (.github/workflows/register.yml) runs it on every pull request, with no path list: the tests and files it
looks for are in every folder. Its own tests are docs/tools/test_register_check.py (stdlib only, like this).
"""
import bisect
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
REGISTER = "docs/lessons/defect-classes.md"

# The wordings that say "known, and left open". A new wording that escaped this list is added here.
WORDINGS = (
    "not covered", "left as is", "left as a next step", "next step if", "follow-up if", "not measured", "unmeasured",
    "not checked", "not swept", "not walked", "not changed", "not fixed", "was not read", "were not read",
    "followed up separately", "none automated", "measured next", "not built yet", "only for now", "honest limit",
    "still open", "assume:",
)


def wording(w: str) -> str:
    """Whole words only ("was not read" is not in "was not readable"). The register may wrap a wording over two lines."""
    return r"(?<!\w)" + re.escape(w).replace(r"\ ", r"\s+") + (r"(?!\w)" if w[-1].isalnum() else "")


PROMISE = re.compile("|".join(wording(w) for w in WORDINGS), re.I)
MARKER = re.compile(r"`open\((P-\d+)\)`|`closed\((DC-\d+|#\d+)\)`|`accepted\(([^)`]+)\)`")
# A marker belongs to the sentence it follows: this many characters at most, in the same field.
MARKER_WITHIN = 350
HEADING = re.compile(r"^### (DC-\d+) ")
FIELD = re.compile(r"^- \*\*([^*]+?):?\*\*")
ROW = re.compile(r"^\| *(P-\d+) *\|([^|]*)\|")
CODE_SPAN = re.compile(r"`([^`]+)`")
# A quotation is read on one line. One that wraps is not seen as a quotation, so a wording in it asks for a marker:
# a false alarm, where pairing quotation marks across lines could hide a promise.
QUOTED = re.compile(r'"[^"\n]*"|“[^”\n]*”')
# A name the code must still have: a test or function (three words or more), or a constant (two or more).
CODE_NAME = re.compile(r"[a-z][a-z0-9]*(?:_[a-z0-9]+){2,}|[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+")
FILE_PATH = re.compile(
    r"[\w.@-]+(?:/[\w.@-]+)+\.(?:rs|ts|tsx|ps1|py|yml|yaml|toml|json|jsonl|cmd|js|mjs|sql|sh|md|html|css|txt)"
)
WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
# Where a Control's names are looked for: code, tests, scripts and workflows. Not the docs, which repeat them.
CODE = (".rs", ".ts", ".tsx", ".js", ".mjs", ".py", ".ps1", ".cmd", ".sh", ".sql", ".toml", ".json", ".jsonl",
        ".yml", ".yaml")
# What a whole register holds today (2026-12-05: 132, 67, 83, 302, 35), rounded down. A read below any of these
# fails. The rows of the table have no floor: closing them is the aim, and a table that is not read at all leaves
# every `open(P-n)` naming no row.
FLOOR = {"entries": 120, "promises": 55, "markers": 65, "names": 250, "paths": 20}


@dataclass
class Block:
    """One field of an entry (`- **Sweep:** ...` to the line before the next field)."""

    entry: str
    name: str
    line: int
    text: str


@dataclass
class Result:
    findings: list[str] = field(default_factory=list)
    counts: dict[str, int] = field(default_factory=lambda: dict.fromkeys((*FLOOR, "rows"), 0))


def blocks(lines: list[str]) -> tuple[list[tuple[str, int]], list[Block], dict[str, tuple[int, list[str]]]]:
    """The entry headings (id, line), every field of every entry, and the open-promise rows (id -> line, entries)."""
    headings, out, rows = [], [], {}
    entry, current = None, None
    for n, line in enumerate(lines, 1):
        head = HEADING.match(line)
        if head:
            entry, current = head.group(1), None
            headings.append((entry, n))
            continue
        if entry is None:
            row = ROW.match(line)
            if row:
                rows.setdefault(row.group(1), (n, re.findall(r"DC-\d+", row.group(2))))
                if rows[row.group(1)][0] != n:
                    rows[row.group(1)] = (n, ["twice"])
            continue
        start = FIELD.match(line)
        if start or current is None:
            current = Block(entry, start.group(1) if start else "", n, line)
            out.append(current)
        else:
            current.text += "\n" + line
    return headings, out, rows


def line_of(block: Block, offset: int) -> int:
    return block.line + block.text.count("\n", 0, offset)


def check(text: str, has_word, has_prefix, has_path) -> Result:
    """Every rule, on the register's text. The three functions answer for the repository: is this exact name in
    the code, does a name in the code start with this, is this a file (whole path or its end)."""
    r = Result()
    lines = text.split("\n")
    headings, fields, rows = blocks(lines)
    r.counts["entries"], r.counts["rows"] = len(headings), len(rows)

    def find(line: int, entry: str, what: str):
        r.findings.append(f"{REGISTER}:{line}: {entry}: {what}")

    seen = {}
    for entry, n in headings:
        if entry in seen:
            find(n, entry, f"this id already heads the entry at line {seen[entry]}")
        seen.setdefault(entry, n)
    for row, (n, entries) in rows.items():
        if entries == ["twice"]:
            find(n, row, "this row id is in the table twice")

    by_entry: dict[str, list[Block]] = {}
    for b in fields:
        by_entry.setdefault(b.entry, []).append(b)
    for entry, n in seen.items():
        names = [b.name for b in by_entry.get(entry, [])]
        for need, ok in (
            ("Signature", any(x.startswith("Signature") for x in names)),
            ('"Why it survives"', any(x.startswith("Why it surviv") for x in names)),
            ("Control", any("ontrol" in x for x in names)),
        ):
            if not ok:
                find(n, entry, f"no {need} field")

    pointed: dict[str, set[str]] = {}
    for b in fields:
        if "ontrol" in b.name:
            for span in CODE_SPAN.finditer(b.text):
                token = re.sub(r"\s*\n\s*", "", span.group(1))
                name = token.removesuffix("()").split("::")[-1]
                cut = name.endswith(("…", "..."))
                name = name.rstrip("….")
                at = line_of(b, span.start())
                if CODE_NAME.fullmatch(name):
                    r.counts["names"] += 1
                    if not (has_prefix(name) if cut else has_word(name)):
                        find(at, b.entry, f"the Control names `{token}`, and no code in the repository has it")
                elif FILE_PATH.fullmatch(token.split("::")[0]):
                    r.counts["paths"] += 1
                    if not has_path(token.split("::")[0]):
                        find(at, b.entry, f"the Control names the file `{token}`, and the repository has no such file")
        markers = list(MARKER.finditer(b.text))
        r.counts["markers"] += len(markers)
        for m in markers:
            row, closer = m.group(1), m.group(2)
            if row:
                pointed.setdefault(row, set()).add(b.entry)
                if row not in rows:
                    find(line_of(b, m.start()), b.entry, f"`open({row})` names a row that is not in the Open promises table")
            elif closer and closer.startswith("DC-") and closer not in seen:
                find(line_of(b, m.start()), b.entry, f"`closed({closer})` names an entry that does not exist")
        # A phrase inside a marker's own reason or inside quotation marks is a mention, not a promise.
        bare = MARKER.sub(lambda m: " " * len(m.group(0)), b.text)
        bare = QUOTED.sub(lambda m: " " * len(m.group(0)), bare)
        for p in PROMISE.finditer(bare):
            r.counts["promises"] += 1
            if not any(0 <= m.start() - p.end() <= MARKER_WITHIN for m in markers):
                find(
                    line_of(b, p.start()),
                    b.entry,
                    f'"{" ".join(p.group(0).split())}" with no marker after it. Add `open(P-n)` and a row in the Open promises '
                    "table, `closed(DC-n)` or `closed(#pr)`, or `accepted(reason)`",
                )

    for row, (n, entries) in rows.items():
        if entries == ["twice"]:
            continue
        users = pointed.get(row, set())
        if not users:
            find(n, row, "no entry points at this row with `open(...)`: close the row or mark the promise")
        elif users != set(entries):
            find(n, row, f"the Entry cell says {sorted(entries)}, the markers are in {sorted(users)}")
    return r


def short_reads(counts: dict[str, int]) -> list[str]:
    return [
        f"{REGISTER}: read only {counts[what]} {what} (a whole register has {floor} or more)"
        for what, floor in FLOOR.items()
        if counts[what] < floor
    ]


def repository() -> tuple[set[str], list[str], set[str]]:
    """The words of the code, the same sorted (for a name the register cuts short), and every path with its ends."""
    listed = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard"],
        cwd=REPO, check=True, capture_output=True, text=True,
    ).stdout.splitlines()
    words: set[str] = set()
    paths: set[str] = set()
    for rel in listed:
        parts = rel.split("/")
        paths.update("/".join(parts[i:]) for i in range(len(parts) - 1))
        in_docs = parts[0] == "docs" and parts[1] not in ("tools", "investigations")
        if rel.endswith(CODE) and not in_docs:
            p = REPO / rel
            if p.is_file() and p.stat().st_size < 2_000_000:
                words.update(WORD.findall(p.read_text(encoding="utf-8", errors="ignore")))
    return words, sorted(words), paths


def main() -> int:
    words, ordered, paths = repository()

    def has_prefix(name: str) -> bool:
        i = bisect.bisect_left(ordered, name)
        return i < len(ordered) and ordered[i].startswith(name)

    r = check((REPO / REGISTER).read_text(encoding="utf-8"), words.__contains__, has_prefix, paths.__contains__)
    r.findings += short_reads(r.counts)
    for f in r.findings:
        print(f)
    read = ", ".join(f"{n} {what}" for what, n in r.counts.items())
    print(f"{len(r.findings)} finding(s). Read: {read}.")
    return 1 if r.findings else 0


if __name__ == "__main__":
    sys.exit(main())
