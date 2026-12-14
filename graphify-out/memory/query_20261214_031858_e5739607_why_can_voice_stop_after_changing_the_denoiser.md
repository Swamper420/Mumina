---
type: "query"
date: "2026-12-14T03:18:58.741533+00:00"
question: "Why can voice stop after changing the denoiser?"
contributor: "graphify"
---

# Q: Why can voice stop after changing the denoiser?

## Answer

stop_audio clears active_channel_atomic. Every live sender start must restore current_channel_id, including manual and automatic model installs and settings restarts.