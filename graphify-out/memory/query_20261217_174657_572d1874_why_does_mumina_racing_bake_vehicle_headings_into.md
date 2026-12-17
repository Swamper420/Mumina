---
type: "query"
date: "2026-12-17T17:46:57.000838+00:00"
question: "Why does Mumina Racing bake vehicle headings into sprites and explicitly size the course image?"
contributor: "graphify"
outcome: "useful"
source_nodes: ["RaceWindow", "sprite", "project"]
---

# Q: Why does Mumina Racing bake vehicle headings into sprites and explicitly size the course image?

## Answer

On the Slint software backend the car stayed horizontal when using transform-rotation, and an Image with intrinsic sizing cropped the circuit after resizing. Bake small rotated sprites in render.rs and size the course and sprites to their parent so markers and mouse hits use the same projection at every window size.

## Outcome

- Signal: useful

## Source Nodes

- RaceWindow
- sprite
- project