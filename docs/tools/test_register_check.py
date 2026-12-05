"""The register check's own tests: each rule on a small register, clean and then with one fault planted.

Run: python3 -m unittest discover -s docs/tools -p "test_*.py"
"""
import unittest

import register_check as rc

CLEAN = """\
# Register

## Open promises

| Row | Entry | What is open | It fires when |
|---|---|---|---|
| P-1 | DC-001 | The second reader is not swept | a second reader ships |
| P-2 | DC-001, DC-002 | No test on a real drive | a sync folder is on a drive link |

### DC-001 — A first class
- **Signature:** something went wrong, and the log said "not covered" about it.
- **Why it survives:** the tests used one shape.
- **Sweep:** the first reader. Not swept: the second reader. `open(P-1)`
- **Measured:** the drive link is not measured
  on a real drive. `open(P-2)`
- **Control:** `a_test_that_exists_here` in `crates/x/tests/one.rs`, and `one_that_the_register_cuts_sho…`.
  Also `a_name_broken_at_the_
  line_end`, `mod_a::the_test_in_a_module` and `tests/one.rs`.

### DC-002 — A second class
- **Signature:** another thing.
- **Why it survived:** nobody looked.
- **Control (tests):** `a_test_that_exists_here`. The old path is left as is. `accepted(a report line, not a switch)`
- **Not covered:** a real drive. `open(P-2)` The other half was not checked. `closed(DC-001)` The rest is
  unmeasured. `closed(#12)`
"""

WORDS = {
    "a_test_that_exists_here", "one_that_the_register_cuts_short_in_its_text", "a_name_broken_at_the_line_end",
    "the_test_in_a_module",
}
PATHS = {"crates/x/tests/one.rs", "x/tests/one.rs", "tests/one.rs"}


def check(text: str) -> rc.Result:
    return rc.check(text, WORDS.__contains__, lambda name: any(w.startswith(name) for w in WORDS), PATHS.__contains__)


