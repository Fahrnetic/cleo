# Cleo

**AI-agent infrastructure.** The substrate that turns a model into a reliable
worker: routed well, isolated safely, remembered correctly, and verified
honestly — and when it fails, the system knows *how* it failed and can prevent
or repair it next time.

> **Moat:** we understand how agents fail across millions of real tasks, and the
> system automatically prevents or repairs those failures.

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the full design and
[`docs/DECISIONS.md`](docs/DECISIONS.md) for why it's built this way.

## Status

Earliest possible end-to-end slice: a goal is planned, routed, executed against a
real tool, **verified**, and recorded — and when verification fails you're shown
exactly which check failed and why. In-process for now; the daemon/IPC split and
real state/memory/isolation backends are the next milestones.

## Quickstart

```bash
cargo build

# succeeds: verifies stdout contains "8"
cargo run -p cleo-cli -- run "echo hi && ls crates | wc -l || expect: 8"

# fails at verification, and shows you where:
cargo run -p cleo-cli -- run "ls crates | wc -l || expect: 999"

# full structured run record (the reproducible ledger entry):
cargo run -p cleo-cli -- run "uname -a" --json

cargo run -p cleo-cli -- tools
```

Goal syntax for the offline slice: a shell command, optionally suffixed with
`|| expect: <substring>` to assert on stdout. This is the deterministic stand-in
for an LLM planner — the planner is a trait, so swapping it changes nothing else.

## Layout

```
crates/
  cleo-types         # domain model + the trait boundaries between all 6 layers
  cleo-orchestrator  # L2  brain: Planner, Router, the run loop
  cleo-tools         # L3  Tool + registry (ShellTool today)
  cleo-exec          # L4  Executor (LocalExecutor today; docker/wasi next)
  cleo-state         # L5  StateStore (ledger) + Memory (Hindsight) — in-mem now
  cleo-eval          # L6  Evaluator (ShellEvaluator) + Observer
  cleo-daemon        # L1  host process for the orchestrator (IPC = next milestone)
  cleo-cli           # L1  `cleo` — thin client / in-process runner
proto/               # cleo.proto — daemon IPC contract (sketch)
python/cleo_skills   # L3/L2  AI integrations & agent skills (Python)
apps/dashboard       # L1  web dashboard (TypeScript)
sdk/typescript       # L1  SDK (TypeScript)
docs/                # ARCHITECTURE.md, DECISIONS.md
```

## Stack

Rust + Tokio core & CLI · Unix socket / gRPC IPC · Python AI skills · TypeScript
dashboard/desktop · SQLite ledger · [Hindsight](https://github.com/vectorize-io/hindsight)
memory · WASM/WASI plugin isolation.
