# Cleo SDK — TypeScript (Layer 1)

Programmatic client for the Cleo daemon. Intended shape:

```ts
import { Cleo } from "@cleo/sdk";

const cleo = new Cleo({ socket: "/run/cleo.sock" });
const run = await cleo.run("summarize this repo and open a PR", {
  constraints: ["budget<0.50", "no-prod-writes"],
});
for await (const ev of run.events) console.log(ev.kind, ev.detail);
console.log(await run.result()); // full reproducible Run record
```

Generated from `proto/cleo.proto`. Stub for now — lands with the daemon.
