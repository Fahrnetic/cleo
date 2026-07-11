//! `cleo-types` — the shared domain model and the trait boundaries between
//! Cleo's six layers.
//!
//! This crate is deliberately dependency-light: it defines *what* the system is
//! (the state schema) and *the seams* between layers (the traits), but contains
//! almost no behaviour. Every other crate depends on this one; nothing here
//! depends on anything else in the workspace. That inversion is the whole point
//! — the layers only ever talk to each other through these types.
//!
//! Layer map:
//!   1. Interface        -> consumers of [`Orchestrator`] (cli/api/sdk/dashboard)
//!   2. Orchestration    -> [`Planner`], [`Router`], [`Orchestrator`]
//!   3. Tools            -> [`Tool`], [`ToolRegistry`]
//!   4. Execution        -> [`Executor`]
//!   5. State & Memory   -> [`StateStore`], [`Memory`]
//!   6. Eval & Observ.   -> [`Evaluator`], [`Observer`]

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

pub mod prelude {
    pub use super::{
        Artifact, Cost, Decision, DecisionKind, Evaluation, Executor, Failure, FailureCategory,
        Goal, Memory, Observer, Planner, Plan, Route, Router, Run, RunStatus, StateStore, Task,
        TaskStatus, Tool, ToolContext, ToolOutput, ToolRegistry, Evaluator, Verdict, CleoError,
        Result,
    };
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// The one error type that crosses layer boundaries. Each layer maps its own
/// internal failures into one of these variants so the orchestrator can make a
/// judgement (retry? re-route? escalate to a human?) without knowing the
/// details of any particular tool or executor.
#[derive(Debug, thiserror::Error)]
pub enum CleoError {
    #[error("planning failed: {0}")]
    Planning(String),
    #[error("routing failed: {0}")]
    Routing(String),
    #[error("unknown tool: {0}")]
    UnknownTool(String),
    #[error("tool `{tool}` failed: {reason}")]
    Tool { tool: String, reason: String },
    #[error("execution failed: {0}")]
    Execution(String),
    #[error("state store error: {0}")]
    State(String),
    #[error("evaluation error: {0}")]
    Evaluation(String),
    #[error("policy / permission denied: {0}")]
    PolicyDenied(String),
    #[error("run exhausted retries after {attempts} attempts")]
    RetriesExhausted { attempts: u32 },
    #[error(transparent)]
    Other(#[from] anyhow_like::AnyError),
}

/// Tiny stand-in so `CleoError` can wrap arbitrary boxed errors without pulling
/// `anyhow` into this leaf crate. (Kept minimal on purpose.)
pub mod anyhow_like {
    #[derive(Debug, thiserror::Error)]
    #[error("{0}")]
    pub struct AnyError(pub String);
}

pub type Result<T> = std::result::Result<T, CleoError>;

// ---------------------------------------------------------------------------
// Identifiers
// ---------------------------------------------------------------------------

pub type RunId = Uuid;
pub type GoalId = Uuid;
pub type TaskId = Uuid;
pub type ArtifactId = Uuid;

pub fn new_id() -> Uuid {
    Uuid::new_v4()
}

// ---------------------------------------------------------------------------
// Layer 5: the structured state schema
//
// This is the "more than a vector database" the design calls for. Everything a
// run touches lands here as an auditable, reproducible record: goal, plan,
// tasks, dependencies, decisions, artifacts, evaluations, failures, costs,
// permissions, final state.
// ---------------------------------------------------------------------------

/// What the user actually wants. The root of a run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goal {
    pub id: GoalId,
    pub text: String,
    /// Free-form constraints ("budget < $1", "no network", "must finish by X").
    #[serde(default)]
    pub constraints: Vec<String>,
    pub created_at: DateTime<Utc>,
}

impl Goal {
    pub fn new(text: impl Into<String>) -> Self {
        Goal {
            id: new_id(),
            text: text.into(),
            constraints: Vec::new(),
            created_at: Utc::now(),
        }
    }
}

/// A plan is an ordered/dependency-linked set of tasks the orchestrator will try
/// to execute to satisfy a goal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub goal_id: GoalId,
    pub tasks: Vec<Task>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub description: String,
    /// Which tool (Layer 3) this task invokes.
    pub tool: String,
    /// The input handed to the tool. Shape is defined by the tool's schema.
    pub input: Value,
    /// Tasks that must succeed before this one may run.
    #[serde(default)]
    pub depends_on: Vec<TaskId>,
    pub status: TaskStatus,
}

