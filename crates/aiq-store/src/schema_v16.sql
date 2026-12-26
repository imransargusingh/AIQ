-- Schema v16 (the agent's own turns in a person's session; expand only).
-- A turn the tool or the agent started in a session a person runs (a sub-agent's "finished" notice, autopilot's
-- nudge, a scheduled prompt) is left out of every count and stored nowhere (rules TOOL, WRAP, FAST and the log's own
-- record). So Right now closed the person's task one idle gap after their last typed turn ended, while the agent was
-- still working on it (Imran 2026-12-26: "nothing in progress" while all three Devboxes ran Copilot CLI work; the
-- laptop store held SJZWD's last typed turn end at 12-25 03:50Z and only sub-agent set-asides after it).
-- fact: one row is exactly one event AIQ left out as not typed in a session it records (the person's session). No
-- text: the time, the event kind and the rule's reason only. Right now reads the newest per session to keep that task
-- open as "agent working"; nothing counts it as the person's turn.
CREATE TABLE agent_activity (
  surface TEXT NOT NULL,
  surface_session_id TEXT NOT NULL,
  ts_utc_ms INTEGER NOT NULL,                            -- the event's own time
  kind TEXT NOT NULL CHECK (kind IN ('prompt', 'stop')),
  reason TEXT NOT NULL,                                  -- the rule that left it out (not-typed, ...)
  computer TEXT,                                         -- sync: the other computer it came from; NULL = this one
  PRIMARY KEY (surface, surface_session_id, ts_utc_ms, kind)
);

CREATE TRIGGER agent_activity_no_update BEFORE UPDATE ON agent_activity BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER sync_out_agent_activity AFTER INSERT ON agent_activity WHEN NEW.computer IS NULL BEGIN INSERT INTO sync_outbox (tbl, row_id) VALUES ('agent_activity', NEW.rowid); END;
