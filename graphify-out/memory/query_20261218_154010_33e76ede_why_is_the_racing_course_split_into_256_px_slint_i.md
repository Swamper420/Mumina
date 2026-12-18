---
type: "query"
date: "2026-12-18T15:40:10.079926+00:00"
question: "Why is the racing course split into 256 px Slint image tiles instead of one image or a cropped CourseLayer?"
contributor: "graphify"
outcome: "corrected"
correction: "Replaces the CourseLayer source-clip note: tiles fix both the re-upload cost and the scaling drift."
source_nodes: ["Course", "paint", "split", "RaceStage"]
---

# Q: Why is the racing course split into 256 px Slint image tiles instead of one image or a cropped CourseLayer?

## Answer

One full-course image has two costs. Slint keeps the last image it drew, so changing a few pixels (a brush stroke, a fallen fan) copies and re-uploads the whole 1500x800 buffer. The software renderer also uses a fixed-point texture step, so one image scaled to thousands of pixels drifts up to ~18 px from markers. apps/desktop/src/racing/course.rs cuts the course into 256 px tiles: a full paint runs off the UI thread and replaces every tile, and render::paint repaints any pixel rectangle identically to a full paint (positional grain hash, not a sequential RNG), so edits and fans patch only the tiles they touch. Each tile scales on its own and the stage snaps tile edges to whole pixels, which bounds the drift and avoids seams. The old CourseLayer source-clip approach was removed.

## Outcome

- Signal: corrected
- Correction: Replaces the CourseLayer source-clip note: tiles fix both the re-upload cost and the scaling drift.

## Source Nodes

- Course
- paint
- split
- RaceStage