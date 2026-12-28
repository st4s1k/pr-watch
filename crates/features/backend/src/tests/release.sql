-- Rows an installed release wrote. Never change a word here: a renamed or dropped state needs a schema step in crates/store/src/store.rs.

CREATE TABLE states (
    tbl TEXT NOT NULL, key TEXT NOT NULL, state TEXT NOT NULL, version INTEGER NOT NULL, since INTEGER NOT NULL,
    "by" TEXT NOT NULL, why TEXT NOT NULL, owner_job TEXT NOT NULL DEFAULT '', parked INTEGER NOT NULL DEFAULT 0, parked_at INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (tbl, key));
CREATE TABLE moves (
    id INTEGER PRIMARY KEY, tbl TEXT NOT NULL, key TEXT NOT NULL, event TEXT NOT NULL, frm TEXT NOT NULL,
    "to" TEXT NOT NULL, "by" TEXT NOT NULL, at INTEGER NOT NULL, why TEXT NOT NULL, version INTEGER NOT NULL,
    refused INTEGER NOT NULL DEFAULT 0);
CREATE INDEX moves_at ON moves (at);
CREATE INDEX moves_key ON moves (tbl, key);
CREATE TABLE pictures (tbl TEXT NOT NULL, key TEXT NOT NULL, at INTEGER NOT NULL, facts TEXT NOT NULL,
    PRIMARY KEY (tbl, key));
