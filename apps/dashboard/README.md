# Cleo Dashboard (Layer 1)

TypeScript web dashboard — a thin client of `cleo-daemon` (gRPC-web over the
`proto/cleo.proto` contract). Surfaces the observability layer: live run
timelines, per-task evaluations ("where did it fail"), cost, model performance,
and the failure taxonomy that powers the moat.

Not started yet — milestone after the daemon IPC lands. Likely stack: Vite +
React + TanStack Query, streaming `RunEvent`s over a connect-web transport.
