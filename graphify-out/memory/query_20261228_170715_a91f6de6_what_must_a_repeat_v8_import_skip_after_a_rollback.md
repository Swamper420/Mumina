---
type: "query"
date: "2026-12-28T17:07:15.031155+00:00"
question: "What must a repeat v8 import skip after a rollback?"
contributor: "graphify"
outcome: "useful"
source_nodes: ["migrate_v8"]
---

# Q: What must a repeat v8 import skip after a rollback?

## Answer

Both peer records and orphan data owners can contain paired keys. Exclude every account ID and every account_devices key even for revoked devices or disabled accounts. Otherwise an ignored device insert can leave a new account with a legacy admin role.

## Outcome

- Signal: useful

## Source Nodes

- migrate_v8