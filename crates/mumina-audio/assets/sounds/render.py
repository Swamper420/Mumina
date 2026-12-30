"""Rebuild Dial-Up offline with Python, NumPy and FFmpeg.

foley.flac holds the edited, mono Sound effects in one-second slots. Only the
finished stereo Opus clips are embedded in Mumina. Times below are milliseconds.
"""
from functools import cache
from pathlib import Path
import subprocess

import numpy as np

ROOT = Path(__file__).parent
OUT = ROOT / "dial_up"
RATE = 48000
SLOTS = """
button switch toggle tick key return space
block knock tap tok
bolt slide shut lock door
flick page stamp pen sketch stroke scrape
shutter snick snap
plop pip pop
bowl glass cup bass tine pluck bell engine
""".split()


@cache
def sources():
    raw = subprocess.check_output([
        "ffmpeg", "-v", "error", "-i", ROOT / "foley.flac", "-f", "f32le", "-"
    ])
    slots = np.frombuffer(raw, dtype="<f4").reshape(len(SLOTS), RATE)
    return {name: np.trim_zeros(slot, "b") for name, slot in zip(SLOTS, slots)}


def hit(name, start=0, gain=1, speed=1, length=None, pan=0):
    """Change playback speed together with pitch, preserving the original attack."""
    source = sources()[name]
    x = np.interp(np.arange(0, len(source), speed), np.arange(len(source)), source)
    if length is not None and len(x) > length * 48:
        x = x[:length * 48]
        fade = len(x) * 2 // 3
        x[-fade:] *= np.cos(np.linspace(0, np.pi / 2, fade)) ** 2

    # Match the strongest 20 ms, with a ceiling on the gain of sharp transients.
    energy = np.cumsum(np.pad(x * x, (960, 960)))
    level = np.sqrt(np.max(energy[960:] - energy[:-960]) / 960)
    x *= gain / max(level, np.max(np.abs(x)) / 6)
    return start * 48, x[:, None] * np.sqrt([1 - pan, 1 + pan])


def render(name, peak, *layers):
    end = max(start + len(x) for start, x in layers)
    mix = np.zeros((max(48 * 155, end + 480), 2))
    for start, x in layers:
        mix[start:start + len(x)] += x
    # Round off the sharpest peaks without raising the noise floor in the tails.
    mix = np.tanh(mix * .35)
    mix *= peak / np.max(np.abs(mix))
    subprocess.run([
        "ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE),
        "-ac", "2", "-i", "-", "-c:a", "libopus", "-b:a", "128k",
        "-fflags", "+bitexact", OUT / (name + ".opus")
    ], input=mix.astype("<f4").tobytes(), check=True)


def controls():
    # The key bed carries the weight. A much quieter click marks contact.
    render("ui_click", .22, hit("key"), hit("tick", 3, .34, .82))
    render("ui_select", .19, hit("return", speed=1.32), hit("pen", 2, .22, .72))
    render("ui_primary", .26, hit("space"), hit("snap", 6, .48), hit("button", 17, .56))
    render("ui_back", .23, hit("snick", gain=.44, speed=.7), hit("key", 21, 1, .84))
    render("ui_toggle_on", .25, hit("return"), hit("toggle", 24, .61, .83))
    render("ui_toggle_off", .25, hit("switch", gain=.53, speed=.76), hit("space", 31))
    render("save_settings", .27, hit("bolt", speed=1.28), hit("tok", 76), hit("snap", 82, .5))
    for i, key in enumerate(["space", "key"]):
        render(f"ui_danger_{i}", .28, hit("stamp", gain=.55, speed=.79),
               hit(key, 44, 1, .8), hit("shut", 47, .64, 1.24, 132))
        render(f"fail_{i}", .33, hit("bolt", gain=.57, speed=.84, length=135),
               hit("button", speed=1.12), hit(key, 116, .8),
               hit("knock", 118, .94, .94, 240))


def voice():
    # Mute works like a latching broadcast switch. Deafen closes the whole case.
    render("mute", .32, hit("switch", gain=.71, speed=.76), hit("button", gain=.56),
           hit("space", 46), hit("tap", 48, .86, .73))
    render("unmute", .32, hit("key", speed=.87), hit("toggle", 43, .69, .94),
           hit("tok", 44, .9, 1.35))
    render("deafen", .33, hit("slide", speed=1.35, length=140), hit("door", gain=.94),
           hit("shut", 148, .87), hit("switch", 155, .39, .62))
    render("undeafen", .33, hit("shut", speed=1.08), hit("bolt", 14, .84),
           hit("block", 122, .63, 1.1, 260))

    # Local movement has a physical latch. Other people make smaller hollow knocks.
    render("join_channel", .34, hit("bolt", gain=.68, speed=1.18), hit("knock", length=185),
           hit("block", 95, .88, 1, 330, .13))
    render("leave_channel", .33, hit("block", speed=.89, length=185, pan=.12),
           hit("door", gain=.85, speed=1.24), hit("shut", 117, .9))
    render("peer_joined", .28, hit("tap", speed=.94), hit("block", 77, .77, 1.19, 215))
    render("peer_left", .27, hit("tok", speed=1.3), hit("knock", 81, .88, 1.15, 195))
    render("peer_joined_server", .23, hit("button", gain=.64), hit("pip", 21, .87, .92))
    render("peer_left_server", .23, hit("plop", speed=.88), hit("return", 31, .69, .89))
    render("bot_joined_channel", .29, hit("shutter", speed=1.35, gain=.55),
           hit("snap", 49), hit("button", 122), hit("pip", 135, .69, 1.27))

    render("peer_joined_kalle", .31, hit("knock", length=292),
           hit("block", 120, .79, .84, 340), hit("pluck", 128, .35, 1, 320))
    render("peer_joined_linuxinvuosi2026", .31, hit("tick", gain=.41), hit("tap"),
           hit("tok", 69, .78, 1.2), hit("bolt", 124, .52), hit("block", 164, 1, 1.25, 300))
    render("peer_joined_tappi", .31, hit("knock", speed=1.28, length=170, pan=-.17),
           hit("knock", 123, .86, 1.48, 240, .17), hit("snap", 130, .45))
    render("peer_joined_tomu", .31, hit("page", gain=.45), hit("tok", 24),
           hit("bowl", 127, .58, 1, 377), hit("stamp", 131, .38, .69))