class RegisterCheck(unittest.TestCase):
    def findings(self, text: str, count: int, *parts: str) -> None:
        """`text` gives exactly `count` findings, and one of them holds every part."""
        found = check(text).findings
        self.assertEqual(len(found), count, found)
        self.assertTrue(any(all(part in f for part in parts) for f in found), (parts, found))

    def planted(self, old: str, new: str) -> str:
        self.assertEqual(CLEAN.count(old), 1, f"the plant's anchor must be in the clean register once: {old!r}")
        return CLEAN.replace(old, new)

    def test_the_clean_register_has_no_finding_and_every_rule_read_something(self):
        r = check(CLEAN)
        self.assertEqual(r.findings, [])
        self.assertEqual(r.counts, {"entries": 2, "promises": 6, "markers": 6, "names": 5, "paths": 2, "rows": 2})

    def test_an_id_that_heads_two_entries(self):
        text = self.planted("### DC-002 — A second class", "### DC-001 — A second class")
        self.assertTrue(any("already heads the entry at line 10" in f for f in check(text).findings))

    def test_an_entry_without_one_of_the_three_fields(self):
        self.findings(self.planted("- **Signature:** another thing.\n", ""), 1, "DC-002", "no Signature field")
        self.findings(self.planted("- **Why it survived:** nobody looked.\n", ""), 1, "DC-002", 'no "Why it survives"')
        text = self.planted("- **Control (tests):** `a_test_that_exists_here`.", "- **Sweep:** `a_test_that_exists_here`.")
        self.findings(text, 1, "DC-002", "no Control field")

    def test_a_control_that_names_a_test_that_is_gone(self):
        text = self.planted("`mod_a::the_test_in_a_module`", "`mod_a::the_test_that_was_renamed`")
        self.findings(text, 1, "DC-001", "`mod_a::the_test_that_was_renamed`", "no code")
        # A name the register cuts short still has to begin a real name.
        text = self.planted("`one_that_the_register_cuts_sho…`", "`one_that_nobody_has_any_mo…`")
        self.findings(text, 1, "no code")
        # A whole name is not satisfied by a longer one that begins with it.
        self.findings(self.planted("`a_test_that_exists_here` in", "`a_test_that_exists` in"), 1, "`a_test_that_exists`")
        # A constant is a name too. One capital word is not: it is a key, a flag or a word of the text.
        self.findings(self.planted("`a_test_that_exists_here` in", "`mod_a::A_LIMIT_MS` in"), 1, "`mod_a::A_LIMIT_MS`", "no code")
        self.assertEqual(check(self.planted("`a_test_that_exists_here` in", "`STOP` in")).findings, [])

    def test_a_control_that_names_a_file_that_is_gone(self):
        self.findings(self.planted("`crates/x/tests/one.rs`", "`crates/x/tests/two.rs`"), 1, "DC-001", "no such file")
        self.findings(self.planted("and `tests/one.rs`", "and `tests/two.rs`"), 1, "`tests/two.rs`", "no such file")

    def test_names_outside_a_control_are_history_and_not_checked(self):
        text = self.planted("the tests used one shape.", "the tests used `a_shape_that_is_gone` in `crates/old/gone.rs`.")
        self.assertEqual(check(text).findings, [])

    def test_a_promise_with_no_marker(self):
        text = self.planted("is left as is. `accepted(a report line, not a switch)`", "is left as is.")
        self.findings(text, 1, "DC-002", '"left as is" with no marker')
        # The row loses its only pointer too.
        text = self.planted("the second reader. `open(P-1)`", "the second reader.")
        self.findings(text, 2, "DC-001", '"Not swept" with no marker')
        self.findings(text, 2, "P-1", "no entry points at this row")

    def test_every_wording_is_a_promise(self):
        # Written out again here: a wording taken off the check's list fails this test.
        wordings = (
            "not covered", "left as is", "left as a next step", "next step if", "follow-up if", "not measured",
            "unmeasured", "not checked", "not swept", "not walked", "not changed", "not fixed", "was not read",
            "were not read", "followed up separately", "none automated", "measured next", "not built yet",
            "only for now", "honest limit", "still open", "assume:",
        )
        self.assertEqual(sorted(rc.WORDINGS), sorted(wordings))
        for wording in wordings:
            text = self.planted("- **Signature:** another thing.", f"- **Signature:** another thing, {wording} here.")
            self.findings(text, 1, "DC-002", f'"{wording}" with no marker')

    def test_a_wording_wrapped_over_two_lines_is_a_promise(self):
        text = self.planted("- **Signature:** another thing.", "- **Signature:** another thing, which was not\n  checked.")
        self.findings(text, 1, ":21: DC-002", '"not checked" with no marker')

    def test_a_wording_inside_a_longer_word_is_not_a_promise(self):
        text = self.planted("- **Signature:** another thing.", "- **Signature:** the stream was not readable, and stayed unmeasuredly so.")
        self.assertEqual(check(text).findings, [])

    def test_a_promise_in_quotation_marks_or_in_a_marker_is_a_mention(self):
        self.assertEqual(check(CLEAN).findings, [])  # DC-001's Signature quotes "not covered"
        text = self.planted("`accepted(a report line, not a switch)`", "`accepted(not measured, and no need to)`")
        self.assertEqual(check(text).findings, [])

    def test_a_marker_belongs_to_the_sentence_it_follows(self):
        # In the next field: too late.
        text = self.planted(
            "is left as is. `accepted(a report line, not a switch)`\n- **Not covered:** a real drive.",
            "is left as is.\n- **Not covered:** `accepted(a report line, not a switch)` a real drive.",
        )
        self.findings(text, 1, "DC-002", '"left as is" with no marker')
        # In the same field, further away than a sentence or two.
        far = "The second reader is long. " * 14
        text = self.planted("the second reader. `open(P-1)`", f"the second reader. {far}`open(P-1)`")
        self.findings(text, 1, '"Not swept" with no marker')
        # Before the promise: that marker is another sentence's.
        text = self.planted("Not swept: the second reader. `open(P-1)`", "`open(P-1)` Not swept: the second reader.")
        self.findings(text, 1, '"Not swept" with no marker')

    def test_a_marker_that_names_nothing(self):
        # The row it used to name loses that entry too.
        text = self.planted("on a real drive. `open(P-2)`", "on a real drive. `open(P-9)`")
        self.findings(text, 2, "DC-001", "`open(P-9)` names a row that is not in the Open promises table")
        text = self.planted("`closed(DC-001)`", "`closed(DC-777)`")
        self.findings(text, 1, "DC-002", "`closed(DC-777)` names an entry that does not exist")

    def test_a_row_that_no_entry_points_at(self):
        row = "| P-3 | DC-002 | A promise somebody closed in the text only | never |\n"
        self.findings(self.planted("\n### DC-001", row + "\n### DC-001"), 1, "P-3", "no entry points at this row")

    def test_a_row_whose_entry_cell_and_markers_differ(self):
        self.findings(self.planted("| P-1 | DC-001 |", "| P-1 | DC-002 |"), 1, "P-1", "['DC-002']", "['DC-001']")
        self.findings(self.planted("| P-2 | DC-001, DC-002 |", "| P-2 | DC-001 |"), 1, "P-2", "['DC-001', 'DC-002']")

    def test_a_row_id_used_twice(self):
        row = "| P-1 | DC-001 | The same id again | never |\n"
        self.findings(self.planted("\n### DC-001", row + "\n### DC-001"), 1, "P-1", "twice")

    def test_a_finding_names_the_file_the_line_and_the_entry(self):
        found = check(self.planted("`closed(DC-001)`", "`closed(DC-777)`")).findings
        self.assertTrue(found[0].startswith("docs/lessons/defect-classes.md:24: DC-002: "), found)

    def test_a_short_read_is_a_finding(self):
        # A layout change that hides the entries from the reader must not pass as "nothing found".
        short = rc.short_reads(check(CLEAN).counts)
        self.assertEqual(len(short), len(rc.FLOOR), short)
        self.assertIn("read only 2 entries", short[0])
        self.assertEqual(rc.short_reads(dict(rc.FLOOR)), [])
        # A table that is not read at all needs no floor of its own: every `open(P-n)` then names no row.
        text = CLEAN.replace("| P-1 |", "| Q-1 |").replace("| P-2 |", "| Q-2 |")
        self.findings(text, 3, "`open(P-1)` names a row that is not in the Open promises table")


if __name__ == "__main__":
    unittest.main()
