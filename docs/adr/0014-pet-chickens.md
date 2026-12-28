# ADR 0014 — Pet chickens

## Context

Small groups spend hours connected to their server. People wanted a light, persistent reason to
come back that ties into existing games: a pet that grows with time spent on the server, can be
dressed up with rewards from Draw & Guess, and can battle the pets of friends in short
turn-based fights inspired by classic handheld monster games.

## Decision

- **Pure rules crate.** `crates/mumina-chicken` (depends only on `mumina-protocol`, no I/O, own
  splitmix64 RNG) holds the 18-type chart, the feather-colour → type mapping, the move catalog,
  stats (species base stats, per-identity IVs and natures), move offers, the battle engine, the
  hat catalog and the pixel-art sprite renderer. The server runs it authoritatively; client-core
  re-exports it so the desktop can describe battle events, list moves and draw sprites.
- **Own stream.** `StreamKind::Coop = 0x0F` carries CBOR `CoopRequest` / `CoopEvent` frames
  (`mumina-protocol::coop`). Control, chat and voice paths are untouched, and a server without
  the stream simply leaves the feature unavailable, so `PROTOCOL_VERSION` stays 7.
- **Server-owned progression.** The server credits each identity's connected time (bots
  excluded). The egg hatches after 3 hours, then the chicken gains one level every 3 hours, up to
  100 (superseded, see the update below). At each new level the
  owner picks one of two offered moves, replacing one when four are known, or skips.
  Offers are deterministic per identity and level.
- **Persistence.** `chickens` stores the public key, online time and battle record as plain
  operational columns. The profile CBOR is XChaCha20-Poly1305 encrypted with AAD
  `mumina/chicken/1 || pubkey`, and the cluck with `mumina/cluck/1 || pubkey`. Chickens loaded
  during a server run stay in memory, and every write is awaited in order under the hub lock.
- **Cosmetics.** Name, any feather colour, a 32 × 32 four-bit pattern painted over the body, a
  worn hat and a recorded cluck (≤ 2 s, 48 kHz mono Opus, length-prefixed packets ≤ 16 KiB).
  Clucks are recorded and played by client-core through `mumina-audio` (`ClipRecorder`,
  `encode_clip` / `decode_clip`, PCM playback through the cue paths). The server never decodes
  them. Hats drop with a 25 % chance on each correct Draw & Guess guess.
- **Battles.** Challenges expire after 60 s. In a battle both players pick an action each turn
  (45 s, a random move on timeout). Priority and speed set the order; damage uses a Gen V-style
  formula with STAB, type effectiveness, critical hits, a random factor and burn. The engine
  also handles stat stages, accuracy and evasion, burn, poison, paralysis, sleep and freeze,
  flinching, protect, drain, recoil, multi-hit moves, PP and Struggle. Forfeiting or
  disconnecting loses. The winner claims one of the loser's hats (60 s, random on timeout).

## Update: battles are the core (after v8.3)

Levelling by online time made the pet something to wait for rather than play, and the chickens
roaming the main window were noisy and left droppings. This replaces the progression above:

- **XP from battles.** `Chicken.career: Option<Career>` holds XP, streaks, badges and the solo
  record inside the encrypted profile. Level `l` needs `40 + 8l` XP to the next. The egg hatches
  after 10 minutes, and connected time gives only 20 XP an hour. Old rows are given a career that
  keeps their level. The rewards live in `mumina-chicken::career`, not in the server.
- **Solo battles.** `CoopRequest::Fight` starts a fight with one of three wild chickens or a
  league trainer, played by the server. A foe is a pure function of the player's chicken, so the
  request is only an index and the client can preview it. `balance_tests.rs` plays simulated
  battles to keep the difficulty in bounds.
- **No win trading.** XP is capped for far stronger foes, forfeits pay half and quick ones
  nothing, and quitting pays the quitter nothing.
- **Compatible.** All new fields are optional and `PROTOCOL_VERSION` is unchanged. A client never
  sends `Fight` to a server that reports no career, because an older server would close the
  stream.
- **Calm main window.** Droppings, chasing and unprompted emotes and sounds are gone. Up to five
  chickens rest on a ledge under the channel list, and only my own click makes one cluck. All other
  chicken sounds need the Chickens page to be open.

## Consequences

- Moves, hats and natures are append-only catalogs indexed by `u8`. Reordering them would
  change saved chickens.
- Feather colour sets the battle type, so restyling is refused during a battle.
- Battle state is in memory only. A server restart ends running battles without a result.

## Update (v9): opt-in, desktop only

A chicken now starts when its owner first opens Chickens, no longer on connect. The roaming ledge and
the Android page are gone. See [ADR 0018](0018-optional-arcade.md).

A chicken belongs to an account. Time counts once however many devices are connected, a battle shows
on every device with Chickens open, and a side forfeits only when its last one closes.
