//! Layer 2 — Orchestration & Judgement (the brain).
//!
//! The orchestrator decides which tool handles a task, which executor runs it,
//! whether the result needs review, when to retry, when to escalate to a human,
//! and when the task is actually finished. It talks to every other layer *only*
//! through the traits in `cleo-types`, so any layer can be swapped underneath it.
//!
//! This module also ships the two default judgement components used by the
//! initial slice: [`HeuristicPlanner`] and [`StaticRouter`]. Both are offline
//! and deterministic — the seam where an LLM-backed planner/router (a Python
//! skill over the API) plugs in is the trait, not the struct.

use async_trait::async_trait;
use chrono::Utc;
use cleo_types::{
    new_id, CleoError, Decision, DecisionKind, Evaluator, Executor, Failure, FailureCategory, Goal,
    Observer, Plan, Planner, Result, Route, Router, Run, RunStatus, StateStore, Task, TaskStatus,
    Tool, ToolContext, ToolRegistry, Verdict,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Default judgement components
// ---------------------------------------------------------------------------

/// A deterministic, offline planner. It maps a goal into a single shell task,
/// following a tiny convention so the loop is useful today without a model:
///
///   * `"run: <cmd>"`        -> task runs `<cmd>`
///   * `"<cmd> || expect: X"`-> task runs `<cmd>` and Layer 6 checks stdout ⊇ X
///   * anything else         -> treated verbatim as the shell command
///
/// Replace with an `LlmPlanner` that decomposes goals into multi-tool DAGs.
pub struct HeuristicPlanner;

#[async_trait]
impl Planner for HeuristicPlanner {
    async fn plan(&self, goal: &Goal) -> Result<Plan> {
        let raw = goal.text.trim();
        let (cmd_part, expect) = match raw.split_once("|| expect:") {
            Some((c, e)) => (c.trim(), Some(e.trim().to_string())),
            None => (raw, None),
        };
        let cmd = cmd_part.strip_prefix("run:").unwrap_or(cmd_part).trim();
        if cmd.is_empty() {
            return Err(CleoError::Planning("empty goal".into()));
        }

        let mut input = serde_json::json!({ "cmd": cmd });
        if let Some(e) = expect {
            input["expect"] = serde_json::Value::String(e);
        }

        let task = Task::new(format!("shell: {cmd}"), "shell", input);
        Ok(Plan {
            goal_id: goal.id,
            tasks: vec![task],
            created_at: Utc::now(),
        })
    }
}

/// A fixed routing policy: everything goes to one model id and the local
/// executor, with a retry budget. A real `PolicyRouter` would weigh quality vs
/// speed vs price vs privacy vs context-length vs local-hardware availability
/// vs task specialization — but the decision it returns has this exact shape.
pub struct StaticRouter {
    pub model: String,
    pub executor: String,
    pub max_attempts: u32,
}

impl Default for StaticRouter {
    fn default() -> Self {
        StaticRouter {
            model: "offline/heuristic".into(),
            executor: "local".into(),
            max_attempts: 2,
        }
    }
}

#[async_trait]
impl Router for StaticRouter {
    async fn route(&self, _task: &Task) -> Result<Route> {
        Ok(Route {
            model: self.model.clone(),
            executor: self.executor.clone(),
            needs_review: false,
            max_attempts: self.max_attempts,
        })
    }
}

// ---------------------------------------------------------------------------
// The orchestrator
// ---------------------------------------------------------------------------

/// Wires the six layers together and drives a run to completion. Everything it
/// holds is a trait object, so the CLI, the daemon, and tests all construct it
/// the same way with whatever concrete impls they want.
pub struct Orchestrator {
    pub planner: Box<dyn Planner>,
    pub router: Box<dyn Router>,
    pub registry: Box<dyn ToolRegistry>,
    pub executors: HashMap<String, Box<dyn Executor>>,
    pub evaluator: Box<dyn Evaluator>,
    pub store: Arc<dyn StateStore>,
    pub observer: Box<dyn Observer>,
    pub working_dir: PathBuf,
}

impl Orchestrator {
    /// Execute a goal end-to-end and return the complete, persisted run record.
    pub async fn run(&self, goal: Goal) -> Result<Run> {
        let mut run = Run::new(goal);
        self.observer.event(run.id, "run.start", &run.goal.text);

        // --- Plan (Layer 2) --------------------------------------------------
        run.status = RunStatus::Running;
        let plan = self.planner.plan(&run.goal).await?;
        self.observer.event(
            run.id,
            "plan.ready",
            &format!("{} task(s)", plan.tasks.len()),
        );
        run.plan = Some(plan.clone());

        // --- Execute each task ----------------------------------------------
        let mut all_ok = true;
        for mut task in plan.tasks {
            let ok = self.run_task(&mut run, &mut task).await?;
            if !ok {
                all_ok = false;
                break; // stop on first hard failure for the initial slice
            }
        }

        // --- Finish (Layer 2 judgement) -------------------------------------
        run.status = if all_ok {
            RunStatus::Succeeded
        } else {
            RunStatus::Failed
        };
        run.decisions.push(Decision {
            id: new_id(),
            task_id: None,
            kind: DecisionKind::Finish { success: all_ok },
            rationale: if all_ok {
                "all tasks passed evaluation".into()
            } else {
                "a task failed evaluation after exhausting retries".into()
            },
            at: Utc::now(),
        });
        run.ended_at = Some(Utc::now());
        self.observer
            .event(run.id, "run.end", &format!("{:?}", run.status));

        // --- Persist (Layer 5) ----------------------------------------------
        self.store.save_run(&run).await?;
        Ok(run)
    }

    /// Route, execute-with-retry, evaluate, and record a single task. Returns
    /// whether the task ultimately passed.
    async fn run_task(&self, run: &mut Run, task: &mut Task) -> Result<bool> {
        // Route (Layer 2).
        let route = self.router.route(task).await?;
        run.decisions.push(Decision {
            id: new_id(),
            task_id: Some(task.id),
            kind: DecisionKind::RouteModel(route.model.clone()),
            rationale: format!("router selected model `{}`", route.model),
            at: Utc::now(),
        });
        run.decisions.push(Decision {
            id: new_id(),
            task_id: Some(task.id),
            kind: DecisionKind::RouteExecutor(route.executor.clone()),
            rationale: format!("router selected executor `{}`", route.executor),
            at: Utc::now(),
        });

        let executor = self.executors.get(&route.executor).ok_or_else(|| {
            CleoError::Execution(format!("no executor named `{}`", route.executor))
        })?;
        let tool: &dyn Tool = self
            .registry
            .get(&task.tool)
            .ok_or_else(|| CleoError::UnknownTool(task.tool.clone()))?;

        let ctx = ToolContext {
            run_id: run.id,
            task_id: task.id,
            permissions: run.goal.constraints.clone(),
            working_dir: self.working_dir.clone(),
        };

        for attempt in 1..=route.max_attempts {
            task.status = TaskStatus::Running;
            self.observer.event(
                run.id,
                "task.exec",
                &format!(
                    "attempt {}/{}: {}",
                    attempt, route.max_attempts, task.description
                ),
            );

            // Execute (Layer 4 -> Layer 3).
            let output = match executor.execute(task, tool, &ctx).await {
                Ok(o) => o,
                Err(e) => {
                    run.failures.push(Failure {
                        task_id: Some(task.id),
                        category: FailureCategory::ToolError,
                        detail: e.to_string(),
                        at: Utc::now(),
                    });
                    self.observer.event(run.id, "task.error", &e.to_string());
                    self.maybe_retry(run, task, attempt, route.max_attempts);
                    continue;
                }
            };

            run.cost.add(&output.cost);
            run.artifacts.extend(output.artifacts.clone());

            // Evaluate (Layer 6).
            let eval = self.evaluator.evaluate(task, &output).await?;
            self.observer.event(
                run.id,
                "task.eval",
                &format!("{:?} score={:.2}", eval.verdict, eval.score),
            );
            run.evaluations.push(eval.clone());

            if eval.verdict == Verdict::Pass {
                task.status = TaskStatus::Succeeded;
                return Ok(true);
            }

            // Verification failed — record where, then decide to retry.
            let where_failed = eval
                .checks
                .iter()
                .filter(|c| !c.passed)
                .map(|c| format!("{}: {}", c.name, c.detail))
                .collect::<Vec<_>>()
                .join("; ");
            run.failures.push(Failure {
                task_id: Some(task.id),
                category: FailureCategory::VerificationFailed,
                detail: where_failed,
                at: Utc::now(),
            });
            self.maybe_retry(run, task, attempt, route.max_attempts);
        }

        task.status = TaskStatus::Failed;
        Ok(false)
    }

    fn maybe_retry(&self, run: &mut Run, task: &Task, attempt: u32, max: u32) {
        if attempt < max {
            run.decisions.push(Decision {
                id: new_id(),
                task_id: Some(task.id),
                kind: DecisionKind::Retry {
                    attempt: attempt + 1,
                },
                rationale: "evaluation did not pass; retrying".into(),
                at: Utc::now(),
            });
        }
    }
}
