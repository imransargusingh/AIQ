-- Schema v15 (a live turn's actions in full; expand only).
-- Until v14 a live turn kept counts and tool names only, while an imported turn kept its commands and file names
-- (`import_event.actions`). So "Found for you" could draft a skill from commands only for sessions from before AIQ
-- was installed, and its drafts for recent sessions were generic steps (Imran 2026-12-15: "exceptionally
-- underwhelming"). Measured on his store that day: 510 of 1,014 tasks had command text, almost none of the last 60
-- days. Proposed to Imran on a card (2026-12-15): keep the same summary for live turns, on this computer and the person's own
-- computers (sync), never sent anywhere else; it goes with the rest of the store (`aiq forget --all`).
-- Same shape as `import_event.actions` (`ActionSummary`): commands with secrets removed, each cut to 200 bytes, at
-- most 30, and at most 50 file names. NULL: a turn stored before v15, or not recorded.
ALTER TABLE turn_action ADD COLUMN actions TEXT;
