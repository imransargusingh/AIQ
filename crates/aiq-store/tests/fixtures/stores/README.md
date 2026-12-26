# Old-store fixtures

One SQL dump for each store format AIQ has shipped. Each was written by the last release of that format, through its
own `aiq import`, `aiq hook` and `aiq config set`, on made-up sessions. `crates/aiq-home/tests/old_stores.rs` loads
each one, updates it with today's `Store::open` and checks that nothing is lost (DC-184).

| File | Written by | Store format |
|---|---|---|
| v8-0.1.0.sql | aiq 0.1.0 | 8 |
| v9-0.1.4.sql | aiq 0.1.4 | 9 |
| v10-0.1.20.sql | aiq 0.1.20 | 10 |
| v11-0.1.45.sql | aiq 0.1.45 | 11 |
| v12-0.1.66.sql | aiq 0.1.66 | 12 |
| v13-0.1.80.sql | aiq 0.1.80 | 13 |
| v14-0.1.83.sql | aiq 0.1.83 | 14 |
| v15-0.1.100.sql | aiq 0.1.100 | 15 |
| (waits for its first release) | - | 16 |

## When a release adds a store format

`every_released_store_format_has_a_fixture_written_by_a_release` fails until the new format has a fixture. The pull
request that adds a format puts a row `| (waits for its first release) | - | N |` in the table above, with an open
promise in the register, and the test allows the newest format to wait while that row is there. Make the fixture
with the first release that ships the format (a later one of the same format is fine too), then replace the row:

```sh
git worktree add ../old v0.1.NN
CARGO_TARGET_DIR=../old-target cargo build -p aiq --locked --manifest-path ../old/Cargo.toml
python3 crates/aiq-store/tests/fixtures/stores/make.py ../old-target/debug/aiq crates/aiq-store/tests/fixtures/stores/vF-0.1.NN.sql
git worktree remove ../old
```

`make.py` runs on Linux or Windows. It points `HOME`, `USERPROFILE` and `AIQ_HOME` at a temporary folder, so it never
reads or writes your own AIQ data. Never edit a fixture by hand: it stands for what a released AIQ wrote.

## What the fixtures do not hold

Analyses, labels, tips, deleted prompts and rows from a second computer are not in them, so an update step that loses
only those rows passes: open(P-47).
