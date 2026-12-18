---
type: "query"
date: "2026-12-18T08:48:38.098782+00:00"
question: "How can 1500 by 800 metre circuits fit Mumina's 1 MiB stream limit and preserve old circuits?"
contributor: "graphify"
outcome: "useful"
---

# Q: How can 1500 by 800 metre circuits fit Mumina's 1 MiB stream limit and preserve old circuits?

## Answer

The racing protocol Layout maps Grand metre coordinates to a 750 by 400 byte terrain (2 m pitch). Classic uses a 192 by 128 byte terrain at 1 m pitch. Store points in metres and divide by pitch only for terrain indexing. The 0x0D race stream uses 24 steps per turn. Legacy local quarter turns are converted once when a JSON track lacks the layout field. The independent 0x0E library lists metadata and fetches one circuit per stream.

## Outcome

- Signal: useful