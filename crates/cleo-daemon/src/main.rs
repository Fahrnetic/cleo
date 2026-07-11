//! `cleo-daemon` — the long-lived host process for the orchestrator.
//!
//! Target architecture: the daemon owns one [`Orchestrator`], persists to the
//! SQLite ledger + Hindsight memory, and exposes it over a Unix socket (local)
//! and gRPC (remote). Every Layer-1 interface — CLI, web dashboard, API, SDK,
//! IDE extension, chat, scheduled jobs — becomes a thin client of this daemon.
//!
//! This is a placeholder entrypoint so the workspace builds and the process
//! boundary exists. The IPC server (`proto/cleo.proto`) is the next milestone.

#[tokio::main]
async fn main() {
    eprintln!("cleo-daemon 0.0.1");
    eprintln!("IPC server not yet implemented — see proto/cleo.proto and docs/ARCHITECTURE.md.");
    eprintln!("For now, use the in-process CLI: `cleo run \"<goal>\"`.");
}
