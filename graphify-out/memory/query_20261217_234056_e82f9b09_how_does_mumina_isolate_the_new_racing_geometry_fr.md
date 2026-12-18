---
type: "query"
date: "2026-12-17T23:40:56.658913+00:00"
question: "How does Mumina isolate the new racing geometry from v7.2 clients?"
contributor: "graphify"
source_nodes: ["Racing", "StreamKind", "decode_track"]
---

# Q: How does Mumina isolate the new racing geometry from v7.2 clients?

## Answer

Only the optional Racing stream moved from 0x0B to 0x0C. The authenticated server drops unknown stream kinds inside the per-stream task, so a mismatched grid cannot disturb voice or chat. Local v7.2 track conversion belongs in client-core decode_track and is not accepted over the wire.

## Source Nodes

- Racing
- StreamKind
- decode_track