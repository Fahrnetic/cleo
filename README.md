# Cleo

[![CI](https://github.com/Fahrnetic/cleo/actions/workflows/ci.yml/badge.svg)](https://github.com/Fahrnetic/cleo/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](https://www.rust-lang.org/)

Cleo is an experimental Rust control plane for verifiable AI-agent execution. It separates planning, routing, tools, execution, state, evaluation, and observability behind explicit traits, then records why each run succeeded or failed.

The current `v0.0.1` slice is deliberately offline and deterministic: a goal becomes a shell task, a static router chooses the local executor, the task runs, its output is evaluated, and Cleo returns a structured run record containing decisions, artifacts, checks, failures, cost, and final status.

> **Status:** Early prototype. The deterministic control loop works; Cleo is not yet an LLM agent platform, daemon, sandbox, or persistent service.

## Why Cleo

Agent systems often treat “the tool returned” as “the task succeeded.” Cleo models those as separate events:

1. plan the work;
2. route it to a model and executor policy;
3. invoke a registered tool;
4. evaluate the actual output;
5. retry or fail with a categorized reason;
6. record the complete run for inspection.

This makes verification and failure evidence part of the runtime rather than an instruction buried in a prompt.

## What works today

- A Rust workspace with explicit trait boundaries for all six layers.
- `cleo run` for a deterministic plan → route → execute → evaluate → record loop.
- A registered `shell` tool and local, unsandboxed executor.
- Exit-code, non-empty-output, and expected-substring evaluation checks.
- A two-attempt retry policy with structured retry decisions.
- Categorized tool and verification failures.
- Human-readable summaries and complete JSON run records.
- In-memory state storage for the duration of one CLI process.
- Structured artifacts with SHA-256 content hashes.

## What is not implemented yet

- LLM-backed planning or model calls.
- Durable SQLite/Postgres storage or replay across processes.
- Hindsight or other semantic memory integration.
- Docker, microVM, WASI, or remote execution isolation.
- Daemon IPC; `cleo-daemon` is currently a scaffold and the CLI runs in-process.
- Multi-task dependency scheduling, parallel execution, or human-review workflows.
- A working web dashboard or TypeScript SDK.

See [Architecture](docs/ARCHITECTURE.md) and [Architecture Decisions](docs/DECISIONS.md) for the intended extension points and rationale.

## Quick start

### Prerequisites

- Rust 1.85 or newer
- A Unix-like shell for the current `shell` tool

```bash
git clone https://github.com/Fahrnetic/cleo.git
cd cleo
cargo build
```

List registered tools:

```bash
cargo run -p cleo-cli -- tools
```

Run a command and require verified output:

```bash
cargo run -p cleo-cli -- run 'printf 8 || expect: 8'
```

Print the complete run record:

```bash
cargo run -p cleo-cli -- run 'printf 8 || expect: 8' --json
```

Exercise the failure path:

```bash
cargo run -p cleo-cli -- run 'printf 8 || expect: 999'
```

The failure command exits non-zero after exhausting its retry budget and reports the exact failed evaluation check.

## Goal syntax in the prototype

The current planner accepts one shell command:

```text
<command>
run: <command>
<command> || expect: <required stdout substring>
```

This syntax is a deterministic stand-in for a future planner. It is not a natural-language task parser.

## Architecture

| Layer | Current implementation | Extension seam |
|---|---|---|
| Interface | `cleo-cli`; daemon scaffold | CLI, daemon, API, dashboard, SDK |
| Orchestration | `HeuristicPlanner`, `StaticRouter`, `Orchestrator` | LLM planner, policy router, review policy |
| Tools | `ShellTool`, in-memory registry | Browser, GitHub, database, email, internal tools |
| Execution | `LocalExecutor` | Docker, microVM, WASI, remote workers |
| State and memory | `InMemoryStateStore`; memory trait | SQLite/Postgres ledger, semantic memory |
| Evaluation | `ShellEvaluator`, `LogObserver` | Reference, policy, model-graded, and security evaluators |

All cross-layer contracts live in [`cleo-types`](crates/cleo-types/src/lib.rs). Concrete implementations can be replaced without changing the orchestrator’s domain model.

```text
Goal
 └─ Planner → Plan
     └─ Router → Route
         └─ Executor → Tool → ToolOutput
             └─ Evaluator → Evaluation
                 ├─ pass → finish
                 └─ fail → categorize → retry or stop

Run = goal + plan + decisions + artifacts + evaluations + failures + cost + status
```

## Workspace layout

```text
crates/
  cleo-types         Domain model and shared traits
  cleo-orchestrator  Planner, router, and control loop
  cleo-tools         Tool registry and shell tool
  cleo-exec          Local executor
  cleo-state         In-memory state store
  cleo-eval          Shell evaluator and observer
  cleo-cli           Command-line interface
  cleo-daemon        Future daemon boundary scaffold
proto/               Draft daemon IPC contract
python/cleo_skills   Reserved Python integration package
apps/dashboard       Reserved dashboard workspace
sdk/typescript       Reserved TypeScript SDK workspace
docs/                Architecture and decision records
```

## Security boundary

The current `LocalExecutor` is **not a sandbox**. `cleo run` executes the supplied shell command with the permissions of the current user and in the current working directory.

- Run only commands you understand and trust.
- Do not expose this CLI directly to untrusted input.
- Do not describe the current executor as isolated.
- Use a disposable environment for risky experiments.

Sandboxed executors and enforceable permission policies are roadmap work.

## Development

Run the complete local quality gate:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p cleo-cli -- run 'printf 8 || expect: 8' --json
```

The GitHub Actions workflow runs the same formatting, linting, test, and smoke gates.

## Roadmap

1. Add real unit and integration tests around planning, retries, evaluation, and run records.
2. Implement a durable SQLite state ledger and replay commands.
3. Move orchestration ownership into `cleo-daemon` over local IPC.
4. Add policy-driven routing and an LLM-backed planner behind the existing traits.
5. Add a sandboxed executor with resource and network controls.
6. Integrate semantic memory and failure analytics.
7. Build the dashboard and SDK against the daemon contract.

## Contributing

Cleo is at an early design stage. Issues and focused pull requests are welcome, especially around tests, state persistence, executor isolation, and evaluation contracts. Please keep implementation claims evidence-based and distinguish working behavior from roadmap design.

## License

Licensed under the [Apache License 2.0](LICENSE).

<!-- dependency-credits:start -->
## Dependencies and acknowledgments

This project is built with open-source software maintained by people and communities around the world. Thank you to those maintainers and contributors. The list below covers direct package dependencies declared in this repository; lockfiles remain the source of truth for exact and transitive versions. Each dependency is governed by its own license and terms.

<details>
<summary>Rust (10)</summary>

- [`anyhow`](https://crates.io/crates/anyhow)
- [`async-trait`](https://crates.io/crates/async-trait)
- [`chrono`](https://crates.io/crates/chrono)
- [`clap`](https://crates.io/crates/clap)
- [`serde`](https://crates.io/crates/serde)
- [`serde_json`](https://crates.io/crates/serde_json)
- [`sha2`](https://crates.io/crates/sha2)
- [`thiserror`](https://crates.io/crates/thiserror)
- [`tokio`](https://crates.io/crates/tokio)
- [`uuid`](https://crates.io/crates/uuid)

</details>

<details>
<summary>Dependency declaration files (10)</summary>

- [`Cargo.toml`](Cargo.toml)
- [`crates/cleo-cli/Cargo.toml`](crates/cleo-cli/Cargo.toml)
- [`crates/cleo-daemon/Cargo.toml`](crates/cleo-daemon/Cargo.toml)
- [`crates/cleo-eval/Cargo.toml`](crates/cleo-eval/Cargo.toml)
- [`crates/cleo-exec/Cargo.toml`](crates/cleo-exec/Cargo.toml)
- [`crates/cleo-orchestrator/Cargo.toml`](crates/cleo-orchestrator/Cargo.toml)
- [`crates/cleo-state/Cargo.toml`](crates/cleo-state/Cargo.toml)
- [`crates/cleo-tools/Cargo.toml`](crates/cleo-tools/Cargo.toml)
- [`crates/cleo-types/Cargo.toml`](crates/cleo-types/Cargo.toml)
- [`python/cleo_skills/pyproject.toml`](python/cleo_skills/pyproject.toml)

</details>

If you redistribute this project, review the linked manifests, lockfiles, and dependency licenses for any attribution or notice requirements.
<!-- dependency-credits:end -->
