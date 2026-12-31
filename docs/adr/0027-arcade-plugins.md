# ADR 0027: Games are plugins of the server

Replaces [ADR 0018](0018-optional-arcade.md), and the parts of [ADR 0007](0007-draw-and-guess.md) and [ADR 0014](0014-pet-chickens.md) about where those games live. Their rules moved to the repositories of the games.

## Context

Race, Draw & Guess and Pet Chickens were compiled into the server and the desktop client. A new game or a fix meant a release of everything, nobody but us could add one, and phones had none. Owners should be able to choose the games of their server.

## Decision

1. **One file per game.** A `.mgame` in the server's `arcade` folder is a manifest, an icon and two WebAssembly modules, for the server and for the players. Apps fetch the players' module from the server and check it against its SHA-256. The repository has no games any more.
2. **Everything is sealed off.** An app runs code that the owner of a server chose, so it must not trust it. Games run in `wasmtime` with memory and time limits. They reach the world only through `mumina-arcade::abi`: events in, calls out, both CBOR. Of WASI they get clocks, random numbers and the log.
3. **The graphics card, but not the driver.** Games use `wgpu` as usual. In the sandbox its calls become a list of commands (`mumina-arcade::gpu`), and `mumina-arcade-gpu` carries them out on a device of its own for each game. `wgpu` validates commands and shaders, as in browsers.
4. **No toolkit is required.** A game shows pictures and plays samples. How it makes them is its own matter, and so is the language. `mumina-arcade-slint` runs Slint with our widgets for those who want menus.
5. **Rooms are Mumina's job.** The Arcade lists, opens and joins rooms and posts invites. A game with `rooms = "world"` is one game for everybody and lists its own activities.
6. **Desktop and Android.** The web client has no arcade.
7. **Old data moves over once.** When a game with the id of a former built-in one starts for the first time, the server hands it what the old tables hold, under keys that begin with `legacy/`. The app does so with cars and circuits on the device. The old tables stay.

## Alternatives

- **Native libraries** are faster and simpler, but every game could read everything on every player's device.
- **Web pages** would need a web view, which we don't ship (ADR 0009).
- **A scripting language** such as Lua is easy to seal off, but too slow to draw or simulate much, and ties games to one language.

## Consequences

- The server compiles games to machine code, so its systemd unit can no longer have `MemoryDenyWriteExecute=yes`. The rest of its hardening stays.
- The apps contain `wasmtime`, which adds several megabytes. Compiled games are cached, so only the first start of a version takes a few seconds.
- Pictures from the graphics card are copied into ordinary memory before Slint shows them. That costs a little time in every frame and works with every driver and window.
- There are no threads in a game, so long work has to be spread over frames.
- `ARCADE_API` is a promise: additions are fine, changes need a new number and `OLDEST_ARCADE_API`.
- Protocol version 10 stays. The server announces the arcade as a capability, and older apps ignore it. Apps up to 10.5.0 lose their built-in games on a newer server, and newer apps offer no games on an older one.
