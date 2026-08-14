<div align="center">

<img src="docs/assets/cleo-hero.svg" width="100%" alt="Cleo — the control plane for verifiable AI-agent execution" />

<br />

[![CI](https://github.com/Fahrnetic/cleo/actions/workflows/ci.yml/badge.svg)](https://github.com/Fahrnetic/cleo/actions/workflows/ci.yml)
[![Apache 2.0](https://img.shields.io/badge/license-Apache--2.0-7c6cff.svg)](LICENSE)
[![Rust 1.85+](https://img.shields.io/badge/Rust-1.85%2B-55e6ff.svg?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-0.0.1-f26bff.svg)](Cargo.toml)
[![Status](https://img.shields.io/badge/status-early_prototype-17233d.svg)](#project-status)

<h3>The control plane that makes AI agents prove their work.</h3>

<p>
  Cleo plans work, routes it, executes it, evaluates the real output, and records<br />
  structured evidence explaining exactly why the run succeeded or failed.
</p>

<p>
  <a href="#why-cleo"><strong>Why Cleo</strong></a>
  &nbsp;·&nbsp;
  <a href="#quick-start"><strong>Quick start</strong></a>
  &nbsp;·&nbsp;
  <a href="#architecture"><strong>Architecture</strong></a>
  &nbsp;·&nbsp;
  <a href="docs/PLAN.md"><strong>Roadmap</strong></a>
  &nbsp;·&nbsp;
  <a href="docs/DECISIONS.md"><strong>Decisions</strong></a>
</p>

</div>

<br />

<h2 id="why-cleo" align="center">Why Cleo</h2>

<p align="center">
  Most agent runtimes stop when a tool returns. Cleo stops when the result has been <em>verified</em>.
</p>

<table align="center">
  <tr>
    <td align="center" width="33%">
      <strong>Evidence over confidence</strong><br /><br />
      A model saying “done” is not success. Cleo evaluates outputs with explicit checks and preserves the verdict.
    </td>
    <td align="center" width="33%">
      <strong>Failure as structured data</strong><br /><br />
      Tool errors and verification failures become categorized records—not disposable log lines.
    </td>
    <td align="center" width="33%">
      <strong>Replaceable by design</strong><br /><br />
      Planners, routers, tools, executors, state stores, memory, and evaluators meet at explicit Rust traits.
    </td>
  </tr>
</table>

<br />

<h2 align="center">The control loop</h2>

<p align="center">
  <kbd>GOAL</kbd>&nbsp; → &nbsp;<kbd>PLAN</kbd>&nbsp; → &nbsp;<kbd>ROUTE</kbd>&nbsp; → &nbsp;<kbd>EXECUTE</kbd>&nbsp; → &nbsp;<kbd>VERIFY</kbd>&nbsp; → &nbsp;<kbd>RECORD</kbd>
</p>

<table align="center">
  <tr>
    <td align="center"><strong>Verification passes</strong><br />Finish with evidence and a structured run record.</td>
    <td align="center"><strong>Verification fails</strong><br />Categorize where it failed, retry within policy, or stop honestly.</td>
  </tr>
</table>

<p align="center">
  Every run can carry its goal, plan, decisions, artifacts, evaluations, failures, cost, timing, and final status.
</p>

<br />

<h2 id="quick-start" align="center">Quick start</h2>

<p align="center"><strong>Requires Rust 1.85+ and a Unix-like shell.</strong></p>

<table align="center">
  <tr>
    <td>

```bash
git clone https://github.com/Fahrnetic/cleo.git
cd cleo
cargo build
```

  </td>
  </tr>
</table>

<p align="center"><strong>List the tools Cleo can use</strong></p>

<p align="center"><code>cargo run -p cleo-cli -- tools</code></p>

<p align="center"><strong>Run a command and require verified output</strong></p>

<p align="center"><code>cargo run -p cleo-cli -- run 'printf 8 || expect: 8'</code></p>

<p align="center"><strong>Inspect the complete evidence record</strong></p>

<p align="center"><code>cargo run -p cleo-cli -- run 'printf 8 || expect: 8' --json</code></p>

<p align="center"><strong>Exercise an honest failure</strong></p>

<p align="center"><code>cargo run -p cleo-cli -- run 'printf 8 || expect: 999'</code></p>

<p align="center">
  The final command exits non-zero after exhausting the prototype retry budget and reports the exact failed check.
</p>

<br />

<h2 id="project-status" align="center">What works today</h2>

<table align="center">
  <tr>
    <td align="center"><strong>✓ Deterministic planning</strong><br />One offline shell task from a compact goal syntax.</td>
    <td align="center"><strong>✓ Static routing</strong><br />A replaceable router selects the local executor.</td>
    <td align="center"><strong>✓ Tool execution</strong><br />A registered shell tool runs through the executor boundary.</td>
  </tr>
  <tr>
    <td align="center"><strong>✓ Output evaluation</strong><br />Exit-code, non-empty-output, and substring checks.</td>
    <td align="center"><strong>✓ Failure evidence</strong><br />Categorized tool and verification failures.</td>
    <td align="center"><strong>✓ Structured records</strong><br />Human summaries or complete JSON run output.</td>
  </tr>
</table>

<p align="center">
  <strong>Version 0.0.1 is intentionally offline and deterministic.</strong><br />
  It is not yet an LLM-agent platform, persistent daemon, sandbox, web dashboard, or production service.
</p>

<br />

<h2 id="architecture" align="center">Six layers, one set of contracts</h2>

<p align="center">
  Cross-layer contracts live in <a href="crates/cleo-types/src/lib.rs"><code>cleo-types</code></a>.
  Concrete implementations can change without rewriting Cleo's domain model.
</p>

<table align="center">
  <thead>
    <tr>
      <th align="center">Layer</th>
      <th align="center">Today</th>
      <th align="center">Designed extension</th>
    </tr>
  </thead>
  <tbody>
    <tr><td align="center"><strong>Interface</strong></td><td align="center"><code>cleo-cli</code> + daemon scaffold</td><td align="center">CLI · API · dashboard · SDK · IDE</td></tr>
    <tr><td align="center"><strong>Orchestration</strong></td><td align="center"><code>HeuristicPlanner</code> + <code>StaticRouter</code></td><td align="center">LLM planner · policy routing · human review</td></tr>
    <tr><td align="center"><strong>Tools</strong></td><td align="center"><code>ShellTool</code> + in-memory registry</td><td align="center">Browser · GitHub · database · email</td></tr>
    <tr><td align="center"><strong>Execution</strong></td><td align="center"><code>LocalExecutor</code></td><td align="center">Docker · microVM · WASI · remote workers</td></tr>
    <tr><td align="center"><strong>State & memory</strong></td><td align="center"><code>InMemoryStateStore</code> + memory trait</td><td align="center">Event ledger · SQLite/Postgres · semantic memory</td></tr>
    <tr><td align="center"><strong>Evaluation</strong></td><td align="center"><code>ShellEvaluator</code> + <code>LogObserver</code></td><td align="center">Policy · reference · model · security evaluators</td></tr>
  </tbody>
</table>

<p align="center">
  <a href="docs/ARCHITECTURE.md"><strong>Read the architecture</strong></a>
  &nbsp;·&nbsp;
  <a href="docs/DECISIONS.md"><strong>Read the ADRs</strong></a>
</p>

<br />

<h2 align="center">Workspace map</h2>

<table align="center">
  <tr><td align="center"><code>cleo-types</code></td><td align="center">Domain model and shared traits</td></tr>
  <tr><td align="center"><code>cleo-orchestrator</code></td><td align="center">Planner, router, retries, and control loop</td></tr>
  <tr><td align="center"><code>cleo-tools</code></td><td align="center">Tool registry and shell tool</td></tr>
  <tr><td align="center"><code>cleo-exec</code></td><td align="center">Current local executor boundary</td></tr>
  <tr><td align="center"><code>cleo-state</code></td><td align="center">Current in-memory state store</td></tr>
  <tr><td align="center"><code>cleo-eval</code></td><td align="center">Deterministic evaluator and observer</td></tr>
  <tr><td align="center"><code>cleo-cli</code></td><td align="center">Working command-line interface</td></tr>
  <tr><td align="center"><code>cleo-daemon</code></td><td align="center">Future service boundary scaffold</td></tr>
</table>

<br />

<h2 align="center">Road to reliable autonomy</h2>

<p align="center">
  <kbd>EVENT LEDGER</kbd>&nbsp; → &nbsp;<kbd>SAFE JUDGEMENT</kbd>&nbsp; → &nbsp;<kbd>DAEMON</kbd>&nbsp; → &nbsp;<kbd>LLM PLANNER</kbd>&nbsp; → &nbsp;<kbd>ISOLATION</kbd>&nbsp; → &nbsp;<kbd>LEARNING LOOP</kbd>
</p>

<p align="center">
  The roadmap prioritizes changes that are cheap now and dangerous to retrofit later:<br />
  effect-aware retries, event-sourced persistence, enforceable permissions, tenancy, cancellation, and redaction.
</p>

<p align="center"><a href="docs/PLAN.md"><strong>Explore the pressure-tested roadmap →</strong></a></p>

<br />

<h2 align="center">Security boundary</h2>

<table align="center">
  <tr>
    <td align="center">
      <strong>⚠ The current <code>LocalExecutor</code> is not a sandbox.</strong><br /><br />
      <code>cleo run</code> executes the supplied shell command with your user's permissions in the current directory.<br />
      Run only commands you understand. Never expose the prototype directly to untrusted input.
    </td>
  </tr>
</table>

<br />

<h2 align="center">Development</h2>

<p align="center"><strong>Run the complete local quality gate</strong></p>

<table align="center">
  <tr>
    <td>

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p cleo-cli -- run 'printf 8 || expect: 8' --json
```

  </td>
  </tr>
</table>

<br />

<div align="center">

<h2>Build the layer that knows when an agent is actually done.</h2>

<p>
  Cleo is early. Focused issues and pull requests are welcome—especially around<br />
  event-sourced state, safe retry semantics, executor isolation, and evaluation contracts.
</p>

<a href="https://github.com/Fahrnetic/cleo/issues"><strong>Open an issue</strong></a>
&nbsp;·&nbsp;
<a href="docs/ARCHITECTURE.md"><strong>Study the design</strong></a>
&nbsp;·&nbsp;
<a href="LICENSE"><strong>Apache 2.0</strong></a>

<br /><br />

<sub>Built in Rust for agents that need evidence, not applause.</sub>

</div>
