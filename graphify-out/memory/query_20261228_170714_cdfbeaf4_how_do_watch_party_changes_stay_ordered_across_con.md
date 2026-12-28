---
type: "query"
date: "2026-12-28T17:07:14.943051+00:00"
question: "How do watch party changes stay ordered across concurrent v9 sign-in, leave and channel deletion?"
contributor: "graphify"
outcome: "useful"
source_nodes: ["WatchPartyHub", "ServerState"]
---

# Q: How do watch party changes stay ordered across concurrent v9 sign-in, leave and channel deletion?

## Answer

Take the roster lock before WatchPartyHub. Registration snapshots parties under its roster write guard. Party mutations capture recipients under a roster read guard and publish ordered batches. Membership changes reconcile under the write guard. Reserve queue capacity first and never await delivery under either lock.

## Outcome

- Signal: useful

## Source Nodes

- WatchPartyHub
- ServerState