---
type: "query"
date: "2026-12-28T23:44:08.059045+00:00"
question: "How do I inspect in-flight media usage safely?"
contributor: "graphify"
source_nodes: ["UploadManager", "ServerStore"]
---

# Q: How do I inspect in-flight media usage safely?

## Answer

Open mumina.db using SQLITE_OPEN_READ_ONLY and inspect media/.uploads/*.enc.part. Opening ServerStore clears .uploads at startup. The chunked upload state is temporarily removed from the uploads map during writes, so count reservations through the lifetime of the upload guard.

## Source Nodes

- UploadManager
- ServerStore