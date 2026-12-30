---
type: "query"
date: "2026-12-30T14:32:47.769368+00:00"
question: "How should bot mute and group voice shortcuts interact with local peer preferences?"
contributor: "graphify"
source_nodes: ["crates_mumina_client_core_src_controller_clientcontroller"]
---

# Q: How should bot mute and group voice shortcuts interact with local peer preferences?

## Answer

Bot mute is session-local and uses authenticated bot_sessions. Combine it with individual preferences when hydrating a peer, editing volume, starting audio and toggling the filter. Keep PeerView.local_muted individual so changing volume cannot persist the group mute. Shared shortcut keys have one listener per distinct binding and one combined voice state per press.

## Source Nodes

- crates_mumina_client_core_src_controller_clientcontroller