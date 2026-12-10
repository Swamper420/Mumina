---
type: "query"
date: "2026-12-10T00:54:23.204302+00:00"
question: "Why did mumina-update signature tests fail with payload.bin NotFound?"
contributor: "graphify"
outcome: "corrected"
source_nodes: ["signature.rs"]
---

# Q: Why did mumina-update signature tests fail with payload.bin NotFound?

## Answer

The root .gitignore ignores *.bin, so tests/fixtures/payload.bin was never committed in 556a57e and the tests only passed on the author's machine. Fixtures were regenerated with a new throwaway key (private key discarded) as payload.fixture + payload.fixture.sig + test.key.pub. Never name committed fixtures *.bin/*.db/*.key/*.pem; run git check-ignore on new fixture files.

## Outcome

- Signal: corrected

## Source Nodes

- signature.rs