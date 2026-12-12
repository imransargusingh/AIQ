/** What a store or core-start failure means for the person, from its error text (code and detail).
 * Whole-product review U (2026-12-01): every store failure said "Close other AIQ windows, then try again", and a core
 * that can never start ("newer than this aiq knows") said "It keeps trying". */
export interface Trouble {
  lead: string;
  advice: string;
}

export function storeTrouble(error: string): Trouble {
  const e = error.toLowerCase();
  if (/disk is full|not enough space|no space left/.test(e))
    return { lead: "Your disk is full, so AIQ can't save its data.", advice: "Free some space, then try again. Nothing was changed." };
  if (/newer than this aiq knows|aiq-store-migration/.test(e))
    return { lead: "AIQ can't read its data: a newer AIQ already updated it.", advice: "Install the newest AIQ again. Nothing was changed." };
  if (/locked|busy|being used by another process/.test(e))
    return { lead: "Another program is using AIQ's data right now.", advice: "Close other AIQ windows, then try again. Nothing was changed." };
  return { lead: "AIQ can't open its data right now.", advice: "Try again in a moment. Nothing was changed." };
}

/** A core that failed to start: its code only (`core-error`). A store it can't read is no reason to keep trying. */
export function coreTrouble(code: string | null): Trouble {
  if (code && /aiq-store-migration/i.test(code)) return storeTrouble(code);
  return { lead: "AIQ couldn't start.", advice: "It keeps trying." };
}