impl Task {
    pub fn new(description: impl Into<String>, tool: impl Into<String>, input: Value) -> Self {
        Task {
            id: new_id(),
            description: description.into(),
            tool: tool.into(),
            input,
            depends_on: Vec::new(),
            status: TaskStatus::Pending,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Skipped,
}

/// A judgement the orchestrator made. This is the audit trail of *why* the
/// system did what it did — the raw material for later "why did it fail" and
/// "which model performed best" analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decision {
    pub id: Uuid,
    pub task_id: Option<TaskId>,
    pub kind: DecisionKind,
    pub rationale: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "detail")]
pub enum DecisionKind {
    /// Picked a model for a task (the string is the model id).
    RouteModel(String),
    /// Picked an executor / isolation level.
    RouteExecutor(String),
    /// Decided the result needed a second look.
    RequireReview,
    /// Decided to retry after a failure.
    Retry { attempt: u32 },
    /// Gave up automation and asked a human.
    EscalateToHuman,
    /// Declared the run finished.
    Finish { success: bool },
}

/// Something a run produced: a file, a diff, a message, a dataset, an image.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artifact {
    pub id: ArtifactId,
    pub task_id: Option<TaskId>,
    pub kind: String,
    /// Where the bytes live (path, blob uri, or `inline:` for small content).
    pub uri: String,
    /// Content hash for reproducibility / dedupe.
    pub sha256: Option<String>,
    pub at: DateTime<Utc>,
}

/// Did the work actually succeed? Produced by Layer 6.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evaluation {
    pub task_id: TaskId,
    pub verdict: Verdict,
    /// 0.0..=1.0 confidence/quality score.
    pub score: f32,
    pub checks: Vec<Check>,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    Fail,
    Uncertain,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

/// A categorized failure. This taxonomy *is* the moat: we record how agents
/// fail across every real run so the system can learn to prevent and repair
/// those failures automatically.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Failure {
    pub task_id: Option<TaskId>,
    pub category: FailureCategory,
    pub detail: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureCategory {
    ToolError,
    Timeout,
    Hallucination,
    VerificationFailed,
    PolicyViolation,
    ModelError,
    ResourceExhausted,
    DependencyFailed,
    Unknown,
}

/// Accumulated cost of a run. Money, tokens, wall time — the numbers the router
/// optimizes against (quality vs speed vs price vs privacy).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Cost {
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub usd: f64,
    pub wall_ms: u64,
}