def chat():
    # A paper flick out, a drop landing in. A mention gets a second, ringing tap.
    render("chat_send", .24, hit("key", gain=.76), hit("flick", gain=.72, speed=1.35))
    render("chat_image_send", .27, hit("shutter", gain=.62, speed=1.22),
           hit("space", 11), hit("page", 68, .69, 1.17))
    render("message_received", .19, hit("pop"), hit("button", gain=.34, speed=1.15))
    render("mentioned", .30, hit("plop", speed=1.17), hit("bowl", 5, .47, 1, 245),
           hit("glass", 121, .65, 1, 416), hit("tick", 120, .23))
    render("reaction_received", .19, hit("pip", speed=1.32), hit("pop", 53, .59, 1.94))
    render("file_shared", .25, hit("page", speed=1.13), hit("stamp", 119, .55),
           hit("plop", 127, .93))


def app():
    # A sprung catch and resonant tines, opening upwards and settling down again.
    render("app_startup", .34, hit("lock", gain=.65, speed=1.24), hit("knock", length=310),
           hit("bass", 9, .51, 1, 770), hit("tine", 112, .4, 1, 675, -.21),
           hit("pluck", 221, .57, 1, 576, .19), hit("glass", 229, .26))
    render("app_close", .31, hit("pluck", gain=.61, length=354, pan=.15),
           hit("door", gain=.83), hit("knock", 156, .8), hit("bass", 166, .57, 1, 540))
    render("connect", .33, hit("lock", speed=1.48), hit("tap", 1, .81, .9),
           hit("bowl", 107, .58, 1, 368), hit("pluck", 161, .52, 1, 425))
    render("disconnect", .32, hit("pluck", gain=.63, length=241), hit("slide", gain=.68),
           hit("shut", 142), hit("bass", 150, .49, 1, 337))
    render("screen_share_start", .32, hit("shutter", speed=.94), hit("key", 13),
           hit("glass", 143, .62, 1, 323))
    render("screen_share_stop", .29, hit("bowl", gain=.67, length=245),
           hit("shutter", 47, .73, 1.15), hit("return", 166, .94, .86))
    render("watch_party_start", .32, hit("space"), hit("slide", gain=.61),
           hit("snap", 80, .62), hit("shutter", 85, .62), hit("tine", 147, .54, 1, 460),
           hit("cup", 225, .33, 1, 421))
    render("watch_party_end", .30, hit("cup", gain=.45, length=339),
           hit("shutter", gain=.61, speed=.75), hit("knock", 217),
           hit("tine", 208, .46, 1, 342))
    render("music_started", .27, hit("pen", gain=.3), hit("button"),
           hit("bass", 7, .54, 1, 470), hit("pluck", 76, .52, 1, 471, .12))


def games():
    render("race_room_opened", .32, hit("toggle", gain=.61, speed=.65),
           hit("space"), hit("engine", 21, 1, 1.1))
    render("draw_game_started", .32, hit("page", gain=.75), hit("tok", 113),
           hit("sketch", 166, .67), hit("block", 313, .84, 1.25, 304))
    render("draw_start", .30, hit("pen", gain=.75), hit("button", gain=.64),
           hit("sketch", 42, .84, 1.22))
    render("draw_end", .30, hit("scrape", gain=.67), hit("flick", 82, .7),
           hit("stamp", 218, .69, .83), hit("knock", 220, 1, 1.27, 290))
    render("draw_close", .27, hit("stroke", gain=.69), hit("tap", 85, .96, 1.37))
    render("draw_correct", .31, hit("stamp", gain=.83), hit("block", length=230),
           hit("bell", 56, .28, .67, 475), hit("glass", 58, .54, 1, 420))
    for i, tap in enumerate(["tap", "tok"]):
        render(f"draw_time_low_{i}", .28, hit("snick", gain=.64), hit(tap, speed=1.24),
               hit("snap", 163, .63, .82), hit(tap, 167, .85, .88))
        render(f"draw_time_critical_{i}", .30, hit("tick", gain=.65), hit(tap),
               hit("switch", 71, .47, .77), hit("block", 77, .83, 1.35, 162))


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    controls()
    voice()
    chat()
    app()
    games()
