---
type: "query"
date: "2026-12-14T04:20:03.160313+00:00"
question: "Why can loading chat history move the visible rows twice?"
contributor: "graphify"
source_nodes: ["apps/desktop/src/chat/rows.rs", "apps/desktop/ui/chat.slint"]
---

# Q: Why can loading chat history move the visible rows twice?

## Answer

Slint 1.19 ListView shifts its instantiated row offset for inserts strictly before the first visible row. Its estimated content-height also changes while scrolling variable-height rows. Do not treat every increase as a prepend. Row zero needs separate handling when still visible.

## Source Nodes

- apps/desktop/src/chat/rows.rs
- apps/desktop/ui/chat.slint