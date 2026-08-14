//! Layer 3 — Tools & Integrations.
//!
//! "Agents need hands, not merely thoughts." Every capability an agent can use
//! — shell, browser, github, email, wallets, image/video gen, an internal
//! company system — is a [`Tool`]. This crate ships a minimal but *real* shell
//! tool plus an in-memory registry. New integrations are added by implementing
//! the trait and registering them; nothing else in the system changes.

use async_trait::async_trait;
use chrono::Utc;
use cleo_types::{
    new_id, Artifact, CleoError, Cost, Result, Tool, ToolContext, ToolOutput, ToolRegistry,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// Runs a shell command. This is the workhorse for the initial vertical slice:
/// it performs genuinely useful work and returns a fully-inspectable result
/// (stdout, stderr, exit code) that Layer 6 can verify.
pub struct ShellTool;

#[async_trait]
impl Tool for ShellTool {
    fn name(&self) -> &str {
        "shell"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "cmd": { "type": "string", "description": "command line to run" }
            },
            "required": ["cmd"]
        })
    }

    async fn call(&self, input: &Value, ctx: &ToolContext) -> Result<ToolOutput> {
        let cmd = input
            .get("cmd")
            .and_then(Value::as_str)
            .ok_or_else(|| CleoError::Tool {
                tool: "shell".into(),
                reason: "missing `cmd` string in input".into(),
            })?;

        let started = std::time::Instant::now();
        let output = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .current_dir(&ctx.working_dir)
            .output()
            .await
            .map_err(|e| CleoError::Tool {
                tool: "shell".into(),
                reason: e.to_string(),
            })?;
        let wall_ms = started.elapsed().as_millis() as u64;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let code = output.status.code().unwrap_or(-1);

        let mut hasher = Sha256::new();
        hasher.update(stdout.as_bytes());
        let sha = format!("{:x}", hasher.finalize());

        let value = json!({
            "cmd": cmd,
            "exit_code": code,
            "stdout": stdout,
            "stderr": stderr,
        });

        let artifact = Artifact {
            id: new_id(),
            task_id: Some(ctx.task_id),
            kind: "stdout".into(),
            uri: format!(
                "inline:{}",
                truncate(value["stdout"].as_str().unwrap_or(""), 4000)
            ),
            sha256: Some(sha),
            at: Utc::now(),
        };

        Ok(ToolOutput {
            value,
            artifacts: vec![artifact],
            cost: Cost {
                wall_ms,
                ..Default::default()
            },
        })
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.len() <= n {
        s.to_string()
    } else {
        format!("{}…", &s[..n])
    }
}

/// A simple name -> tool map. Real deployments would load these from a manifest
/// and scope them by permission, but the interface is what matters.
#[derive(Default)]
pub struct InMemoryToolRegistry {
    tools: HashMap<String, Box<dyn Tool>>,
}

impl InMemoryToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_defaults() -> Self {
        let mut r = Self::new();
        r.register(Box::new(ShellTool));
        r
    }

    pub fn register(&mut self, tool: Box<dyn Tool>) {
        self.tools.insert(tool.name().to_string(), tool);
    }
}

impl ToolRegistry for InMemoryToolRegistry {
    fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools.get(name).map(|b| b.as_ref())
    }

    fn names(&self) -> Vec<String> {
        self.tools.keys().cloned().collect()
    }
}
