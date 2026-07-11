//! Layer 5 — State, Memory & Artifacts.
//!
//! Two distinct stores, on purpose:
//!
//!   * [`StateStore`] — the authoritative, structured, *reproducible* ledger.
//!     Goal, plan, tasks, deps, decisions, artifacts, evaluations, failures,
//!     costs, permissions, final state. SQLite to start (see below). This is
//!     the audit trail you can replay a run from.
//!
//!   * [`Memory`] — semantic / episodic recall backed by Hindsight
//!     (github: vectorize-io/hindsight, MIT). "What was tried, what failed
//!     before, which knowledge is trustworthy." Fuzzy, not authoritative.
//!
//! This scaffold ships in-memory implementations of both so the end-to-end loop
//! runs today. The production impls are the immediate next step:
//!   * `SqliteStore`     — `rusqlite` bundled; one row per record, append-only.
//!   * `HindsightMemory` — talks to a local Hindsight server over MCP.

use async_trait::async_trait;
use cleo_types::{Memory, Result, Run, RunId, StateStore};
use std::collections::HashMap;
use std::sync::Mutex;

/// A thread-safe in-memory ledger. Correct behaviour, no durability. Replaced
/// by `SqliteStore` without touching any caller.
#[derive(Default)]
pub struct InMemoryStateStore {
    runs: Mutex<HashMap<RunId, Run>>,
}

impl InMemoryStateStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl StateStore for InMemoryStateStore {
    async fn save_run(&self, run: &Run) -> Result<()> {
        self.runs.lock().unwrap().insert(run.id, run.clone());
        Ok(())
    }

    async fn load_run(&self, id: RunId) -> Result<Option<Run>> {
        Ok(self.runs.lock().unwrap().get(&id).cloned())
    }

    async fn list_runs(&self) -> Result<Vec<RunId>> {
        Ok(self.runs.lock().unwrap().keys().copied().collect())
    }
}

/// Placeholder memory that retains but recalls nothing meaningful yet. Swapped
/// for `HindsightMemory` once the MCP client lands.
#[derive(Default)]
pub struct NullMemory {
    log: Mutex<Vec<(String, String)>>,
}

impl NullMemory {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl Memory for NullMemory {
    async fn retain(&self, scope: &str, content: &str) -> Result<()> {
        self.log
            .lock()
            .unwrap()
            .push((scope.to_string(), content.to_string()));
        Ok(())
    }

    async fn recall(&self, _scope: &str, _query: &str, _k: usize) -> Result<Vec<String>> {
        // Hindsight does the real hybrid retrieval; the null impl recalls nothing.
        Ok(Vec::new())
    }
}
