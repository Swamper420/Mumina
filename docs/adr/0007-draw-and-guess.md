# ADR 0007 — Draw & Guess (protocol v5)

- **Status:** Accepted
- **Date:** 2026-12-10

## Context

Groups wanted a party game for voice nights: one player draws a secret word, the others race to
guess it in chat. Players also wanted to feed in their own words for the others to draw.
Constraints:

- **No cheating by construction:** guessers must not receive the word before the turn ends.
- **Identical canvases:** flood fills and undo depend on exact pixels; every player must see the
  same picture, including players who join mid-turn.
- **Small footprint:** no new transport, no database tables, no extra services.
- **Drawing must feel good:** low latency for the drawer, smooth curves, pressure, real tools.

## Decision

1. **Server-authoritative game, typed control messages.** One `ControlMessage::DrawGame(request)`
   and one `ControlMessage::DrawGameEvent(event)` variant carry everything. The protocol version
   moves to 5 (older clients cannot decode the new variants). Games live in memory only.
2. **Pure engine, injected time and RNG.** `mumina-server::draw_game::engine::DrawGame` is a plain
   state machine returning `GameEffect`s; the glue personalises states (the drawer sees choices
   and the word, guessers see a hint mask) and a 200 ms ticker drives timers.
3. **Custom words go to others.** Words are stored per game with their submitter and are only
   offered to other drawers, preferred over built-in words.
4. **Shared op model, deterministic rasterizer.** `mumina-protocol::DrawCanvas` defines the action
   list + redo stack semantics; the server validates the drawer's ops against it and forwards
   only accepted ones. Clients mirror it in TypeScript and rasterize with integer/IEEE-exact
   arithmetic only (no Canvas2D paths, no `hypot`/trigonometry), so fills and undo replays match
   bit for bit on WebView2 and WebKitGTK.
5. **The drawer renders locally first.** Ops are applied to the local canvas immediately, then
   batched (~30 ms, merged stroke points) and sent strictly in order.
6. **Separate window.** A second Tauri webview (`draw.html`) keeps the main window simple; the
   controller mirrors the game so the window can (re)build from one view, and sequence numbers
   on forwarded events detect missed events.

## Consequences

- A protocol v5 server rejects v4 clients and vice versa.
- Game state is lost on server restart (acceptable for a party game).
- Canvases are capped at 60 000 points per turn to bound snapshots below the 1 MiB frame limit.

## Update (v9): rooms instead of channels

Games are no longer tied to a chat channel or the control stream. They are named rooms on their own
stream, `StreamKind::DrawGame`, like the race rooms. The engine and rasterizer live in
`mumina-draw`. See [ADR 0018](0018-optional-arcade.md) and `ARCHITECTURE.md` §4.5.
