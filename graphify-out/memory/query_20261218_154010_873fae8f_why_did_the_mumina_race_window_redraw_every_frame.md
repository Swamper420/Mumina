---
type: "query"
date: "2026-12-18T15:40:10.165585+00:00"
question: "Why did the Mumina race window redraw every frame while idle in the lobby?"
contributor: "graphify"
outcome: "useful"
source_nodes: ["WelcomeCard", "Store", "RaceWindow", "frame"]
---

# Q: Why did the Mumina race window redraw every frame while idle in the lobby?

## Answer

Slint drives animations globally: while any window has a running animation or reads animation-tick(), the winit backend redraws every window. The main window's disconnected WelcomeCard rolls a mascot with animation-tick(), so the race window's BeforeRendering notifier fired continuously (about 75 % CPU in a debug build with nothing moving). Store.game-open now hides that animation while the race window is open, and the race only requests frames itself while a race runs. Pause decorative animations whenever a game or other frame-paced window is open.

## Outcome

- Signal: useful

## Source Nodes

- WelcomeCard
- Store
- RaceWindow
- frame