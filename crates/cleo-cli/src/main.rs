//! `cleo` — Layer 1 (Interface), CLI edition.
//!
//! Today it constructs an in-process [`Orchestrator`] and runs a goal directly.
//! The intended shape is thin: the CLI talks to the `cleo-daemon` over a Unix
//! socket / gRPC, and the daemon owns the orchestrator. Same code, one hop away.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use cleo_eval::{LogObserver, ShellEvaluator};
use cleo_exec::LocalExecutor;
use cleo_orchestrator::{HeuristicPlanner, Orchestrator, StaticRouter};
use cleo_state::InMemoryStateStore;
use cleo_tools::InMemoryToolRegistry;
use cleo_types::{Executor, Goal, Run, RunStatus, Verdict};

#[derive(Parser)]
#[command(name = "cleo", version, about = "Cleo — AI agent infrastructure")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a goal end-to-end (plan -> route -> execute -> verify -> report).
    Run {
        /// The goal. For the offline slice this is a shell command, optionally
        /// with `|| expect: <substring>` to assert on stdout.
        goal: String,
        /// Print the full run record as JSON instead of a human summary.
        #[arg(long)]
        json: bool,
    },
    /// List the tools registered in the tool layer.
    Tools,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Tools => {
            let reg = InMemoryToolRegistry::with_defaults();
            use cleo_types::ToolRegistry;
            println!("registered tools:");
            for name in reg.names() {
                println!("  - {name}");
            }
            ExitCode::SUCCESS
        }
        Command::Run { goal, json } => run_goal(goal, json).await,
    }
}

async fn run_goal(goal_text: String, json: bool) -> ExitCode {
    let mut executors: HashMap<String, Box<dyn Executor>> = HashMap::new();
    executors.insert("local".to_string(), Box::new(LocalExecutor));

    let orchestrator = Orchestrator {
        planner: Box::new(HeuristicPlanner),
        router: Box::new(StaticRouter::default()),
        registry: Box::new(InMemoryToolRegistry::with_defaults()),
        executors,
        evaluator: Box::new(ShellEvaluator),
        store: Arc::new(InMemoryStateStore::new()),
        observer: Box::new(LogObserver),
        working_dir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    };

    let goal = Goal::new(goal_text);
    let run = match orchestrator.run(goal).await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cleo: run failed to start: {e}");
            return ExitCode::FAILURE;
        }
    };

    if json {
        println!("{}", serde_json::to_string_pretty(&run).unwrap());
    } else {
        print_summary(&run);
    }

    match run.status {
        RunStatus::Succeeded => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

fn print_summary(run: &Run) {
    println!("\n──────────────────────────────────────────────");
    println!("run    {}", run.id);
    println!("goal   {}", run.goal.text);
    println!("status {:?}", run.status);
    println!(
        "cost   ${:.4}  |  {} ms  |  {}→{} tok",
        run.cost.usd, run.cost.wall_ms, run.cost.tokens_in, run.cost.tokens_out
    );

    println!("\nevaluations:");
    for ev in &run.evaluations {
        let mark = match ev.verdict {
            Verdict::Pass => "✓",
            Verdict::Fail => "✗",
            Verdict::Uncertain => "?",
        };
        println!("  {mark} {:?}  score={:.2}", ev.verdict, ev.score);
        for c in &ev.checks {
            let cm = if c.passed { "✓" } else { "✗" };
            println!("      {cm} {:<26} {}", c.name, c.detail);
        }
    }

    if !run.failures.is_empty() {
        println!("\nwhere it failed:");
        for f in &run.failures {
            println!("  ✗ [{:?}] {}", f.category, f.detail);
        }
    }

    println!("\ndecisions: {} recorded", run.decisions.len());
    println!("──────────────────────────────────────────────");
}
