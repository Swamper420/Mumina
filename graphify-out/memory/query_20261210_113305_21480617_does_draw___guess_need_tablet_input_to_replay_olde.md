---
type: "explain"
date: "2026-12-10T11:33:05.692979+00:00"
question: "Does Draw & Guess need tablet input to replay older drawings?"
contributor: "graphify"
outcome: "useful"
source_nodes: ["Input", "DrawOp"]
---

# Q: Does Draw & Guess need tablet input to replay older drawings?

## Answer

Native Slint board input reports pointer position and keyboard modifiers. Live brush width comes from the toolbar. Preserve the diameter in each quantized DrawOp point: it is part of the shared canvas geometry and lets clients replay strokes from older drawers, including strokes with varying widths.

## Outcome

- Signal: useful

## Source Nodes

- Input
- DrawOp