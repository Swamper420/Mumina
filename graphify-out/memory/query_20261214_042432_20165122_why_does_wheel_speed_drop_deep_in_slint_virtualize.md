---
type: "query"
date: "2026-12-14T04:24:32.252061+00:00"
question: "Why does wheel speed drop deep in Slint virtualized lists?"
contributor: "graphify"
source_nodes: ["apps/desktop/ui/widgets_layout.slint"]
---

# Q: Why does wheel speed drop deep in Slint virtualized lists?

## Answer

Slint 1.19 compiler passes/flickable.rs leaves content y unbound for ListView. Its repeated rows are laid out relative to the viewport. Keep a static wheel handler at y=0 there. Ordinary ScrollView needs y=-content-y to compensate for translation.

## Source Nodes

- apps/desktop/ui/widgets_layout.slint