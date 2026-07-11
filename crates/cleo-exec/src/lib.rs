//! Layer 4 — Execution.
//!
//! The executor owns *where* work runs and how isolated it is. Today we ship
//! [`LocalExecutor`], which runs tools in the daemon's own process — zero
//! isolation, fine for a trusted local dev loop. The trait boundary is drawn so
//! that `DockerExecutor`, `MicroVmExecutor`, `WasiExecutor`, and remote
//! `GpuWorkerExecutor` slot in without the orchestrator or tools changing.

use async_trait::async_trait;
use cleo_types::{Executor, Result, Task, Tool, ToolContext, ToolOutput};

/// Runs a tool directly, in-process. No sandbox.
///
/// Isolation roadmap (each is a future `impl Executor`):
///   * `DockerExecutor`   — one container per task, capped cpu/mem/net.
///   * `MicroVmExecutor`  — firecracker microVM for hostile workloads.
///   * `WasiExecutor`     — WASM/WASI for high-isolation, deterministic plugins.
///   * `RemoteExecutor`   — dispatch to a GPU worker / cloud instance.
pub struct LocalExecutor;

#[async_trait]
impl Executor for LocalExecutor {
    fn name(&self) -> &str {
        "local"
    }

    async fn execute(
        &self,
        _task: &Task,
        tool: &dyn Tool,
        ctx: &ToolContext,
    ) -> Result<ToolOutput> {
        // In a sandboxed executor this is where we'd spin up the boundary,
        // stream the tool call into it, enforce resource limits, and tear it
        // down. Local execution just forwards the call.
        tool.call(&_task.input, ctx).await
    }
}
