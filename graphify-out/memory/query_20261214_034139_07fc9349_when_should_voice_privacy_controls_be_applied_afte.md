---
type: "query"
date: "2026-12-14T03:41:39.673943+00:00"
question: "When should voice privacy controls be applied after restarting audio?"
contributor: "graphify"
---

# Q: When should voice privacy controls be applied after restarting audio?

## Answer

Capture begins before AudioEngine::start returns. Supply mute, deafen and mic_test_playback through AudioEngineConfig before spawning workers so queued frames cannot escape the intended gate.