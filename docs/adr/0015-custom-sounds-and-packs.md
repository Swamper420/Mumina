# ADR 0015 — Custom sounds and sound packs

## Context

People could replace a cue only by putting a correctly named file in the config directory. We
wanted every sound to be changeable from the settings, including ones recorded on the spot, and a
way to hand a finished set to somebody else.

## Decision

- **One lookup order.** A cue plays the user's own file, else the active pack's sound, else the
  bundled one. `SoundBank` (`mumina-audio::cues::bank`) holds the decoded audio and is swapped
  while the client runs, so a change is heard without a restart.
- **Settings.** `ClientSettings.sounds` maps a cue to a `SoundPref` (on/off, volume 0–200 %), and
  `sound_pack` names the active pack. Two chatty cues, "message received" and "music started",
  start switched off.
- **Recording** takes at most 5 seconds from the chosen input device. The microphone is held back
  from the voice channel while it runs, so nobody hears the take.
- **Packs** are single `.muminasounds` files: a CBOR map (`mumina-sounds`, version 1) with a name,
  an author and Ogg Opus clips keyed by cue. They stay on the client. The server never sees them.
- **Packs are untrusted input.** A pack is limited to 16 MiB, 256 sounds, 256 KiB and 10 seconds
  per sound, and 40 characters per text. Every clip is decoded before it is accepted, unknown cues
  are skipped, and no text in a pack becomes a file name: installed packs are stored under their
  hash. Up to 32 can be installed.
- **Race room news.** To announce that somebody opened a race room, the server lets a connection
  watch the room list (`Request::WatchLobbies`) on the race stream. Older servers do not know the
  request, so the client just gets no news from them.

## Consequences

- Everyone hears their own sounds. A pack changes nothing for other people until they import it.
- A cue added later plays its bundled sound until a pack has one for it.
- Changing the pack format needs a new version number, because older clients refuse versions they
  do not know.
