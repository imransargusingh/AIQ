-- Schema v14 (which Copilot client ran a session, DC-166; expand only).
-- One Copilot runtime serves several apps, and each names itself in the session's `workspace.yaml` (`client_name`):
-- github/cli (Copilot CLI), github/autopilot (the GitHub Copilot app), vscode-agent-host (VS Code Agents), vscode.
-- Measured on the laptop 2026-12-04 over 6,725 sessions: 6,202 github/cli, 150 vscode-agent-host, 60 github/autopilot,
-- 1 vscode. The surface stays the hook's (`copilot-cli`, `vscode`): tips, status line and analysis all run through it.
-- The client is a fact about the session, recorded once when the session is first stored, verbatim as Copilot wrote
-- it; Home derives the name it shows. NULL: not recorded (a session stored before v14, another tool, or no file).
ALTER TABLE surface_session ADD COLUMN client TEXT;
ALTER TABLE import_session ADD COLUMN client TEXT;
