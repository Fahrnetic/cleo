# Cleo — Architecture

Cleo is **AI-agent infrastructure**: the substrate that turns a model into a
reliable worker. Anyone can wire an LLM to a tool loop. The hard part —
the part that is worth building a company around — is doing it so that the work
is **routed well, isolated safely, remembered correctly, and verified honestly**,
and so that when it fails, the system *knows how* it failed and can prevent or
repair that failure next time.

## The thesis (the moat)

> We understand how agents fail across millions of real tasks, and our system
> automatically prevents or repairs those failures.

Everything in this architecture exists to produce that data and act on it. Every
run writes a fully structured, reproducible record — including a **categorized
failure taxonomy** ([`FailureCategory`](../crates/cleo-types/src/lib.rs)) — into
the state ledger. Over time that corpus is what lets the router pick better
models, lets the planner avoid known dead ends, and lets the evaluator catch the
failure modes we've seen before. The models are commodities; the failure corpus
and the control loop around it are not.

## The six layers

```
┌───────────────────────────────────────────────────────────────────────┐
│ 1. INTERFACE      cli · web dashboard · api · sdk · ide ext · chat ·    │
│                   scheduled jobs           (thin clients of the daemon) │
├───────────────────────────────────────────────────────────────────────┤
│ 2. ORCHESTRATION  which agent · which model · parallel+review? · retry? │
│    & JUDGEMENT     · ask a human? · is it actually done?                │
│                   Planner · Router · Orchestrator                       │
├───────────────────────────────────────────────────────────────────────┤
│ 3. TOOLS &        browser · shell · db · github · email · social ·      │
│    INTEGRATIONS   cloud · financial · wallets · image/video · internal  │
│                   Tool · ToolRegistry            ("hands, not thoughts") │
├───────────────────────────────────────────────────────────────────────┤
│ 4. EXECUTION      containers · sandboxes · microVMs · wasm/wasi ·       │
│                   gpu workers · local machines · cloud · job queues     │
│                   Executor                                               │
├───────────────────────────────────────────────────────────────────────┤
│ 5. STATE, MEMORY  ledger (goal/plan/tasks/deps/decisions/artifacts/     │
│    & ARTIFACTS    evals/failures/costs/permissions/final)  +  semantic  │
│                   StateStore (SQLite)  ·  Memory (Hindsight)            │
├───────────────────────────────────────────────────────────────────────┤
│ 6. EVALUATION &   did it succeed? hallucinate? what changed? cost?      │
│    OBSERVABILITY  which model won? where did it fail? data exposed?     │
│                   Evaluator · Observer            reproducible?          │
└───────────────────────────────────────────────────────────────────────┘
```

The layers only ever talk through the traits defined in
[`cleo-types`](../crates/cleo-types/src/lib.rs). That inversion is deliberate:
any layer — a new executor, a smarter router, a real memory backend — can be
swapped without touching the others.

### Layer 1 — Interface
Every surface (CLI, dashboard, API, SDK, IDE extension, chat, scheduled jobs) is
a **thin client of `cleo-daemon`**. The daemon owns the orchestrator and the
state. Today `cleo-cli` runs the orchestrator in-process; the daemon + IPC hop
(`proto/cleo.proto`) is the next milestone. Rust for CLI/daemon, TypeScript for
dashboard/desktop.

### Layer 2 — Orchestration & Judgement
The brain. Decides which tool/model/executor handles a task, whether a result
needs review, when to retry, when to escalate to a human, and when the task is
**actually finished** (not just when the model claims it is). Ships two
deterministic default components — `HeuristicPlanner`, `StaticRouter` — behind
the `Planner`/`Router` traits so an LLM-backed planner/router (a Python skill)
drops in later. Routing weighs quality · speed · price · privacy · context
length · local-hardware availability · task specialization.

### Layer 3 — Tools & Integrations
"Agents need hands, not merely thoughts." Every capability is a `Tool`. Ships a
real `ShellTool`; browser/github/email/wallet/etc. are each just another
`impl Tool`. Tools are scoped by the `permissions` carried in `ToolContext`.

### Layer 4 — Execution
Owns *where* work runs and how isolated it is. Ships `LocalExecutor` (in-process,
no sandbox). The trait is drawn so `DockerExecutor`, `MicroVmExecutor`,
`WasiExecutor` (high-isolation plugins), and remote `GpuWorkerExecutor` slot in
unchanged.

### Layer 5 — State, Memory & Artifacts
Two stores, on purpose:
- **`StateStore`** — the authoritative, structured, **reproducible ledger**.
  SQLite to start. One record per goal/plan/task/dependency/decision/artifact/
  evaluation/failure/cost/permission. You can replay a run from it.
- **`Memory`** — semantic/episodic recall via **Hindsight**
  (github.com/vectorize-io/hindsight, MIT): Retain/Recall/Reflect over World
  Facts, Experiences, and Mental Models. This is the "more than a vector
  database" part — what was tried, what failed before, what's trustworthy.

Distinct because they answer different questions: the ledger is *what happened*
(exact, auditable); memory is *what we've learned* (fuzzy, cross-run).

### Layer 6 — Evaluation & Observability
Answers: did the agent actually succeed? did it hallucinate? what changed? how
much did it cost? which model performed best? where did it fail? was sensitive
info exposed? is it reproducible? Ships a deterministic `ShellEvaluator` whose
per-check output *is* the "show me exactly where it failed" surface, plus a
`LogObserver`. Model-graded and reference-based evaluators plug in behind the
same trait.

## The control loop (implemented today)

```
Goal
  └─ Planner.plan ─────────────► Plan { tasks }
        └─ for each Task:
             Router.route ─────► Route { model, executor, needs_review, max_attempts }
             ├─ attempt 1..=max:
             │     Executor.execute(Tool) ─► ToolOutput { value, artifacts, cost }
             │     Evaluator.evaluate ─────► Evaluation { verdict, score, checks }
             │        ├─ Pass ► task Succeeded, break
             │        └─ Fail ► record Failure(category, where), maybe Retry
             └─ record every Decision, Artifact, Failure, Cost
  └─ Finish { success } ─► StateStore.save_run  (reproducible record)
```

See it run:
```
cleo run "echo hi && ls | wc -l || expect: 5"   # verifies stdout contains "5"
```

## Roadmap (next milestones, in order)

1. **`SqliteStore`** — replace `InMemoryStateStore`; durable, replayable ledger.
2. **`cleo-daemon` IPC** — Unix socket + gRPC (`proto/cleo.proto`); make the CLI
   a client.
3. **`HindsightMemory`** — wire Recall into planning ("we tried this before").
4. **`LlmPlanner` / `PolicyRouter`** — Python skills over the model API; real
   multi-tool DAGs and cost/quality/privacy-aware routing.
5. **`DockerExecutor`** — real isolation; resource + network caps.
6. **Failure analytics** — aggregate `Failure` records; close the moat loop
   (auto-prevent / auto-repair recurring failure categories).
7. **`WasiExecutor`** — high-isolation WASM/WASI plugin tools.

## Stack

| Concern                     | Choice                                  |
|-----------------------------|-----------------------------------------|
| Authoritative core, CLI     | Rust + Tokio                            |
| Inter-process transport     | Unix socket (local) / gRPC (remote)     |
| AI integrations & skills    | Python                                  |
| Web dashboard, desktop      | TypeScript                              |
| Structured ledger           | SQLite (→ Postgres at scale)            |
| Semantic/episodic memory    | Hindsight (MIT)                         |
| High-isolation plugins      | WebAssembly / WASI                      |
