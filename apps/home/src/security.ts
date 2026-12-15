// What AIQ says about Windows Security (design windows-security-note, Imran 2026-12-15 "Build all five places"): the
// Home note and the "What this means" explanation, written once here from `aiq security --json`. It says what
// happened, what it affected and the person's choices, and asks nothing of anyone else: there is no follow-up with
// IT (Imran 2026-12-15). Accurate, not reassuring beyond the facts: the files line shows only when the update check
// compared AIQ's files with the release on GitHub.
import { day } from "./format";
import type { WindowsSecurity } from "./types";

/** The newest event the person dismissed the note for (UTC ms). A newer block shows the note again. */
export const DISMISSED = "aiq.securityNoteDismissed";

const times = (n: number) => (n === 1 ? "once" : `${n.toLocaleString("en-GB")} times`);

export interface Note {
  head: string;
  sub: string;
}

/** Home's note, or null: nothing read, nothing in the last 7 days, or dismissed since the newest event. */
export function note(r: WindowsSecurity | null, dismissedMs: number): Note | null {
  if (!r || !r.read || r.blocked + r.flagged === 0 || (r.newest_ms ?? 0) <= dismissedMs) return null;
  const head =
    r.blocked > 0
      ? `Windows Security stopped part of AIQ ${times(r.blocked + r.flagged)} in the last 7 days`
      : `Windows Security flagged an AIQ file ${times(r.flagged)} in the last 7 days`;
  const lead = r.prompts_arrived === true ? "Your prompts all arrived. " : r.prompts_arrived === false ? "Some prompts didn't arrive; the prompt check says which. " : "";
  return { head, sub: `${lead}Here's what the message means and your choices.` };
}

export type Mark = "ok" | "next" | "no" | "warn";
export interface Choice {
  mark: Mark;
  lead: string;
  rest: string;
}
export interface Explain {
  title: string;
  happened: string;
  affected: string;
  files: { mark: Mark; text: string } | null;
  choices: Choice[];
}

const KEEP_ON: Choice = { mark: "no", lead: "Don't turn off Windows Security", rest: " or its rules to make AIQ work." };

/** The explanation, from the same report. With nothing read it still explains both messages in general. */
export function explain(r: WindowsSecurity | null, offsetMin: number): Explain {
  const blocked = r?.blocked ?? 0;
  const flagged = r?.flagged ?? 0;
  const av = flagged > 0 && blocked === 0;
  const title = av ? "Why Windows Security flagged AIQ" : `Why Windows showed "Risky action blocked"`;
  const happened = av
    ? "Windows Security's antivirus flagged an AIQ file as unwanted software. AIQ isn't code-signed, and each update brings new files Windows hasn't seen before, which makes this more likely."
    : "A Windows Security rule on this computer, usually set by your IT team, stops new programs it doesn't know yet when a script or command window starts them. AIQ isn't code-signed, and each update brings a new copy of AIQ, so Windows hasn't seen it before.";
  const parts: string[] = [];
  if (r?.read && blocked + flagged > 0) {
    const since = r.first_ms !== null ? ` since ${day(r.first_ms, offsetMin)}` : "";
    if (blocked > 0) parts.push(`Windows stopped AIQ ${times(blocked)}${since}.`);
    if (flagged > 0) parts.push(`It flagged an AIQ file ${times(flagged)}${blocked > 0 ? "" : since}.`);
    if (r.home_flagged_ms !== null) parts.push("That file was AIQ Home, so it may not open until it's allowed.");
    if (r.prompts_arrived === true) parts.push("Your prompts all arrived.");
    if (r.prompts_arrived === false) parts.push("Some prompts didn't arrive; the prompt check says which.");
    parts.push("Nothing outside AIQ was changed.");
  } else {
    parts.push("Windows Security hasn't stopped AIQ in the last 7 days.");
  }
  const v = r?.files.version ?? "";
  const files =
    r?.files.state === "match"
      ? { mark: "ok" as const, text: `The AIQ files on this computer match AIQ ${v} as published on GitHub.` }
      : r?.files.state === "differ"
        ? { mark: "warn" as const, text: `The AIQ files on this computer don't match AIQ ${v} as published on GitHub. Install AIQ again from its install page to replace them.` }
        : null;
  const choices: Choice[] = av
    ? [
        { mark: "ok", lead: "Not sure? Leave it as Windows Security set it.", rest: " The rest of AIQ keeps saving your prompts." },
        {
          mark: "next",
          lead: "If you trust it, allow it",
          rest: ` in Windows Security, Protection history.${files?.mark === "ok" ? " The check above shows the file is the one AIQ published." : ""} Some computers need an administrator for this.`,
        },
        { mark: "next", lead: "Report it to Microsoft as a mistake", rest: " at microsoft.com/wdsi/filesubmission. If they agree, Windows stops flagging that file." },
        KEEP_ON,
      ]
    : [
        { mark: "ok", lead: "Nothing to do.", rest: " AIQ keeps working. A stopped start can mean a tip doesn't show, and AIQ tells you if a prompt goes missing." },
        KEEP_ON,
      ];
  return { title, happened, affected: parts.join(" "), files, choices };
}

/** Every sentence the explanation shows, for the wording tests. */
export const sentences = (e: Explain) => [e.happened, e.affected, e.files?.text ?? "", ...e.choices.map((c) => c.lead + c.rest)].join(" ");

