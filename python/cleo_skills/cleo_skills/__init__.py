"""Cleo agent skills & AI integrations (Python side).

The Rust core owns orchestration, state, execution, and the control loop. This
package owns the parts that live closest to the model ecosystem:

  * LlmPlanner   — decompose a goal into a multi-tool task DAG.
  * PolicyRouter — pick model/executor by quality·speed·price·privacy·context.
  * model-graded Evaluator — judge outputs the deterministic checks can't.
  * AI-native tools — image/video/audio gen, embeddings, etc.

These are exposed to the Rust orchestrator across the process boundary
(gRPC / stdio, per proto/cleo.proto), so they satisfy the same
Planner/Router/Evaluator/Tool traits the core already defines.

Milestone 4. Stub for now.
"""

__all__: list[str] = []
__version__ = "0.0.1"