CREATE TABLE items (pr TEXT NOT NULL, item TEXT NOT NULL, kind TEXT NOT NULL, PRIMARY KEY (pr, item));
CREATE TABLE names (login TEXT PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE dones (key TEXT NOT NULL, job TEXT NOT NULL, outcome TEXT NOT NULL, at INTEGER NOT NULL,
    taken INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (key, job));
CREATE TABLE changes (key TEXT PRIMARY KEY, why TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE serve (name TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE sessions (
    id TEXT PRIMARY KEY, kind TEXT NOT NULL, key TEXT NOT NULL, pr TEXT NOT NULL, job TEXT NOT NULL,
    host TEXT NOT NULL, claude TEXT NOT NULL, since INTEGER NOT NULL, state TEXT NOT NULL, folder TEXT NOT NULL DEFAULT '', began INTEGER NOT NULL DEFAULT 0, event TEXT NOT NULL DEFAULT '', event_at INTEGER NOT NULL DEFAULT 0, now TEXT NOT NULL DEFAULT '', tool TEXT NOT NULL DEFAULT '', tool_at INTEGER NOT NULL DEFAULT 0, restarted INTEGER NOT NULL DEFAULT 0, doing TEXT NOT NULL DEFAULT '', waits TEXT NOT NULL DEFAULT '', waits_on TEXT NOT NULL DEFAULT '', line_at INTEGER NOT NULL DEFAULT 0, first_prompt TEXT NOT NULL DEFAULT '', pass TEXT NOT NULL DEFAULT '', cli TEXT NOT NULL DEFAULT 'claude', cli_why TEXT NOT NULL DEFAULT '', cli_model TEXT NOT NULL DEFAULT '', cli_effort TEXT NOT NULL DEFAULT '', continued_from TEXT NOT NULL DEFAULT '', ended_why TEXT NOT NULL DEFAULT '');
CREATE INDEX sessions_pr ON sessions (pr);
CREATE TABLE staged (key TEXT PRIMARY KEY, folder TEXT NOT NULL, head TEXT NOT NULL, at INTEGER NOT NULL, read TEXT NOT NULL DEFAULT '');
CREATE TABLE replies (id INTEGER PRIMARY KEY, key TEXT NOT NULL, thread TEXT NOT NULL, body TEXT NOT NULL,
    at INTEGER NOT NULL);
CREATE TABLE switches (key TEXT NOT NULL, name TEXT NOT NULL, value INTEGER NOT NULL, PRIMARY KEY (key, name));
CREATE TABLE errors (
    id TEXT PRIMARY KEY, key TEXT NOT NULL UNIQUE, source TEXT NOT NULL, severity TEXT NOT NULL, message TEXT NOT NULL,
    detail TEXT, fix_hint TEXT, link TEXT, repo TEXT, pr INTEGER, reporter TEXT NOT NULL, count INTEGER NOT NULL,
    first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL, recovered_at INTEGER, acknowledged_at INTEGER,
    back INTEGER NOT NULL DEFAULT 0, notice TEXT, notice_at INTEGER, failing_since INTEGER, version TEXT, came_back_at INTEGER);
CREATE TABLE error_history (
    id INTEGER PRIMARY KEY, at INTEGER NOT NULL, error_id TEXT NOT NULL, source TEXT NOT NULL, severity TEXT NOT NULL,
    repo TEXT, message TEXT NOT NULL, detail TEXT);
CREATE TABLE chats (
    id TEXT PRIMARY KEY, spec TEXT NOT NULL, args TEXT NOT NULL, session TEXT NOT NULL DEFAULT '', state TEXT NOT NULL,
    hold TEXT NOT NULL DEFAULT '', at INTEGER NOT NULL, last INTEGER NOT NULL, seen INTEGER NOT NULL DEFAULT 0, model TEXT NOT NULL DEFAULT '', effort TEXT NOT NULL DEFAULT '', restart INTEGER NOT NULL DEFAULT 0);
CREATE TABLE chat_messages (
    chat TEXT NOT NULL, n INTEGER NOT NULL, at INTEGER NOT NULL, who TEXT NOT NULL, kind TEXT NOT NULL,
    text TEXT NOT NULL, fields TEXT NOT NULL, PRIMARY KEY (chat, n));
CREATE TABLE chat_asks (
    chat TEXT NOT NULL, session TEXT NOT NULL, n INTEGER NOT NULL, at INTEGER NOT NULL, text TEXT NOT NULL,
    state TEXT NOT NULL, PRIMARY KEY (chat, session, n));
CREATE TABLE drafts (chat TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE ticket_asks (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE memory (key TEXT PRIMARY KEY, value TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE pr_links (pr TEXT PRIMARY KEY, ticket TEXT NOT NULL, story TEXT NOT NULL, sprint TEXT NOT NULL);
CREATE TABLE asks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,
    body TEXT NOT NULL,
    at TEXT NOT NULL
);
CREATE TABLE ask_answers (
    id INTEGER PRIMARY KEY,
    ok INTEGER NOT NULL,
    body TEXT NOT NULL,
    at TEXT NOT NULL
);
CREATE INDEX sessions_key ON sessions (key);

INSERT INTO states (tbl, key, state, version, since, "by", why) VALUES
    ('pr', 'draft', 'draft', 1, 1, 'app', ''),
    ('pr', 'in_review', 'in_review', 1, 1, 'app', ''),
    ('pr', 'fixing', 'fixing', 1, 1, 'app', ''),
    ('pr', 'checks_running', 'checks_running', 1, 1, 'app', ''),
    ('pr', 'waits_for_approval', 'waits_for_approval', 1, 1, 'app', ''),
    ('pr', 'ready_to_merge', 'ready_to_merge', 1, 1, 'app', ''),
    ('pr', 'pushing', 'pushing', 1, 1, 'app', ''),
    ('pr', 'staged', 'staged', 1, 1, 'app', ''),
    ('pr', 'your_call', 'your_call', 1, 1, 'app', ''),
    ('pr', 'held', 'held', 1, 1, 'app', ''),
    ('pr', 'behind_main', 'behind_main', 1, 1, 'app', ''),
    ('pr', 'conflicts_with_main', 'conflicts_with_main', 1, 1, 'app', ''),
    ('pr', 'check_failing', 'check_failing', 1, 1, 'app', ''),
    ('pr', 'reworking', 'reworking', 1, 1, 'app', ''),
    ('pr', 'stopped', 'stopped', 1, 1, 'app', ''),
    ('pr', 'waiting_for_gate', 'waiting_for_gate', 1, 1, 'app', ''),
    ('pr', 'merging', 'merging', 1, 1, 'app', ''),
    ('pr', 'merge_refused', 'merge_refused', 1, 1, 'app', ''),
    ('pr', 'merged', 'merged', 1, 1, 'app', ''),
    ('pr', 'closed', 'closed', 1, 1, 'app', ''),
    ('item', 'open', 'open', 1, 1, 'app', ''),
    ('item', 'asked', 'asked', 1, 1, 'app', ''),
    ('item', 'debating', 'debating', 1, 1, 'app', ''),
    ('item', 'agreed', 'agreed', 1, 1, 'app', ''),
    ('item', 'fixed_locally', 'fixed_locally', 1, 1, 'app', ''),
    ('item', 'staged', 'staged', 1, 1, 'app', ''),
    ('item', 'pushed', 'pushed', 1, 1, 'app', ''),
    ('item', 'done', 'done', 1, 1, 'app', ''),
    ('item', 'not_relevant', 'not_relevant', 1, 1, 'app', ''),
    ('item', 'left_as_is', 'left_as_is', 1, 1, 'app', ''),
    ('item', 'your_call', 'your_call', 1, 1, 'app', ''),
    ('say', 'written', 'written', 1, 1, 'app', ''),
    ('say', 'due', 'due', 1, 1, 'app', ''),
    ('say', 'sending', 'sending', 1, 1, 'app', ''),
    ('say', 'unsure', 'unsure', 1, 1, 'app', ''),
    ('say', 'posted', 'posted', 1, 1, 'app', ''),
    ('say', 'dropped', 'dropped', 1, 1, 'app', ''),
    ('step', 'read', 'read', 1, 1, 'app', ''),
    ('step', 'plan', 'plan', 1, 1, 'app', ''),
    ('step', 'waits', 'waits', 1, 1, 'app', ''),
    ('step', 'plan_ready', 'plan_ready', 1, 1, 'app', ''),
    ('step', 'build', 'build', 1, 1, 'app', ''),
    ('step', 'test', 'test', 1, 1, 'app', ''),
    ('step', 'pr', 'pr', 1, 1, 'app', ''),
    ('step', 'finishing', 'finishing', 1, 1, 'app', ''),
    ('step', 'local', 'local', 1, 1, 'app', ''),
    ('step', 'moving_jira', 'moving_jira', 1, 1, 'app', ''),
    ('step', 'your_call', 'your_call', 1, 1, 'app', ''),
    ('step', 'done', 'done', 1, 1, 'app', ''),
    ('step', 'over', 'over', 1, 1, 'app', ''),
    ('step', 'not_yours', 'not_yours', 1, 1, 'app', ''),
    ('step', 'stopped', 'stopped', 1, 1, 'app', ''),
    ('step', 'waiting_for_gate', 'waiting_for_gate', 1, 1, 'app', ''),
    ('question', 'asked', 'asked', 1, 1, 'app', ''),
    ('question', 'answered', 'answered', 1, 1, 'app', ''),
    ('comment', 'new', 'new', 1, 1, 'app', ''),
    ('comment', 'seen', 'seen', 1, 1, 'app', ''),
    ('pass', 'queued', 'queued', 1, 1, 'app', ''),
    ('pass', 'running', 'running', 1, 1, 'app', ''),
    ('pass', 'paused', 'paused', 1, 1, 'app', ''),
    ('pass', 'ending', 'ending', 1, 1, 'app', ''),
    ('pass', 'ended', 'ended', 1, 1, 'app', '');

INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state) VALUES
    ('starting', 'chat', '', '', '', '', '', 0, 'starting'),
    ('working', 'chat', '', '', '', '', '', 0, 'working'),
    ('waits_for_approval', 'chat', '', '', '', '', '', 0, 'waits_for_approval'),
    ('idle', 'chat', '', '', '', '', '', 0, 'idle'),
    ('ended', 'chat', '', '', '', '', '', 0, 'ended');

PRAGMA user_version = 28;
