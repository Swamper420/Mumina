---
type: "query"
date: "2026-12-10T00:54:23.283558+00:00"
question: "How does the Slint desktop client (apps/desktop) talk to the core after Tauri was removed?"
contributor: "graphify"
outcome: "useful"
source_nodes: ["app.rs"]
---

# Q: How does the Slint desktop client (apps/desktop) talk to the core after Tauri was removed?

## Answer

No IPC: mumina-desktop links mumina-client-core directly. App::spawn runs futures on the Tokio runtime and delivers results on the Slint UI thread via slint::spawn_local; a UI-thread task drains ClientController::subscribe_events (on Lagged it refreshes the snapshot and resyncs the draw window). Video/media frames are pulled as RGBA on Tokio tasks and handed over via tokio::sync::watch. Slint std-widgets are forbidden (they animate); use ui/widgets*.slint. A component must be named ListView to be virtualized. Each Slint window has its own globals (DrawWindow has its own DrawState). See docs/adr/0009-slint-desktop.md.

## Outcome

- Signal: useful

## Source Nodes

- app.rs