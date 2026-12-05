-- Written by `aiq 0.1.45` (crates/aiq-store/tests/fixtures/stores/make.py). Store format 11. Made-up data.
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
CREATE TABLE card_decision (
  decision_id TEXT PRIMARY KEY,
  card_id TEXT NOT NULL,
  signal_id TEXT NOT NULL REFERENCES signal (signal_id),
  surface TEXT NOT NULL,
  surface_session_id TEXT NOT NULL,
  outcome TEXT NOT NULL CHECK (outcome IN ('show_ready', 'hold', 'drop')),
  reason_code TEXT NOT NULL,
  rule_id TEXT NOT NULL,
  pack_version TEXT NOT NULL,
  card_json TEXT NOT NULL,
  utc_ms INTEGER NOT NULL
);
CREATE TABLE card_delivery (
  card_id TEXT PRIMARY KEY,
  surface TEXT NOT NULL,
  surface_session_id TEXT NOT NULL,
  delivered_utc_ms INTEGER NOT NULL,
  local_offset_min INTEGER NOT NULL
);
CREATE TABLE card_open (
  open_id INTEGER PRIMARY KEY AUTOINCREMENT,
  card_id TEXT NOT NULL,
  surface TEXT NOT NULL,               -- where it was opened: cli, vscode
  utc_ms INTEGER NOT NULL
);
CREATE TABLE content (
  event_id TEXT PRIMARY KEY REFERENCES event (event_id),
  text TEXT NOT NULL
);
INSERT INTO "content" VALUES('01a24647-4ce4-76d3-9a49-71715fdaa4fb','Add input checks to the export command, case 1 (old-store-22)');
INSERT INTO "content" VALUES('01a24647-50d4-7780-a8a7-6bec0b5188c5','Add input checks to the export command, case 2 (old-store-23)');
INSERT INTO "content" VALUES('01a24647-54c6-76e7-812d-e087cc7575f4','Add input checks to the export command, case 3 (old-store-24)');
CREATE TABLE event (
  event_id TEXT PRIMARY KEY,           -- UUIDv7 from the client; idempotency key
  surface TEXT NOT NULL,
  surface_session_id TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('prompt', 'stop')),
  ts_utc_ms INTEGER NOT NULL,          -- client clock
  received_utc_ms INTEGER NOT NULL,    -- core clock
  prompt_id TEXT,
  trace_id TEXT,
  collector_version TEXT NOT NULL,
  prompt_chars INTEGER,                -- additive within one event only
  payload_meta TEXT NOT NULL,          -- JSON, non-content fields only
  FOREIGN KEY (surface, surface_session_id) REFERENCES surface_session (surface, surface_session_id)
);
INSERT INTO "event" VALUES('01a24647-4ce4-76d3-9a49-71715fdaa4fb','claude-code','seed-live','prompt',1796475407588,1796475407589,NULL,'33d21d4608ba4e9691b2f7ba852648d0','0.1.45',61,'{"hook_event":"UserPromptSubmit","chars":61,"has_text":true,"truncated":false,"file_mentions":0,"pasted":false,"folder":"/seed/live","secrets_removed":0}');
INSERT INTO "event" VALUES('01a24647-4ce7-737c-9044-dccf3aa9f178','claude-code','seed-live','stop',1796475407591,1796475407592,NULL,'2ffac49dda224760a213291e21ec6dff','0.1.45',NULL,'{"hook_event":"Stop","stop_hook_active":false}');
INSERT INTO "event" VALUES('01a24647-50d4-7780-a8a7-6bec0b5188c5','claude-code','seed-live','prompt',1796475408596,1796475408598,NULL,'2c37464260e349ee93a81bf437dfef2b','0.1.45',61,'{"hook_event":"UserPromptSubmit","chars":61,"has_text":true,"truncated":false,"file_mentions":0,"pasted":false,"folder":"/seed/live","secrets_removed":0}');
INSERT INTO "event" VALUES('01a24647-50d8-76f7-90ac-6270100acbfe','claude-code','seed-live','stop',1796475408600,1796475408601,NULL,'17d5e139c4284dce92fea5eb3a527c5e','0.1.45',NULL,'{"hook_event":"Stop","stop_hook_active":false}');
INSERT INTO "event" VALUES('01a24647-54c6-76e7-812d-e087cc7575f4','claude-code','seed-live','prompt',1796475409606,1796475409607,NULL,'977aa638ab404cbb909952537993f418','0.1.45',61,'{"hook_event":"UserPromptSubmit","chars":61,"has_text":true,"truncated":false,"file_mentions":0,"pasted":false,"folder":"/seed/live","secrets_removed":0}');
INSERT INTO "event" VALUES('01a24647-54c9-753d-b53e-619ba018d70f','claude-code','seed-live','stop',1796475409609,1796475409610,NULL,'72e1b80ca1394d71a9282f4149ab0209','0.1.45',NULL,'{"hook_event":"Stop","stop_hook_active":false}');
CREATE TABLE folder_rule (
  rule_id INTEGER PRIMARY KEY AUTOINCREMENT,
  folder TEXT NOT NULL,                -- normalized key (automated::folder_key)
  action TEXT NOT NULL CHECK (action IN ('set_aside', 'include')),
  reason TEXT NOT NULL,                -- burst, template, person
  source TEXT NOT NULL,                -- live, import, person
  utc_ms INTEGER NOT NULL
);
CREATE TABLE guidance_flag (
  flag_id INTEGER PRIMARY KEY AUTOINCREMENT,
  job TEXT NOT NULL,
  task_type TEXT NOT NULL,
  move TEXT NOT NULL,
  action TEXT NOT NULL CHECK (action IN ('flag', 'undo')),
  reason TEXT CHECK (reason IN ('evidence_wrong', 'not_useful', 'blocked', 'other')),
  note TEXT CHECK (length(note) <= 200),
  utc_ms INTEGER NOT NULL
);
CREATE TABLE import_event (
  tool TEXT NOT NULL,
  source_session_id TEXT NOT NULL,
  seq INTEGER NOT NULL,                 -- order within the session
  kind TEXT NOT NULL CHECK (kind IN ('prompt', 'stop')),
  ts_utc_ms INTEGER,
  text TEXT,                            -- prompt text (content; deleted only by the person)
  actions TEXT,                         -- stop only: JSON summary of the agent's tool calls in the turn
  PRIMARY KEY (tool, source_session_id, seq),
  FOREIGN KEY (tool, source_session_id) REFERENCES import_session (tool, source_session_id) ON DELETE CASCADE
);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-1',0,'prompt',1793362020000,'Fix the failing parser test in module 1 step 1, then run the tests (old-store-1)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-1',1,'stop',1793362020000,NULL,'{"tools":{"Edit":1},"files":["src/m1.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-1',2,'prompt',1793362440000,'Fix the failing parser test in module 1 step 2, then run the tests (old-store-2)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-1',3,'stop',1793362440000,NULL,'{"tools":{"Edit":1},"files":["src/m1.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-1',4,'prompt',1793362860000,'Fix the failing parser test in module 1 step 3, then run the tests (old-store-3)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-1',5,'stop',1793362860000,NULL,'{"tools":{"Edit":1},"files":["src/m1.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-2',0,'prompt',1793189220000,'Fix the failing parser test in module 2 step 1, then run the tests (old-store-4)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-2',1,'stop',1793189220000,NULL,'{"tools":{"Edit":1},"files":["src/m2.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-2',2,'prompt',1793189640000,'Fix the failing parser test in module 2 step 2, then run the tests (old-store-5)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-2',3,'stop',1793189640000,NULL,'{"tools":{"Edit":1},"files":["src/m2.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-2',4,'prompt',1793190060000,'Fix the failing parser test in module 2 step 3, then run the tests (old-store-6)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-2',5,'stop',1793190060000,NULL,'{"tools":{"Edit":1},"files":["src/m2.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-3',0,'prompt',1793016420000,'Fix the failing parser test in module 3 step 1, then run the tests (old-store-7)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-3',1,'stop',1793016420000,NULL,'{"tools":{"Edit":1},"files":["src/m3.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-3',2,'prompt',1793016840000,'Fix the failing parser test in module 3 step 2, then run the tests (old-store-8)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-3',3,'stop',1793016840000,NULL,'{"tools":{"Edit":1},"files":["src/m3.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-3',4,'prompt',1793017260000,'Fix the failing parser test in module 3 step 3, then run the tests (old-store-9)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-3',5,'stop',1793017260000,NULL,'{"tools":{"Edit":1},"files":["src/m3.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-4',0,'prompt',1792843620000,'Fix the failing parser test in module 4 step 1, then run the tests (old-store-10)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-4',1,'stop',1792843620000,NULL,'{"tools":{"Edit":1},"files":["src/m4.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-4',2,'prompt',1792844040000,'Fix the failing parser test in module 4 step 2, then run the tests (old-store-11)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-4',3,'stop',1792844040000,NULL,'{"tools":{"Edit":1},"files":["src/m4.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('claude-code','seed-claude-4',4,'prompt',1792844460000,'Fix the failing parser test in module 4 step 3, then run the tests (old-store-12)',NULL);
INSERT INTO "import_event" VALUES('claude-code','seed-claude-4',5,'stop',1792844460000,NULL,'{"tools":{"Edit":1},"files":["src/m4.rs"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-1',0,'prompt',1793275560000,'Write a short design note for feature 1 part 1 and list open questions (old-store-13)',NULL);
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-1',1,'stop',1793275560000,NULL,'{"tools":{"edit":1},"files":["notes.md"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-1',2,'prompt',1793275920000,'Write a short design note for feature 1 part 2 and list open questions (old-store-14)',NULL);
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-1',3,'stop',1793275920000,NULL,'{"tools":{"edit":1},"files":["notes.md"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-1',4,'prompt',1793276280000,'Write a short design note for feature 1 part 3 and list open questions (old-store-15)',NULL);
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-1',5,'stop',1793276280000,NULL,'{"tools":{"edit":1},"files":["notes.md"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-2',0,'prompt',1793102760000,'Write a short design note for feature 2 part 1 and list open questions (old-store-16)',NULL);
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-2',1,'stop',1793102760000,NULL,'{"tools":{"edit":1},"files":["notes.md"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-2',2,'prompt',1793103120000,'Write a short design note for feature 2 part 2 and list open questions (old-store-17)',NULL);
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-2',3,'stop',1793103120000,NULL,'{"tools":{"edit":1},"files":["notes.md"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-2',4,'prompt',1793103480000,'Write a short design note for feature 2 part 3 and list open questions (old-store-18)',NULL);
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-2',5,'stop',1793103480000,NULL,'{"tools":{"edit":1},"files":["notes.md"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-3',0,'prompt',1792929960000,'Write a short design note for feature 3 part 1 and list open questions (old-store-19)',NULL);
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-3',1,'stop',1792929960000,NULL,'{"tools":{"edit":1},"files":["notes.md"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-3',2,'prompt',1792930320000,'Write a short design note for feature 3 part 2 and list open questions (old-store-20)',NULL);
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-3',3,'stop',1792930320000,NULL,'{"tools":{"edit":1},"files":["notes.md"],"commands":[],"subagents":0,"steps":"e"}');
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-3',4,'prompt',1792930680000,'Write a short design note for feature 3 part 3 and list open questions (old-store-21)',NULL);
INSERT INTO "import_event" VALUES('copilot-cli','seed-copilot-3',5,'stop',1792930680000,NULL,'{"tools":{"edit":1},"files":["notes.md"],"commands":[],"subagents":0,"steps":"e"}');
CREATE TABLE import_run (
  run_id TEXT PRIMARY KEY,
  started_utc_ms INTEGER NOT NULL,
  finished_utc_ms INTEGER NOT NULL,
  found INTEGER NOT NULL,
  imported INTEGER NOT NULL,
  automated INTEGER NOT NULL,
  unchanged INTEGER NOT NULL,
  errors INTEGER NOT NULL,
  aiq_version TEXT NOT NULL
);
INSERT INTO "import_run" VALUES('01a24647-4c02-72a1-b2d8-90a377848d66',1796475407360,1796475407363,7,7,0,0,0,'0.1.45');
CREATE TABLE import_session (
  tool TEXT NOT NULL CHECK (tool IN ('claude-code', 'copilot-cli')),
  source_session_id TEXT NOT NULL,
  source_mtime_ms INTEGER NOT NULL,     -- re-read when the source file changed since
  run_id TEXT NOT NULL,
  folder TEXT NOT NULL,                 -- working folder the session ran in
  started_utc_ms INTEGER,
  human_turns INTEGER NOT NULL,         -- non-additive per session
  non_interactive INTEGER,              -- 1 when the tool marked a non-interactive start; NULL when unknown
  template_key INTEGER,                 -- stable hash of the normalised first prompt; NULL when empty
  outcome TEXT NOT NULL CHECK (outcome IN ('imported', 'automated', 'error')),
  why TEXT NOT NULL,                    -- automated-rule signals (NI,T,B,F) or error code; '' when imported
  PRIMARY KEY (tool, source_session_id)
);
INSERT INTO "import_session" VALUES('claude-code','seed-claude-1',1796475407122,'01a24647-4c02-72a1-b2d8-90a377848d66','/seed/claude-1',1793362020000,3,0,-7494495038492167887,'imported','');
INSERT INTO "import_session" VALUES('claude-code','seed-claude-2',1796475407122,'01a24647-4c02-72a1-b2d8-90a377848d66','/seed/claude-2',1793189220000,3,0,-7494495038492167887,'imported','');
INSERT INTO "import_session" VALUES('claude-code','seed-claude-3',1796475407122,'01a24647-4c02-72a1-b2d8-90a377848d66','/seed/claude-3',1793016420000,3,0,-7494495038492167887,'imported','');
INSERT INTO "import_session" VALUES('claude-code','seed-claude-4',1796475407122,'01a24647-4c02-72a1-b2d8-90a377848d66','/seed/claude-4',1792843620000,3,0,-7494495038492167887,'imported','');
INSERT INTO "import_session" VALUES('copilot-cli','seed-copilot-1',1796475407122,'01a24647-4c02-72a1-b2d8-90a377848d66','/seed/copilot-1',1793275200000,3,NULL,5701457135920507749,'imported','');
INSERT INTO "import_session" VALUES('copilot-cli','seed-copilot-2',1796475407122,'01a24647-4c02-72a1-b2d8-90a377848d66','/seed/copilot-2',1793102400000,3,NULL,5701457135920507749,'imported','');
INSERT INTO "import_session" VALUES('copilot-cli','seed-copilot-3',1796475407122,'01a24647-4c02-72a1-b2d8-90a377848d66','/seed/copilot-3',1792929600000,3,NULL,5701457135920507749,'imported','');
CREATE TABLE judge_call (
  call_id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL,
  run INTEGER NOT NULL,                 -- 1 or 2
  provider TEXT NOT NULL CHECK (provider IN ('claude-code', 'copilot-cli')),
  model TEXT,                           -- as the tool reported it; NULL when not reported
  started_utc_ms INTEGER NOT NULL,
  latency_ms INTEGER NOT NULL,          -- additive
  outcome TEXT NOT NULL CHECK (outcome IN ('ok', 'schema', 'error', 'timeout', 'not_signed_in', 'missing')),
  code TEXT,                            -- stable error code when outcome != ok
  input_chars INTEGER NOT NULL,         -- additive
  tool_session_id TEXT,                 -- Copilot: the session id AIQ gave the call (never imported)
  cost_usd REAL,                        -- additive; NULL = not recorded
  tokens_in INTEGER,                    -- additive; NULL = not recorded
  tokens_out INTEGER                    -- additive; NULL = not recorded
);
CREATE TABLE judge_check (
  check_id TEXT PRIMARY KEY,
  run_id TEXT NOT NULL,
  judgment_id TEXT NOT NULL,
  task_id TEXT NOT NULL,
  grader_provider TEXT NOT NULL,
  grader_model TEXT,
  outcome TEXT NOT NULL,                                 -- ok, schema, error, timeout, not_signed_in, missing
  answer TEXT,                                           -- JSON aiq.check.v1 when outcome = ok, else NULL
  latency_ms INTEGER NOT NULL,                           -- additive
  cost_usd REAL,                                         -- additive; NULL when the tool doesn't say
  checked_utc_ms INTEGER NOT NULL
);
CREATE TABLE judge_check_run (
  run_id TEXT PRIMARY KEY,
  seed INTEGER NOT NULL,
  requested INTEGER NOT NULL,                            -- sample size asked for
  sample TEXT NOT NULL,                                  -- JSON array of judgment ids, in check order
  started_utc_ms INTEGER NOT NULL,
  check_version TEXT NOT NULL
);
CREATE TABLE judgment (
  judgment_id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL,
  origin TEXT NOT NULL CHECK (origin IN ('live', 'imported')),
  provider TEXT NOT NULL,
  model TEXT,
  judged_utc_ms INTEGER NOT NULL,
  job TEXT NOT NULL,                    -- code_change, write_doc, unclassified
  job_confidence REAL NOT NULL,         -- non-additive
  model_rung INTEGER NOT NULL CHECK (model_rung BETWEEN 1 AND 5),
  current_rung INTEGER NOT NULL CHECK (current_rung BETWEEN 1 AND 5),
  current_confidence REAL NOT NULL,
  potential_rung INTEGER NOT NULL CHECK (potential_rung BETWEEN current_rung AND current_rung + 1),
  potential_confidence REAL NOT NULL,
  ceiling_rung INTEGER NOT NULL CHECK (ceiling_rung BETWEEN 1 AND 5),
  state TEXT NOT NULL CHECK (state IN ('judged', 'uncertain', 'right_rung', 'blocked')),
  coachable INTEGER NOT NULL CHECK (coachable IN (0, 1)),
  facts TEXT NOT NULL,                  -- JSON: fact id -> {value, confidence, source, disputed}
  evidence TEXT NOT NULL CHECK (json_array_length(evidence) >= 1),
  gap TEXT NOT NULL,
  blockers TEXT NOT NULL,               -- JSON array
  placement TEXT NOT NULL,              -- JSON array: what moved the rung, in plain words
  read TEXT NOT NULL,                   -- JSON: what was sent ("What was read?")
  call_ids TEXT NOT NULL,               -- JSON array
  fact_set_version TEXT NOT NULL,
  rubric_version TEXT NOT NULL,
  judge_version TEXT NOT NULL
, task_type TEXT, task_type_confidence REAL);
CREATE TABLE kind_label (
  label_id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL,
  surface TEXT NOT NULL,
  surface_session_id TEXT NOT NULL,
  provider TEXT NOT NULL,
  model TEXT,
  outcome TEXT NOT NULL,                                 -- ok, schema, error, timeout, not_signed_in, missing
  job TEXT,                                              -- NULL unless outcome = ok
  job_confidence REAL,                                   -- non-additive
  task_type TEXT,
  task_type_confidence REAL,                             -- non-additive
  requested_utc_ms INTEGER NOT NULL,                     -- the first prompt's arrival at the core
  started_utc_ms INTEGER NOT NULL,
  latency_ms INTEGER NOT NULL,                           -- additive
  tokens_in INTEGER,                                     -- additive; NULL when the tool doesn't say
  tokens_out INTEGER,
  cost_usd REAL,                                         -- additive; NULL for Copilot (premium requests)
  utc_ms INTEGER NOT NULL
);
CREATE TABLE set_aside_session (
  surface TEXT NOT NULL,
  surface_session_id TEXT NOT NULL,
  folder TEXT NOT NULL,                                  -- folder key (automated::folder_key)
  reason TEXT NOT NULL,                                  -- aiq-check, folder, template, burst
  utc_ms INTEGER NOT NULL,                               -- the first prompt's arrival
  PRIMARY KEY (surface, surface_session_id)
);
CREATE TABLE setting_change (
  change_id INTEGER PRIMARY KEY AUTOINCREMENT,
  key TEXT NOT NULL,
  value TEXT NOT NULL,
  utc_ms INTEGER NOT NULL
);
INSERT INTO "setting_change" VALUES(1,'import.copilot_reader','2',1796475407363);
INSERT INTO "setting_change" VALUES(2,'daily_cap','3',1796475410619);
INSERT INTO "setting_change" VALUES(3,'tip_highlight','off',1796475410625);
CREATE TABLE signal (
  signal_id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL,
  surface TEXT NOT NULL,
  surface_session_id TEXT NOT NULL,
  detector_id TEXT NOT NULL,
  detector_version INTEGER NOT NULL,
  pack_version TEXT NOT NULL,
  opportunity_id TEXT NOT NULL,
  reprompt_count INTEGER NOT NULL,     -- non-additive snapshot of one Task
  score REAL NOT NULL,                 -- non-additive
  evidence TEXT NOT NULL,              -- JSON array of event ids
  utc_ms INTEGER NOT NULL
);
CREATE TABLE surface_session (
  surface TEXT NOT NULL,
  surface_session_id TEXT NOT NULL,
  first_seen_utc_ms INTEGER NOT NULL,
  PRIMARY KEY (surface, surface_session_id)
);
INSERT INTO "surface_session" VALUES('claude-code','seed-live',1796475407589);
CREATE TABLE tip_feedback (
  feedback_id INTEGER PRIMARY KEY AUTOINCREMENT,
  card_id TEXT,
  tip_id TEXT NOT NULL,
  answer TEXT NOT NULL CHECK (answer IN ('helpful', 'not_helpful', 'snooze', 'off', 'on', 'no_answer')),
  surface TEXT NOT NULL,
  utc_ms INTEGER NOT NULL
);
CREATE TABLE tip_path (
  task_id TEXT NOT NULL,
  surface TEXT NOT NULL,
  step TEXT NOT NULL,                                    -- aiq_domain::funnel::Step code
  utc_ms INTEGER NOT NULL,
  local_offset_min INTEGER NOT NULL
);
INSERT INTO "tip_path" VALUES('01a24647-4ce4-76d3-9a49-71715fdaa4fb','claude-code','no_match',1796475407591,0);
CREATE TABLE turn_action (
  stop_event_id TEXT PRIMARY KEY,                        -- event.event_id of the stop
  surface TEXT NOT NULL,
  surface_session_id TEXT NOT NULL,
  ts_utc_ms INTEGER NOT NULL,                            -- the stop's time
  outcome TEXT NOT NULL,                                 -- recorded, not_recorded
  why TEXT,                                              -- NULL when recorded; no_log, read_error, too_large, unparsed
  tool_calls INTEGER,                                    -- additive; NULL when not recorded
  commands INTEGER,                                      -- additive: shell commands run
  files INTEGER,                                         -- non-additive across turns (distinct per turn, at most 50)
  subagents INTEGER,                                     -- additive
  tools TEXT,                                            -- JSON {tool name: calls}
  bytes_read INTEGER NOT NULL,                           -- additive: the read's cost
  read_ms INTEGER NOT NULL,                              -- additive: the read's cost
  utc_ms INTEGER NOT NULL
);
INSERT INTO "turn_action" VALUES('01a24647-4ce7-737c-9044-dccf3aa9f178','claude-code','seed-live',1796475407591,'not_recorded','no_log',NULL,NULL,NULL,NULL,NULL,0,0,1796475407592);
INSERT INTO "turn_action" VALUES('01a24647-50d8-76f7-90ac-6270100acbfe','claude-code','seed-live',1796475408600,'not_recorded','no_log',NULL,NULL,NULL,NULL,NULL,0,0,1796475408601);
INSERT INTO "turn_action" VALUES('01a24647-54c9-753d-b53e-619ba018d70f','claude-code','seed-live',1796475409609,'not_recorded','no_log',NULL,NULL,NULL,NULL,NULL,0,0,1796475409611);
CREATE TABLE type_guess (
  guess_id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL,
  surface TEXT NOT NULL,
  job TEXT NOT NULL,
  task_type TEXT NOT NULL,
  similarity REAL NOT NULL,                                -- non-additive
  neighbours TEXT NOT NULL,                                -- JSON array of judged task ids (never text)
  utc_ms INTEGER NOT NULL
, method TEXT NOT NULL DEFAULT 'words');
CREATE INDEX event_session ON event (surface, surface_session_id, event_id);
CREATE INDEX event_prompt ON event (surface, surface_session_id, prompt_id);
CREATE INDEX card_decision_session ON card_decision (surface, surface_session_id);
CREATE INDEX card_decision_card ON card_decision (card_id);
CREATE UNIQUE INDEX card_delivery_one_per_session ON card_delivery (surface, surface_session_id);
CREATE VIEW current_setting AS
  SELECT key, value FROM setting_change
  WHERE change_id IN (SELECT max(change_id) FROM setting_change GROUP BY key);
CREATE TRIGGER surface_session_no_update BEFORE UPDATE ON surface_session BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER surface_session_no_delete BEFORE DELETE ON surface_session BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER event_no_update BEFORE UPDATE ON event BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER event_no_delete BEFORE DELETE ON event BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER signal_no_update BEFORE UPDATE ON signal BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER signal_no_delete BEFORE DELETE ON signal BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER card_decision_no_update BEFORE UPDATE ON card_decision BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER card_decision_no_delete BEFORE DELETE ON card_decision BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER card_delivery_no_update BEFORE UPDATE ON card_delivery BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER card_delivery_no_delete BEFORE DELETE ON card_delivery BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER setting_change_no_update BEFORE UPDATE ON setting_change BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER setting_change_no_delete BEFORE DELETE ON setting_change BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER content_no_update BEFORE UPDATE ON content BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX card_open_card ON card_open (card_id);
CREATE TRIGGER card_open_no_update BEFORE UPDATE ON card_open BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER card_open_no_delete BEFORE DELETE ON card_open BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX folder_rule_folder ON folder_rule (folder, rule_id);
CREATE TRIGGER folder_rule_no_update BEFORE UPDATE ON folder_rule BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER folder_rule_no_delete BEFORE DELETE ON folder_rule BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX import_session_folder ON import_session (folder, outcome);
CREATE TRIGGER import_event_no_update BEFORE UPDATE ON import_event BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER import_run_no_update BEFORE UPDATE ON import_run BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX judge_call_task ON judge_call (task_id, started_utc_ms);
CREATE INDEX judge_call_started ON judge_call (started_utc_ms);
CREATE INDEX judgment_task ON judgment (task_id, judged_utc_ms);
CREATE TRIGGER judge_call_no_update BEFORE UPDATE ON judge_call BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER judgment_no_update BEFORE UPDATE ON judgment BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX type_guess_task ON type_guess (task_id);
CREATE INDEX tip_feedback_tip ON tip_feedback (tip_id, utc_ms);
CREATE TRIGGER type_guess_no_update BEFORE UPDATE ON type_guess BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER tip_feedback_no_update BEFORE UPDATE ON tip_feedback BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER guidance_flag_no_update BEFORE UPDATE ON guidance_flag BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX judge_check_run_ix ON judge_check (run_id);
CREATE TRIGGER judge_check_run_no_update BEFORE UPDATE ON judge_check_run BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER judge_check_no_update BEFORE UPDATE ON judge_check BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX kind_label_task ON kind_label (task_id);
CREATE INDEX kind_label_time ON kind_label (started_utc_ms);
CREATE TRIGGER kind_label_no_update BEFORE UPDATE ON kind_label BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX turn_action_session ON turn_action (surface, surface_session_id, ts_utc_ms);
CREATE INDEX turn_action_time ON turn_action (utc_ms);
CREATE TRIGGER turn_action_no_update BEFORE UPDATE ON turn_action BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX set_aside_session_folder ON set_aside_session (folder, utc_ms);
CREATE TRIGGER set_aside_session_no_update BEFORE UPDATE ON set_aside_session BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE INDEX tip_path_time ON tip_path (utc_ms);
CREATE TRIGGER tip_path_no_update BEFORE UPDATE ON tip_path BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
CREATE TRIGGER tip_path_no_delete BEFORE DELETE ON tip_path BEGIN SELECT RAISE(ABORT, 'AIQ-STORE-APPEND-ONLY'); END;
DELETE FROM "sqlite_sequence";
INSERT INTO "sqlite_sequence" VALUES('setting_change',3);
COMMIT;
PRAGMA user_version = 11;
