# ADR 0018: Games are an optional, desktop-only layer

Replaced by [ADR 0027](0027-arcade-plugins.md): games are plugins now, on Android too.

## Context

Racing, Draw & Guess and Pet Chickens made up 38 % of the code. Every build of the server, the
desktop client and the Android app compiled all of it, and a change to a game rebuilt the core.
(Numbers 0016 and 0017 are reserved for the v9 accounts and web client decisions.)

## Decision

- **Separate crates.** Rules, renderers and sounds are pure crates (`mumina-racing`,
  `mumina-chicken`, `mumina-draw`). `mumina-games-server` holds the hubs and the game tables,
  `mumina-games-client` the headless client side, `mumina-games-ui` the three windows.
- **One feature.** `games` is on by default in `mumina-server` and `mumina-desktop`. Android builds
  the client without it. The core crates have no game dependency either way.
- **Narrow hooks.** The server gives the hubs a `Roster` trait and a `GameStore` on the shared
  database. Client-core offers session signals, optional streams and a cue synth, and knows nothing
  about the games that use them.
- **One entry point.** The main window has a single Arcade button. Games always open in their own
  window. The roaming chickens in the sidebar are gone.
- **Opt-in chickens.** An identity gets a chicken when it first opens Chickens, not when it
  connects, so people who never play have no egg and no neglect clock.
- **Server switch.** `[games]` in `mumina-server.toml` turns games off without a rebuild.

## Consequences

- Since protocol v9 the control stream carries no game messages. Draw & Guess has named rooms on
  `StreamKind::DrawGame`, and all game wire types live in the game crates.
- `AuthOk.capabilities` says which games a server offers, and the Arcade menu hides the others.
- Existing databases open unchanged. A server built without `games` leaves the game tables alone.
- Phones can no longer play Draw & Guess or Chickens.
