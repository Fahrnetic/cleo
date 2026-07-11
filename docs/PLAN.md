# Cleo — The Revised Plan

*A pressure-test of the initial architecture (README.md, ARCHITECTURE.md,
DECISIONS.md, and the crate scaffolding), what it got wrong, what's missing,
and the strongest ordering of work from here.*

---

## Part 1 — What survives scrutiny

**The 6-layer decomposition survives.** Interface / Judgement / Tools /
Execution / State / Evaluation are genuinely different concerns with different
change velocities, different failure modes, and different hiring profiles. No
layer should be merged into another.

**Traits-only boundaries survive.** `cleo-types` as a dependency-free domain
crate that everything implements against is the single best structural decision
in the scaffold. It's what makes every criticism below *fixable* without a
rewrite.

**The ledger/memory split survives.** Exact-replayable SQLite ledger vs fuzzy
Hindsight recall answer different questions ("what happened" vs "what have we
learned") and conflating them would poison one or the other. Keep ADR-0005.

**The daemon-owned orchestrator survives.** One control loop, N thin clients.

## Part 2 — Where the current design is actually wrong

These are not future features. They are flaws in what's already written, and
they're cheap to fix now and brutal to fix later.

### 2.1 Retries are unsafe (the worst flaw)

The orchestrator retries any failed task blindly. `ShellTool` today, fine. The
moment Layer 3 grows `email`, `wallet`, `github` — a retry after an ambiguous
failure **double-sends the email, double-spends the wallet**. Agents that touch
the real world must never have generic retry.

**Fix:** every `Tool` declares an *effect class*:

```rust
enum Effect { Pure, ReadOnly, Idempotent, Mutating }
```

The orchestrator's retry judgement keys off it: `Pure`/`ReadOnly` retry freely;
`Idempotent` retries with the same idempotency key; `Mutating` **never
auto-retries** — it either verifies-then-decides or escalates to a human. This
single enum is the difference between "agent infrastructure" and "incident
generator."

### 2.2 Persistence happens at the end of a run

`store.save_run(&run)` runs once, after the loop. A crash, OOM, or `kill -9`
mid-run loses *everything* — the exact moment you most need the ledger. And
"reproducible record" written after the fact is a summary, not a record.

**Fix:** event-source the ledger. Append `RunEvent`s (decision made, task
started, output received, evaluation recorded, failure categorized) *as they
happen*, in a WAL-mode SQLite. `Run` becomes a fold over events. Crash recovery,
live dashboards, and audit immutability all fall out of this one change for free.

### 2.3 `Executor::execute(&dyn Tool)` cannot cross an isolation boundary

The trait hands the executor a live Rust trait object. That works in-process
only. A `DockerExecutor` or `WasiExecutor` cannot ship a `&dyn Tool` into a
container — meaning the current signature structurally prevents the entire
Layer-4 roadmap.

**Fix:** executors take a serialized `Invocation { tool_name, input, limits,
credentials_ref }` and return a serialized result. In-process executors resolve
the tool from a registry on their side; sandboxed executors resolve it from the
registry *inside* the sandbox. The tool moves to where the isolation is, never
the reverse.

### 2.4 Permissions are decorative

`ToolContext.permissions` is a `Vec<String>` copied from goal constraints and
read by nothing. That's a placeholder pretending to be a security model.

**Fix:** a real policy check at the two chokepoints — before a tool call
(capability grant: which tool, which scope, spend ceiling) and before an
executor launch (isolation floor for this effect class: a `Mutating` financial
tool may not run in `LocalExecutor`). Deny-by-default. This is the seam where
enterprise buyers will ask their first ten questions.

### 2.5 Single-tenant assumptions are being baked in silently

No `tenant_id`, no `actor` on any record. Retrofitting tenancy onto a ledger is
one of the classic most-expensive migrations in infrastructure history.

**Fix now, cheaply:** `tenant: TenantId`, `actor: Actor` (human | agent |
scheduler) on `Run` and on every event. A single default tenant is fine for
months. The columns existing is what matters.

### 2.6 The closed `FailureCategory` enum will ossify

Nine variants chosen before seeing real failures will be wrong in six months,
and migrating a closed enum that ships in a ledger is painful.

**Fix:** keep the closed enum (it's what makes the data aggregatable) but add
`taxonomy_version: u16` and `subcategory: Option<String>` for the long tail.
Promote recurring subcategories into the enum via versioned migrations. The
taxonomy is a *living asset* — treat it like a schema, not a constant.

## Part 3 — Challenging the moat thesis

> "We understand how agents fail across millions of real tasks."

**The honest problem:** this is an *outcome* of distribution, not a starting
asset. Every serious agent platform will claim it; several will have more
volume. Two sharper things make it defensible:

1. **The corpus must be structured and comparable, not logs.** Everyone has
   traces. Almost nobody has *categorized, verified, cross-run-linked failure
   records tied to the decision that caused them*. Cleo's schema already links
   `Decision → Task → Evaluation → Failure` — that join is the moat's data
   model. Guard its quality obsessively.
2. **The loop must close.** Data isn't a moat; the *repair behaviors it powers*
   are: router down-ranks a model for a task family after N categorized
   failures; planner injects known-failure guards recalled from memory;
   evaluator adds a check that has caught this category before. Each closed
   loop compounds; that compounding is the defensibility.

**Also:** a failure corpus is a liability until proven otherwise — failure
records contain user data, secrets in stderr, PII in prompts. Cross-tenant
learning requires scrubbing + consent + aggregation boundaries *designed in*,
or the moat is a GDPR incident. This belongs in the schema work, not in a
compliance sprint two years from now.

**Bootstrap sequencing (realistic):** instrument perfectly from run #1 (done) →
close the loop on *your own* usage → dogfood on real work daily → widen to
design partners whose failure data you may learn from contractually → then the
"millions of tasks" claim earns itself.

## Part 4 — Judgement calls, re-examined

**Rust core / Python skills / TS surfaces — keep, with one rule.** The split is
right, but polyglot costs are real. Rule: Python never links in (no PyO3);
skills run as an out-of-process *skill server* speaking the same proto as
everything else. It's slower by a hop and immeasurably better for isolation,
deployment, and version skew. The LLM planner must also ship with golden-file
tests and a deterministic offline fallback (the `HeuristicPlanner` never dies —
it becomes the degraded mode).

**Hindsight — keep, but demote to optional.** It's a Docker-compose stack; it
must not be a hard dependency for `cleo run` to work. `Memory` is already a
trait: ship a trivial SQLite-FTS fallback impl, treat Hindsight as the premium
backend. Decide-by-measuring later whether to keep, wrap, or replace it.

**gRPC — yes, but Unix socket first, versioned proto from day one.** Add
`api_version` to every message envelope now; it costs nothing and prevents the
classic v0-clients-forever problem.

**Sequential single-task plans — fine for now, but the `Plan` type already has
`depends_on`.** The orchestrator should grow real DAG scheduling (ready-set
execution, parallel fan-out, join-and-review) when the LLM planner lands, not
before. Don't build a scheduler for a planner that emits one task.

**`NeedsHuman` is defined but unreachable.** Human-in-the-loop is not a UI
feature; it's an orchestrator state machine feature (pause run, persist,
resume-on-approval). It becomes reachable the moment `Mutating` tools exist —
i.e., milestone 2, not milestone 8.

## Part 5 — What was missing entirely

| Concern | Disposition |
|---|---|
| **AuthN/AuthZ** | Daemon socket = OS perms now; token auth lands with gRPC. Policy engine (2.4) is the authz core. |
| **Multi-tenancy** | Columns now (2.5), enforcement at policy layer, isolation at executor layer. |
| **Secrets** | Tools get `credentials_ref`, never raw secrets in the ledger or in inputs. Backed by OS keychain → vault later. Redaction pass before any event is persisted. |
| **Billing/quotas** | `Cost` already accrues per-run. Add per-tenant budgets enforced by the router *before* work runs, not reported after. |
| **Cancellation** | Every layer boundary takes a cancel token. Retrofit is miserable; add to the trait signatures in the next breaking pass. |
| **Streaming** | `Tool` returns one value today. Long tools (browser sessions, builds) need progress events — same event bus as 2.2. |
| **Scheduled jobs** | A scheduler is just another Layer-1 client of the daemon. Zero new architecture; explicitly *not* a special layer. |
| **Supply-chain trust of tools** | Registry entries get provenance + permission manifests; WASI milestone is where enforcement gets real. |
| **Security review** | The scaffold's `sh -c` shell tool is arbitrary code execution by design. Fine for local dev; the policy engine + Docker executor are the gate before any second user exists. |

## Part 6 — The revised milestones

Ordering principle: **fix what's cheap-now-brutal-later first; make the ledger
real second; make judgement real third; make isolation real before anyone else
touches it.**

- **M0 — Schema corrections** *(days)*
  Effect classes on `Tool`; `Invocation` replaces `&dyn Tool` in `Executor`;
  `tenant`/`actor`/`taxonomy_version` fields; cancel tokens in trait
  signatures. One deliberate breaking pass while there are zero users.
- **M1 — Event-sourced SQLite ledger** *(the real foundation)*
  Append-only events, WAL, `Run` = fold(events), crash-resume, `cleo runs` /
  `cleo show <id>` replay. Redaction pass on persist.
- **M2 — Judgement v1: retry safety, policy engine v0, human-in-the-loop**
  Effect-aware retry; deny-by-default capability checks; pause/resume runs with
  `NeedsHuman`; per-tenant budget ceilings in the router.
- **M3 — Daemon + Unix-socket IPC** — CLI becomes a thin client; versioned
  proto; streaming `RunEvent`s (the dashboard's future feed).
- **M4 — LLM planner + policy router (Python skill server)**
  Multi-task DAG plans; DAG scheduler with parallel fan-out + review joins;
  golden tests; deterministic fallback always available.
- **M5 — DockerExecutor** — real isolation, resource/network caps; policy
  engine maps effect class → isolation floor. Gate for any non-Zach user.
- **M6 — Memory** — SQLite-FTS fallback impl first, Hindsight as premium
  backend; recall injected into planning ("this failed before because…").
- **M7 — The moat loop v0** — failure-corpus analytics; router down-ranking,
  planner guards, evaluator check-injection driven by categorized failures.
  *This is the company; everything above is its prerequisites.*
- **M8 — Dashboard + SDK** — TS thin clients over the streaming proto; the
  failure-taxonomy view is the hero screen, not an afterthought.
- **M9 — WASI plugin tools, GPU/remote workers, scheduler client.**

## Part 7 — The three risks that actually kill this

1. **Building platform before proof.** Six layers can absorb a year with no
   user-visible magic. Antidote: after M2, every milestone must demo on a real
   task Zach actually needs done weekly. The platform is only allowed to grow
   behind a working product.
2. **The moat loop never closing.** Collecting failures is easy; *acting* on
   them (M7) is the hard, differentiating part. If M7 keeps slipping, the moat
   thesis is dead and Cleo is a nice orchestrator among fifty. Protect M7's
   priority with your life.
3. **Unsafe autonomy incident.** One double-spent wallet or leaked credential
   ends trust permanently. That's why M0/M2/M5 (effects, policy, isolation)
   sit *before* the exciting AI milestones. Boring on purpose.

---

*Supersedes the roadmap section of ARCHITECTURE.md. Decisions herein to be
promoted into DECISIONS.md as ADR-0006…ADR-0012 as they're implemented.*
