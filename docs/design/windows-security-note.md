---
id: design-windows-security-note
title: "Design: explaining the Windows Security message"
type: design
status: accepted
owner: "Imran"
phase: "5"
tags: [design, defender, home, tray, install, docs]
links:
  - { to: design-prompt-check, rel: relates-to }
  - { to: design-code-signing, rel: relates-to }
review-by: 2027-06-15
summary: >-
  When Windows Security stops or flags AIQ, AIQ says so in plain words from a part that is still running: a note and
  a "What this means" explanation in Home, a tray notification when AIQ home itself was flagged, one line at the end
  of the install, and the same four answers on the install page and in README. It asks nothing of anyone.
---

# Explaining the Windows Security message

**Why.** People still see Windows Security messages about AIQ, and AIQ said almost nothing about them. AIQ isn't
code-signed (Imran 2026-12-04: signing is not an option), and each update brings new files, so no design can promise
zero messages. People need to know what happened and what their choices are, without being told more than the facts.
Imran chose "Build all five places" on 2026-12-15, after asking to drop the "Copy a note for IT" button: "there is
no action the user needs to take to follow up with IT".

## Two messages, two meanings

| Message | Source | What the person can do |
|---|---|---|
| "Risky action blocked" | Attack surface reduction rule C1DB55AB, event 1121 | Nothing. A rule set on the computer; it can't be allowed by the person. AIQ keeps working. |
| "Unwanted software" about an AIQ file | Antivirus, events 1116 (found) and 1117 (acted) | Leave it, or allow it in Protection history if they trust it, or report it to Microsoft as a mistake. |

Sources: Microsoft's ASR FAQ (exclusions are set by Group Policy or Intune) and "Protection history in the Windows
Security app" (Allow on device; "If you're not sure if the item is safe or not it's best to choose Quarantine").

## Where it shows

1. **Home note** (`securityNote.tsx`): an info-toned banner when Defender's log names AIQ in the last 7 days. Dismiss
   hides it until a newer event. Words in `security.ts`.
2. **"What this means"**: what happened, what it affected (counts since a day, whether prompts arrived, "Nothing
   outside AIQ was changed"), whether AIQ's files match the release, and the choices. One "Got it" button. Opens from
   the note, Settings > Updates and the prompt check's Windows Security row.
3. **Tray** (`aiq-tray::security_note`): when the antivirus flagged `aiq-home.exe`, once per detection, because AIQ
   home can't open to say it. A click, and the menu item "About the Windows Security message", open the install
   page's answers in the browser.
4. **Install**: one cyan line after "AIQ is installed." pointing to the answers.
5. **Install page and README**: "If Windows Security stops AIQ", the same four answers. README.txt in the zip links
   to them.

## Facts behind the words

- `aiq security --json` (crates/aiq/src/security.rs) reads Defender's Operational log through `wevtutil` (XML, so the
  times are UTC) for 1121, 1116 and 1117 naming `\.aiq\`. `aiq check` uses the same reader. An unread log says
  nothing, never "no blocks".
- **Files match the release.** Each release publishes `FILES-SHA256SUMS` (the SHA-256 of `aiq.exe`, `aiq-home.exe`
  and `aiq-statusline.exe`) beside `SHA256SUMS`, a separate file so `SHA256SUMS` keeps the one line every published
  updater reads. The update check, when AIQ is up to date, downloads it once per version from the same GitHub
  release and hashes the installed exes (`upgrade.ps1` Check-Files; never starts them). It writes
  `files-check.json`. Home says "match" or "don't match" only for the version running; otherwise it says nothing.
  Releases before this one have no file list, so they say nothing about it.
- "Your prompts all arrived" comes from the prompt check's own file, only when it is under 3 hours old.

## Not in it

- No IT note, no exclusion request, no diagnostics prompt (Imran 2026-12-15).
- No advice to turn off Windows Security or its rules; every surface says not to.
- Code signing stays ruled out (aiq-code-signing; docs/design/code-signing.md).
