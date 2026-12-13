---
type: "query"
date: "2026-12-13T09:39:13.302813+00:00"
question: "How does protocol v6 Watch Together handle concurrent starts and repeated media?"
contributor: "graphify"
outcome: "useful"
---

# Q: How does protocol v6 Watch Together handle concurrent starts and repeated media?

## Answer

WatchPartyQueueRequest::Add already starts an empty party atomically in ServerState::queue_watch_party. StartWatchParty replaces a party. Advance compares only media_id, so consecutive instances of one attachment are indistinguishable to late end notifications.

## Outcome

- Signal: useful