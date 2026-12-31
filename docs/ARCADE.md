# The arcade

Games in Mumina are plugins. The owner of a server adds them one by one, and everybody on that server finds them behind the **Arcade** button, on desktops and on Android. Mumina itself has no games. Players install nothing: the app fetches a game from the server when they first open it, and again after an update.

- [For server owners](#for-server-owners)
- [For players](#for-players)
- [Make a game](#make-a-game)
- [What a game can do](#what-a-game-can-do)
- [Limits](#limits)

## For server owners

A game is one `.mgame` file. There are three ways to add it, and none needs a restart:

- In the app, as a SuperUser: **Settings → Server → Arcade → Add or Update a Game**.
- On the server: `mumina-server arcade add race.mgame`. `arcade list` shows what is there, and `arcade remove race` takes a game out.
- By hand: put the file into the `arcade` folder of the data directory.

To update a game, add the newer file the same way. Running rooms of that game end. What a game saved stays, also when you remove it, so it is still there if you add it again.

`[arcade] enabled = false` in `mumina-server.toml` turns the whole arcade off.

### Is it safe?

Both halves of a game run in a sandbox. A game has no access to files, the network, other programs, the chat or voice, on the server and on the players' devices alike. It only talks to its own other half, and it has limits for memory, time and saved data. If it breaks one, that game ends and nothing else does.

A game does see the names of its players and which account they are. Two permissions go further, and the Arcade shows them to everybody: seeing who is online and in which channel, and recording a few seconds of the microphone, which the app asks about every time. Graphics card drivers are the least sealed part, as in web browsers. Add games from people you trust.

### Games from older versions

Up to version 10.4, Race, Draw & Guess and Pet Chickens were built into Mumina. They are separate games now, called `race`, `draw-and-guess` and `chickens`. Add their files, and they pick up what the server had saved: chickens, shared circuits and word lists. Cars and circuits on a player's device come along too. The old data stays in the database untouched.

## For players

Press **Arcade**, choose a game, and open a room or join one. Mumina offers to post an invite into the channel you are in, so that others can join with one press. Some games have no rooms: everybody plays in the same world.

A game has a window of its own on desktops, where **F11** is full screen, and the whole screen on phones. A number on the Arcade button says how many things wait for you there, such as a challenge.

## Make a game

A game has two halves, each a [WebAssembly](https://webassembly.org) module:

- The **server half** runs on the server, once for every room. It decides what happens.
- The **client half** runs in every player's app. It draws, plays sounds and reads the controls.

They send each other messages, and what is in them is up to you. Any language that compiles to WebAssembly works. The rest of this guide uses Rust, for which there is a kit, `mumina-arcade-sdk`. For another language, see [`abi.rs`](../crates/mumina-arcade/src/abi.rs): it lists the two functions a module exports, the five it may import, and the CBOR values that go through them.

### Start

[`examples/cubes`](../crates/mumina-arcade-sdk/examples/cubes) is a small 3D game to start from: 100 lines for the server, 300 for the players. Build it, pack it and look at it:

```sh
rustup target add wasm32-wasip1
cargo build --release --target wasm32-wasip1 -p mumina-arcade-sdk --features gpu \
  --example cubes_server --example cubes_client
cd target/wasm32-wasip1/release/examples
cargo run -p mumina-arcade-tool -- pack ../../../../crates/mumina-arcade-sdk/examples/cubes/game.toml \
  --server cubes_server.wasm --client cubes_client.wasm -o cubes.mgame
cargo run -p mumina-arcade-tool -- try cubes.mgame --players 3 --do 0.5:+ArrowRight --picture cubes.png
```

In a repository of your own, take the kit from Mumina's, all from one commit:

```toml
[dependencies]
mumina-arcade-sdk = { git = "https://github.com/Swamper420/mumina", rev = "<commit>", features = ["gpu"] }
```

Each half is a crate with `crate-type = ["cdylib"]`. Rules that both need go into a third one.

### Describe it: `game.toml`

```toml
api = 1                 # The version of the arcade it is made for
id = "pong"             # For good: saved data belongs to it
name = "Pong"
version = "1.0.0"
summary = "Two paddles and a ball."
author = "You"
max_players = 2         # In one room. 8 if you leave it out
rooms = "rooms"         # Or "world": everybody is in one game
touch = true            # false hides it on phones
landscape = false       # true turns phones sideways
gpu = false             # true if it can't do without a graphics card
permissions = []        # "presence" and "microphone"
listens = []            # Such as "draw-and-guess/solved"
```

An `icon.png` beside it, square and up to 64 KiB, goes in as well.

### The server half

```rust
use mumina_arcade_sdk::{ServerEvent, ServerGame, To, server, server_game};

struct Counter {
    taps: u32,
}

impl ServerGame for Counter {
    fn start(_room: Option<String>) -> Self {
        Self { taps: server::load("taps").unwrap_or(0) }
    }

    fn event(&mut self, event: ServerEvent) {
        match event {
            ServerEvent::Join(player) => server::send(To::One(player.id), &self.taps),
            ServerEvent::Message { .. } => {
                self.taps += 1;
                server::send(To::Everyone, &self.taps);
            }
            ServerEvent::Stop => {
                let _ = server::save("taps", &self.taps);
            }
            _ => {}
        }
    }
}

server_game!(Counter);
```

Players can send anything, so check every message. For a game that moves, call `server::tick_every(Some(33))` and send positions with `send_latest`: somebody with a slow connection then skips old ones instead of falling behind.

### The client half

It implements `ClientGame` the same way. `event` returns when to draw next: `Wake::NextFrame` while something moves, `Wake::After(ms)`, or `Wake::Idle` until something happens. A game that rests costs no battery.

There are three ways to draw, and you can mix them:

- **With the graphics card**: `gpu::open` gives you an ordinary [`wgpu`](https://wgpu.rs) device, for 2D and 3D, with your own shaders in WGSL. Render and compute pipelines work. Draw into a `gpu::Canvas` and present it.
- **Pixel by pixel**: `client::present` shows an RGBA picture you made yourself.
- **With [Slint](https://slint.dev)**: `mumina-arcade-slint` runs Slint screens in the sandbox and has Mumina's own buttons, lists and text fields. That is handy for games with many menus. `Overlay` puts them on top of what the graphics card drew.

`ClientStart::gpu` is `None` on devices without a usable graphics card. If your game has no other way to draw, say `gpu = true` in `game.toml`.

`sound::Mixer` plays sounds, and `client::queue_sound` takes samples as they are. Fingers arrive as pointers with numbers from 1, several at once. The mouse is number 0. `Screen::touch` says whether to show buttons for thumbs, and `Screen::scale` how large to draw text.

### Try it

`mumina-arcade try` runs both halves without a server or a window, shows how long they take, and saves a picture. `--do` plays: `--do 1:Enter`, `--do 2:+ArrowUp` to hold a key, `--do "3:tap 100,200"`. `--touch` pretends to be a phone, and `--no-gpu` a device without a graphics card. What a game prints shows up there, and otherwise in the log of the server or the app.

Tests on your computer can call `event` directly. `mumina_arcade_sdk::testing` tells you what the game sent.

## What a game can do

| | Server half | Client half |
|---|---|---|
| Messages | `server::send`, `send_latest` | `client::send` |
| Time | `tick_every`, `ServerEvent::Tick` | `Wake`, `ClientEvent::Frame` |
| Save | `load`, `save`, `delete`, `keys`: for all rooms, on the server | The same, on the device and for this server |
| Players | `Join`, `Leave`, `Changed`, `kick`, `close` | `ClientStart::me` |
| The Arcade | `set_activities`: what a room, or a world, shows there. `nudge`: something waits for a person | `close` |
| Other games | `publish` a topic. `listens` in `game.toml` lists those to hear | |
| Device | | Keyboard on the screen, clipboard, save a picture |
| With a permission | `presence`: who is online and in which channel, and the game runs all the time | `microphone`: a few seconds, asked every time |

`account` in `Player` stays the same for a person on this server, so use it for saved data. Someone who opens a game on two devices is two players with one account.

### Versions

`api` is the version of everything above. Mumina adds to it without changing the number, and a game ignores events it doesn't know. A game that needs a newer version than the server or an app has is refused with a message that says so.

When both halves change together, nothing can go wrong: an app only plays the version its server has.

## Limits

| | Server half | Client half |
|---|---|---|
| Memory | 256 MB for each room | 1 GB |
| Time for one event | 1 s, 10 s to start | 5 s, 20 s to start |
| Saved data | 256 MB for each game, 4 MB for each value | 64 MB for each server, 4 MB for each value |

A message may have 900 KB. A game may have 32 rooms, and a server 64 games. Graphics memory is limited to 2 GB, and to 512 MB on phones. There are no threads.
