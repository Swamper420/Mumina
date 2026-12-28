---
type: "query"
date: "2026-12-28T17:17:16.293495+00:00"
question: "Why is the FFmpeg upload metadata probe absent from the graph?"
contributor: "graphify"
outcome: "useful"
source_nodes: ["SessionOptions", "probe_details"]
---

# Q: Why is the FFmpeg upload metadata probe absent from the graph?

## Answer

The existing media/ pattern in .graphifyignore skips crates/mumina-video/src/media/. Inspect probe_details in its mod.rs directly. Both the bot and native controller inject this callback into SessionOptions and run it inside a blocking worker.

## Outcome

- Signal: useful

## Source Nodes

- SessionOptions
- probe_details