impl Cost {
    pub fn add(&mut self, other: &Cost) {
        self.tokens_in += other.tokens_in;
        self.tokens_out += other.tokens_out;
        self.usd += other.usd;
        self.wall_ms += other.wall_ms;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Planning,
    Running,
    Succeeded,
    Failed,
    NeedsHuman,
}

/// The complete, reproducible record of one run. This is the final state the
/// design asks us to persist — the single source of truth for what happened.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub id: RunId,
    pub goal: Goal,
    pub plan: Option<Plan>,
    pub status: RunStatus,
    pub decisions: Vec<Decision>,
    pub artifacts: Vec<Artifact>,
    pub evaluations: Vec<Evaluation>,
    pub failures: Vec<Failure>,
    pub cost: Cost,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

impl Run {
    pub fn new(goal: Goal) -> Self {
        Run {
            id: new_id(),
            goal,
            plan: None,
            status: RunStatus::Planning,
            decisions: Vec::new(),
            artifacts: Vec::new(),
            evaluations: Vec::new(),
            failures: Vec::new(),
            cost: Cost::default(),
            started_at: Utc::now(),
            ended_at: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Layer 2: Orchestration & Judgement
// ---------------------------------------------------------------------------

/// Turns a goal into a plan. The "thinking" half of an agent.
#[async_trait]
pub trait Planner: Send + Sync {
    async fn plan(&self, goal: &Goal) -> Result<Plan>;
}

/// A routing decision: for a given task, which model / executor / review policy.
/// This is where quality vs speed vs price vs privacy vs local-hardware
/// availability gets decided.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub model: String,
    pub executor: String,
    pub needs_review: bool,
    pub max_attempts: u32,
}

#[async_trait]
pub trait Router: Send + Sync {
    async fn route(&self, task: &Task) -> Result<Route>;
}

// ---------------------------------------------------------------------------
// Layer 3: Tools & Integrations — "agents need hands, not just thoughts"
// ---------------------------------------------------------------------------

/// Context handed to a tool at call time: which run/task, and the permissions
/// that scope what it may touch.
#[derive(Debug, Clone)]
pub struct ToolContext {
    pub run_id: RunId,
    pub task_id: TaskId,
    pub permissions: Vec<String>,
    pub working_dir: std::path::PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolOutput {
    /// Structured result of the tool call.
    pub value: Value,
    /// Any artifacts the tool produced.
    #[serde(default)]
    pub artifacts: Vec<Artifact>,
    pub cost: Cost,
}

/// A single capability an agent can invoke: shell, browser, github, email,
/// wallet, image-gen, an internal company system. Every integration is a `Tool`.
#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &str;
    /// JSON-schema describing the accepted `input`.
    fn input_schema(&self) -> Value;
    async fn call(&self, input: &Value, ctx: &ToolContext) -> Result<ToolOutput>;
}

pub trait ToolRegistry: Send + Sync {
    fn get(&self, name: &str) -> Option<&dyn Tool>;
    fn names(&self) -> Vec<String>;
}

// ---------------------------------------------------------------------------
// Layer 4: Execution — where the hands actually run
// ---------------------------------------------------------------------------

/// Runs a tool for a task inside some isolation boundary (local process today;
/// container / microVM / WASM-WASI later). The executor owns *where* work runs;
/// the tool owns *what* the work is.
#[async_trait]
pub trait Executor: Send + Sync {
    fn name(&self) -> &str;
    async fn execute(
        &self,
        task: &Task,
        tool: &dyn Tool,
        ctx: &ToolContext,
    ) -> Result<ToolOutput>;
}

// ---------------------------------------------------------------------------
// Layer 5: persistence + memory
// ---------------------------------------------------------------------------

/// The authoritative, structured, reproducible ledger (SQLite to start).
/// Append-only in spirit: you can always reconstruct exactly what happened.
#[async_trait]
pub trait StateStore: Send + Sync {
    async fn save_run(&self, run: &Run) -> Result<()>;
    async fn load_run(&self, id: RunId) -> Result<Option<Run>>;
    async fn list_runs(&self) -> Result<Vec<RunId>>;
}

/// Semantic / episodic memory (Hindsight). What was tried, what failed before,
/// which knowledge is trustworthy. Distinct from [`StateStore`]: this is fuzzy
/// recall, not the audit ledger.
#[async_trait]
pub trait Memory: Send + Sync {
    /// Store an experience for later recall.
    async fn retain(&self, scope: &str, content: &str) -> Result<()>;
    /// Recall the most relevant prior experiences for a query.
    async fn recall(&self, scope: &str, query: &str, k: usize) -> Result<Vec<String>>;
}

// ---------------------------------------------------------------------------
// Layer 6: Evaluation & Observability
// ---------------------------------------------------------------------------

/// Decides whether a task's output actually succeeded. Detects hallucination,
/// verification failure, exposure of sensitive info. Layer 6's core question:
/// "did the agent actually succeed?"
#[async_trait]
pub trait Evaluator: Send + Sync {
    async fn evaluate(&self, task: &Task, output: &ToolOutput) -> Result<Evaluation>;
}

/// Structured event sink for observability — every decision, tool call, and
/// evaluation flows through here so runs are reproducible and debuggable.
pub trait Observer: Send + Sync {
    fn event(&self, run_id: RunId, kind: &str, detail: &str);
}
