# Graph Report - Mumina  (2026-12-06)

## Corpus Check
- 2 files · ~4,973 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 3)

## Summary
- 45 nodes · 44 edges · 9 communities
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Mumina Architecture
- AGENTS.md — Mumina Engineering & Shipping Guide
- 4. Non-Negotiable Technical Invariants
- 4. Networking, Transport & Wire Protocol
- 6. Client-Side Audio Engine & DPDFNet Pipeline
- 2. Codebase Intelligence: Graphify-First Workflow
- 5. Development Workflow & Definition of Done
- 1. Design Principles & Explicit Non-Goals
- 8. Desktop UI Architecture (Windows 7 Aero, Zero Animations)

## God Nodes (most connected - your core abstractions)
1. `Mumina Architecture` - 12 edges
2. `AGENTS.md — Mumina Engineering & Shipping Guide` - 8 edges
3. `4. Non-Negotiable Technical Invariants` - 7 edges
4. `4. Networking, Transport & Wire Protocol` - 4 edges
5. `6. Client-Side Audio Engine & DPDFNet Pipeline` - 4 edges
6. `2. Codebase Intelligence: Graphify-First Workflow` - 3 edges
7. `5. Development Workflow & Definition of Done` - 3 edges
8. `1. Design Principles & Explicit Non-Goals` - 3 edges
9. `8. Desktop UI Architecture (Windows 7 Aero, Zero Animations)` - 3 edges
10. `3. Repository Map & Strict Crate Boundaries` - 2 edges

## Surprising Connections (you probably didn't know these)
- None detected - all connections are within the same source files.

## Communities (9 total, 0 thin omitted)

### Community 0 - "Mumina Architecture"
Cohesion: 0.20
Nodes (10): 10. Codebase Intelligence: Graphify vs. Alternatives, 11. Vertical-Slice Shipping Roadmap, 2. Technology Stack, 3. Repository & Workspace Layout, 5. Authentication & Identity (Minimalist Mumble-Style), 7. Server Persistence & "Slight" Encryption at Rest, 9. Self-Hosting & Deployment, Encryption at Rest Design (`mumina-crypto`) (+2 more)

### Community 1 - "AGENTS.md — Mumina Engineering & Shipping Guide"
Cohesion: 0.25
Nodes (6): 1. Prime Directive & Scope Discipline, 3. Repository Map & Strict Crate Boundaries, 6. Common Agent Pitfalls (Explicitly Avoid), 7. Current Project Status & Next Milestone, AGENTS.md — Mumina Engineering & Shipping Guide, Enforced Boundary Rules

### Community 2 - "4. Non-Negotiable Technical Invariants"
Cohesion: 0.29
Nodes (7): 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows), 4.6 UI Rules (Windows 7 Aero, Strictly Zero Animations), 4. Non-Negotiable Technical Invariants

### Community 3 - "4. Networking, Transport & Wire Protocol"
Cohesion: 0.50
Nodes (4): 4.1 Single-Port QUIC Transport, 4.2 Voice Datagrams (Unreliable, Low-Latency), 4.3 Reliable Multiplexed Streams, 4. Networking, Transport & Wire Protocol

### Community 4 - "6. Client-Side Audio Engine & DPDFNet Pipeline"
Cohesion: 0.50
Nodes (4): 6.1 Threading & Real-Time Safety Contract, 6.2 `Denoiser` Trait & DPDFNet Integration, 6.3 Push-to-Talk (PTT) Cross-Platform Abstraction, 6. Client-Side Audio Engine & DPDFNet Pipeline

### Community 5 - "2. Codebase Intelligence: Graphify-First Workflow"
Cohesion: 0.67
Nodes (3): 2. Codebase Intelligence: Graphify-First Workflow, Before Exploring or Refactoring, Keeping Graphify Fresh

### Community 6 - "5. Development Workflow & Definition of Done"
Cohesion: 0.67
Nodes (3): 5. Development Workflow & Definition of Done, Commit & Change Hygiene, Mandatory Verification Checklist (Run Before Completing Any Task)

### Community 7 - "1. Design Principles & Explicit Non-Goals"
Cohesion: 0.67
Nodes (3): 1. Design Principles & Explicit Non-Goals, Core Principles, Explicit Non-Goals

### Community 8 - "8. Desktop UI Architecture (Windows 7 Aero, Zero Animations)"
Cohesion: 0.67
Nodes (3): 8. Desktop UI Architecture (Windows 7 Aero, Zero Animations), Settings Page: Basic vs. Exhaustive Advanced Mode, Visual & Interaction Rules

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Mumina Architecture` connect `Mumina Architecture` to `AGENTS.md — Mumina Engineering & Shipping Guide`, `4. Networking, Transport & Wire Protocol`, `6. Client-Side Audio Engine & DPDFNet Pipeline`, `1. Design Principles & Explicit Non-Goals`, `8. Desktop UI Architecture (Windows 7 Aero, Zero Animations)`?**
  _High betweenness centrality (0.757) - this node is a cross-community bridge._
- **Why does `AGENTS.md — Mumina Engineering & Shipping Guide` connect `AGENTS.md — Mumina Engineering & Shipping Guide` to `4. Non-Negotiable Technical Invariants`, `2. Codebase Intelligence: Graphify-First Workflow`, `5. Development Workflow & Definition of Done`?**
  _High betweenness centrality (0.627) - this node is a cross-community bridge._
- **Why does `4. Non-Negotiable Technical Invariants` connect `4. Non-Negotiable Technical Invariants` to `AGENTS.md — Mumina Engineering & Shipping Guide`?**
  _High betweenness centrality (0.257) - this node is a cross-community bridge._