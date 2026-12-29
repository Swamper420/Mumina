---
type: "query"
date: "2026-12-29T21:57:18.302325+00:00"
question: "What stalled the Windows client check in GitHub Actions run 52615802072?"
contributor: "graphify"
outcome: "useful"
---

# Q: What stalled the Windows client check in GitHub Actions run 52615802072?

## Answer

Windows Clippy passed and all 77 video unit tests including DXGI passed in 0.85 s. In tests/encoder_control.rs three tests probing Windows FFmpeg encoders concurrently stalled for 31 min, while the short trial passed. The forced encoder is tried first but falls back through the remaining candidates, so an unavailable probe can still open OpenH264. The logs do not establish which native call blocked.

## Outcome

- Signal: useful