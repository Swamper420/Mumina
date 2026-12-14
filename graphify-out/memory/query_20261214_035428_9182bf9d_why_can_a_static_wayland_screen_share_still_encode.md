---
type: "query"
date: "2026-12-14T03:54:28.920642+00:00"
question: "Why can a static Wayland screen share still encode at full FPS?"
contributor: "graphify"
outcome: "useful"
---

# Q: Why can a static Wayland screen share still encode at full FPS?

## Answer

WaylandPortalCapturer in capture/linux.rs requests fixed FPS after videorate. With 61 simulated 1 Hz input frames at a target of 60 fps, local GStreamer emitted 3602 frames. Using videorate drop-only=true max-rate=60 and omitting fixed framerate from the RGB caps emitted 61. Keeping fixed 60 fps caps with drop-only failed negotiation at 1 Hz. The sender retains last_frame for forced keyframes. Verify on live portals before shipping.

## Outcome

- Signal: useful