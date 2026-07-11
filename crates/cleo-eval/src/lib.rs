//! Layer 6 — Evaluation & Observability.
//!
//! Answers the questions the design poses: did the agent actually succeed? did
//! it hallucinate? was sensitive info exposed? This crate ships a deterministic
//! evaluator for shell results plus a logging observer. Model-graded and
//! reference-based evaluators plug in behind the same [`Evaluator`] trait.

use async_trait::async_trait;
use chrono::Utc;
use cleo_types::{
    Check, Evaluation, Evaluator, Observer, Result, RunId, Task, ToolOutput, Verdict,
};

/// Verifies a shell task's output. Instead of trusting the model's word that a
/// task "worked", we inspect the actual result: exit code, and — when the task
/// input carries an `expect` hint — whether stdout contains what it should.
///
/// The `checks` it emits are the "show you exactly where it failed" surface.
pub struct ShellEvaluator;

#[async_trait]
impl Evaluator for ShellEvaluator {
    async fn evaluate(&self, task: &Task, output: &ToolOutput) -> Result<Evaluation> {
        let mut checks = Vec::new();

        let exit_code = output
            .value
            .get("exit_code")
            .and_then(|v| v.as_i64())
            .unwrap_or(-1);
        let stdout = output
            .value
            .get("stdout")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let stderr = output
            .value
            .get("stderr")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        // Check 1: process exited cleanly.
        checks.push(Check {
            name: "exit_code_zero".into(),
            passed: exit_code == 0,
            detail: format!("exit code was {exit_code}"),
        });

        // Check 2: produced *some* output (empty output on a "do work" task is
        // a common silent failure / hallucinated success).
        checks.push(Check {
            name: "nonempty_output".into(),
            passed: !stdout.trim().is_empty(),
            detail: if stdout.trim().is_empty() {
                format!("stdout was empty; stderr: {}", first_line(stderr))
            } else {
                format!("{} bytes of stdout", stdout.len())
            },
        });

        // Check 3: optional expectation supplied by the planner.
        if let Some(expect) = task.input.get("expect").and_then(|v| v.as_str()) {
            checks.push(Check {
                name: "output_contains_expected".into(),
                passed: stdout.contains(expect),
                detail: format!("expected stdout to contain {expect:?}"),
            });
        }

        let passed = checks.iter().all(|c| c.passed);
        let score = checks.iter().filter(|c| c.passed).count() as f32 / checks.len() as f32;
        let verdict = if passed { Verdict::Pass } else { Verdict::Fail };

        Ok(Evaluation {
            task_id: task.id,
            verdict,
            score,
            checks,
            at: Utc::now(),
        })
    }
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").to_string()
}

/// Streams structured events to stderr. Swap for an OTLP/JSONL sink in prod.
pub struct LogObserver;

impl Observer for LogObserver {
    fn event(&self, run_id: RunId, kind: &str, detail: &str) {
        eprintln!("[{}] {:<16} {}", &run_id.to_string()[..8], kind, detail);
    }
}
