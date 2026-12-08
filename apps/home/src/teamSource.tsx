import { useEffect, useState } from "react";
import type { TeamTips } from "./types";

export type TeamAction = "off" | "auto" | "sign_in" | "refresh" | "use_built_in" | "use_repo" | "choose_folder";

/**
 * Settings > Team tips: where the lines come from (Imran 2026-12-02). The repo built into AIQ (its address is never
 * shown), another repo the person types, or a folder picked in the Windows folder picker. Hidden while team tips are
 * off: "Use again" comes first.
 */
export function TeamSource({ t, busy, run }: { t: TeamTips; busy: boolean; run: (a: TeamAction, value?: string) => void }) {
  const [kind, setKind] = useState(t.source);
  const [repo, setRepo] = useState(t.chosen_repo ?? "");
  useEffect(() => setKind(t.source), [t.source]);
  useEffect(() => setRepo(t.chosen_repo ?? ""), [t.chosen_repo]);
  if (t.state === "off") return null;
  const repoOk = /^https:\/\/[^\s/@]+\/\S+$/.test(repo.trim());
  return (
    <fieldset className="group" style={{ border: 0, padding: 0, margin: "var(--s3) 0 0" }} disabled={busy}>
      <legend style={{ padding: 0, marginBottom: "var(--s2)" }}>Where they come from</legend>
      {t.repo && (
        <label className="opt">
          <input
            type="radio"
            name="tsrc"
            checked={kind === "built_in"}
            onChange={() => {
              setKind("built_in");
              run("use_built_in");
            }}
          />
          <span>
            Your team's repo <span className="meta">· built into this AIQ, checked every hour</span>
          </span>
        </label>
      )}
      <label className="opt">
        <input type="radio" name="tsrc" checked={kind === "repo"} onChange={() => setKind("repo")} />
        <span>{t.repo ? "Another repo" : "A repo"}</span>
      </label>
      {kind === "repo" && (
        <form
          className="row"
          style={{ marginLeft: 28, gap: "var(--s2)" }}
          onSubmit={(e) => {
            e.preventDefault();
            if (repoOk) run("use_repo", repo.trim());
          }}
        >
          <input
            className="input"
            style={{ flex: 1, minWidth: 0 }}
            aria-label="Repo address"
            aria-describedby="tsrc-repo-hint"
            placeholder="https://github.com/your-team/team-tips.git"
            value={repo}
            onChange={(e) => setRepo(e.target.value)}
          />
          <button className="btn pri" type="submit" disabled={!repoOk || repo.trim() === t.chosen_repo}>
            Use this repo
          </button>
        </form>
      )}
      {kind === "repo" && (
        <span className="meta" id="tsrc-repo-hint" style={{ marginLeft: 28 }}>
          An https address, without a user name or password. Git signs you in.
        </span>
      )}
      <label className="opt">
        <input type="radio" name="tsrc" checked={kind === "folder"} onChange={() => setKind("folder")} />
        <span>A folder on this computer</span>
      </label>
      {kind === "folder" && (
        <div className="row" style={{ marginLeft: 28, gap: "var(--s2)" }}>
          <span className="grow" style={{ overflowWrap: "anywhere" }}>
            {t.folder ?? <span className="meta">No folder chosen</span>}
          </span>
          <button className="btn" type="button" onClick={() => run("choose_folder")}>
            {t.folder ? "Change folder…" : "Choose folder…"}
          </button>
        </div>
      )}
      <span className="meta">AIQ reads only team-tips.toml. A file AIQ finds by itself is never used.</span>
    </fieldset>
  );
}
