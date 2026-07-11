# Architecture Decision Records

Short, dated records of choices that are expensive to reverse. Newest first.

## ADR-0005 — Two stores: SQLite ledger + Hindsight memory
**2026-07-11 · accepted**
Layer 5 splits into an authoritative *structured* ledger and a *semantic*
memory. The ledger (SQLite) holds goal/plan/tasks/deps/decisions/artifacts/
evals/failures/costs/permissions/final-state; it must be exact and replayable.
Memory (Hindsight, MIT, MCP) holds cross-run experience: what was tried, what
failed, what's trustworthy. Conflating them would either make the audit trail
fuzzy or make recall rigid. Kept separate behind `StateStore` and `Memory`.

## ADR-0004 — Failure taxonomy is a first-class schema object
**2026-07-11 · accepted**
`Failure { category, detail, task_id, at }` with a closed `FailureCategory` enum
is persisted on every run. This is the raw material for the moat ("we know how
agents fail"). It is not a log line; it is queryable structured state.

## ADR-0003 — Layers communicate only through traits in `cleo-types`
**2026-07-11 · accepted**
The domain crate has no workspace dependencies; everything depends on it. Layers
interact via `Planner`/`Router`/`Tool`/`Executor`/`StateStore`/`Memory`/
`Evaluator`/`Observer`. Lets us swap any layer (executor, router, memory) with
zero blast radius. Cost: some indirection and boxing.

## ADR-0002 — Daemon-owned orchestrator; interfaces are thin clients
**2026-07-11 · accepted**
`cleo-daemon` owns the single orchestrator + state; CLI/API/SDK/dashboard/IDE/
chat/scheduled-jobs are clients over a Unix socket (local) / gRPC (remote).
Avoids N reimplementations of the control loop. Today the CLI runs in-process to
keep the slice small; the IPC boundary (`proto/cleo.proto`) is milestone 2.

## ADR-0001 — Rust/Tokio authoritative core; Python for AI; TS for UI
**2026-07-11 · accepted**
Rust for the core and CLI (safety, performance, strong types for the state
schema, good fit for the execution layer). Python for AI integrations and agent
skills (ecosystem). TypeScript for dashboard/desktop. Cost: polyglot build and a
serialization boundary between Rust core and Python skills (gRPC/stdio).
