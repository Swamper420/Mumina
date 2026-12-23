"""Rebuild Dial-Up offline with Python, NumPy and FFmpeg. No sample libraries."""
from pathlib import Path
import subprocess

import numpy as np

OUT = Path(__file__).with_name("dial_up")
RATE = 48000


def timebase(ms):
    return np.arange(48 * ms) / RATE


def grain(t, center, width, seed):
    """Band-limited friction, normalized to unit RMS."""
    rng = np.random.default_rng(seed)
    f = np.fft.rfftfreq(len(t), 1 / RATE)
    band = np.exp(-0.5 * ((f - center) / width)**2)
    band *= 1 - np.exp(-(f / 85)**4)
    x = np.fft.irfft(np.fft.rfft(rng.standard_normal(len(t))) * band)
    return x / x.std()


def layer(x, start, level, pan=0):
    x[-240:] *= np.linspace(1, 0, 240)
    return start * 48, level * x[:, None] * np.sqrt([1 - pan, 1 + pan])


def strike(hz, start=0, level=1, ms=155, hardness=.55, pan=0):
    """A padded impact on a hollow case. Higher modes damp faster than the body."""
    t = timebase(ms)
    age = t * 1000 / ms
    rng = np.random.default_rng(hz + start)
    body = np.zeros_like(t)
    for ratio, weight, damping in [(1, 1, 5), (1.57, .61, 7), (2.18, .52, 9),
                                   (3.53, .42, 12), (5.21, .24, 16), (7.8, .15, 22)]:
        phase = 2 * np.pi * hz * ratio * t + rng.uniform(-1, 1)
        body += weight * np.sin(phase) * np.exp(-age * damping)
    # A short contact patch over the low wooden resonance.
    body += .36 * grain(t, 290, 145, hz) * np.exp(-age * 8)
    body += hardness * grain(t, 980, 530, hz + ms) * np.exp(-age * 26)
    body *= 1 - np.exp(-t * 950)
    return layer(np.tanh(body * 1.15), start, level, pan)


def brush(start, ms, level, direction=1):
    """A felted sliding motion with diffuse edges and a moving stereo center."""
    t = timebase(ms)
    u = t * 1000 / ms
    envelope = np.sin(np.pi * u)**1.7
    center = grain(t, 310, 150, ms)
    sides = grain(t, 850, 390, ms + start + 1)
    x = envelope * (center + .38 * sides)
    pan = direction * (u - .5) * .85
    return start * 48, level * x[:, None] * np.sqrt(np.column_stack([1 - pan, 1 + pan]))


def chord(keys, start, ms, level, attack=12, spread=9):
    """Muted electric piano. Keep the low voice centered and chorus only the voicing above."""
    t = timebase(ms)
    result = []
    for i, key in enumerate(keys):
        phase = 2 * np.pi * 440 * 2**((key - 69) / 12) * t
        tone = np.sin(phase) + .36 * np.sin(phase * 2.003) * np.exp(-t * 9)
        tone += .14 * np.sin(phase * 3.01) * np.exp(-t * 18)
        if i:
            tone += .42 * np.sin(phase * 1.006)
        env = (1 - np.exp(-t * 1000 / attack)) * np.exp(-t * 4600 / ms)
        pan = [0, -.26, .28, -.16, .15][i]
        result.append(layer(tone * env, start + i * spread, level / (1 + i * .38), pan))
    return result


def render(name, *layers, peak=.34, room=.45):
    end = max(start + len(x) for start, x in layers)
    dry = np.zeros((end, 2))
    for start, x in layers:
        dry[start:start + len(x)] += x
    # Diffuse short room response, with independent early reflections on each side.
    mix = np.zeros((end + 48 * 90, 2))
    mix[:end] = dry
    t = timebase(90)
    for side in range(2):
        ir = grain(t, 680, 550, 93 + side) * np.exp(-t * 44)
        ir[:380 + side * 97] = 0
        ir *= .055 * room / np.linalg.norm(ir)
        size = len(mix)
        wet = np.fft.irfft(np.fft.rfft(dry[:, side], size) * np.fft.rfft(ir, size), size)
        mix[:, side] += wet
    mix = np.tanh(mix * 1.12 / np.abs(mix).max())
    mix *= peak / np.abs(mix).max()
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "f32le", "-ar", str(RATE),
                    "-ac", "2", "-i", "-", "-c:a", "libopus", "-b:a", "128k",
                    "-fflags", "+bitexact", OUT / (name + ".opus")],
                   input=mix.astype("<f4").tobytes(), check=True)


def main():
    OUT.mkdir(exist_ok=True)
    notices()
    # A low D and an open fifth anchor the sign-on. Close settles back onto D.
    render("app_startup", strike(92, ms=265), brush(5, 335, .11),
           *chord([38, 45, 54, 59], 12, 1120, .8, 24, 28),
           *chord([45, 52, 57, 61], 342, 970, .52, 38, 13), peak=.39, room=1)
    render("app_close", brush(0, 230, .11, -1), *chord([45, 52, 59], 0, 410, .54),
           strike(89, 169, .58, 244), *chord([38, 45, 54], 165, 625, .65, 24), room=.85)
    render("connect", strike(114, ms=204), strike(178, 59, .38, 92),
           *chord([40, 47, 54, 59], 52, 635, .68), peak=.38)
    render("disconnect", brush(0, 154, .12, -1), *chord([40, 47, 50], 0, 443, .65),
           strike(98, 121, .87, 190))
    render("join_channel", strike(116, ms=193), *chord([45, 52, 59], 23, 389, .53))
    render("leave_channel", *chord([42, 49], 0, 282, .53), strike(107, 67, .92, 175))
    render("peer_joined_server", strike(136, ms=143), brush(0, 161, .095), peak=.24)
    render("peer_joined", strike(132, ms=162), *chord([47, 54], 23, 346, .48), peak=.28)
    render("peer_left", brush(0, 142, .15, -1), strike(112, 63, .78, 123), peak=.26)
    render("bot_joined_channel", strike(184, ms=92), strike(117, 53, .96, 142),
           brush(47, 165, .11), peak=.28)

    # Recognizable by rhythm and texture even on a small mono speaker.
    render("peer_joined_kalle", strike(110, ms=205),
           *chord([38, 45, 52, 54], 5, 569, .76, 11, 33))
    render("peer_joined_linuxinvuosi2026", strike(154, ms=99), strike(201, 49, .43, 76),
           strike(103, 133, .84, 175), *chord([40, 47, 57], 125, 390, .46))
    render("peer_joined_tappi", strike(149, ms=124, pan=-.16),
           strike(119, 108, 1.15, 195, pan=.16), *chord([43, 50], 106, 325, .39))
    render("peer_joined_tomu", brush(0, 247, .12), strike(96, 76, .64, 225, .28),
           *chord([41, 48, 55, 60], 17, 604, .67, 39, 14))

    # Lever down ends with the heavier stop. Lever up releases into a little air.
    render("mute", strike(193, ms=80), strike(115, 42, 1.33, 155), peak=.31)
    render("unmute", strike(115, ms=127), strike(188, 54, .71, 89), brush(20, 129, .10), peak=.31)
    render("deafen", brush(0, 148, .14, -1), strike(162, 34, .68, 84), strike(89, 111, 1.22, 226))
    render("undeafen", strike(92, ms=209), brush(21, 213, .13), strike(161, 133, .64, 111))

    # Frequent controls stay dry, short and unpitched.
    render("ui_click", strike(162, ms=85), strike(238, 19, .32, 61), peak=.21, room=.12)
    render("ui_select", strike(181, ms=76, hardness=.34), peak=.19, room=.12)
    render("ui_back", strike(142, ms=114), brush(0, 86, .09, -1), peak=.21, room=.18)
    render("ui_primary", strike(126, ms=135), strike(211, 27, .44, 75), peak=.26, room=.24)
    render("ui_toggle_on", strike(148, ms=119), strike(223, 35, .63, 76), peak=.24, room=.15)
    render("ui_toggle_off", strike(213, ms=72), strike(133, 34, 1.19, 122), peak=.24, room=.15)
    render("chat_send", strike(145, ms=107, hardness=.32), brush(0, 138, .14), peak=.24)
    render("chat_image_send", strike(188, ms=84), brush(7, 192, .14), strike(129, 83, .78, 133), peak=.26)
    render("save_settings", strike(152, ms=113), strike(104, 49, 1.1, 146),
           *chord([45, 52, 56], 49, 282, .33), peak=.28)
    render("screen_share_start", brush(0, 289, .13), strike(112, 52, .78, 167),
           *chord([43, 50, 57], 62, 498, .59, 21, 25))
    render("watch_party_start", strike(89, ms=271), brush(17, 344, .11),
           *chord([36, 43, 52, 59], 0, 838, .89, 23, 23), room=.95)
    render("draw_game_started", strike(126, ms=165), strike(170, 104, .55, 124),
           strike(103, 227, 1, 205), *chord([38, 45, 54, 57], 221, 603, .78))
    render("draw_start", brush(0, 159, .13), strike(143, 56, .92, 146),
           *chord([45, 52], 54, 286, .42))
    render("draw_end", *chord([45, 52, 57], 0, 353, .56),
           strike(99, 147, .82, 212), *chord([38, 45, 54], 146, 545, .64))
    render("draw_correct", strike(156, ms=110), *chord([52, 59, 64, 68], 14, 420, .72, 14, 24),
           peak=.34)
    render("draw_close", brush(0, 140, .11), strike(148, 22, .65, 130),
           *chord([50, 57, 62], 24, 310, .54, 16, 18), peak=.28)
    for i, shift in enumerate([0, 11]):
        render(f"draw_time_low_{i}", strike(166 + shift, ms=109),
               strike(123 + shift, 164, .87, 127), peak=.29)
        render(f"draw_time_critical_{i}", strike(137 + shift, ms=157, hardness=.83),
               strike(212 - shift, 31, .45, 79), peak=.30)
        render(f"fail_{i}", strike(114 + shift, ms=178), strike(92 + shift, 119, .89, 202),
               *chord([39, 46, 49], 19, 418, .58))
        render(f"ui_danger_{i}", strike(149 + shift, ms=95),
               strike(103 + shift, 58, 1.1, 143), peak=.26)


def notices():
    """Things that happen without you: chat, sharing and an opened race room."""
    # Received messages answer chat_send from below, and get softer the less they matter.
    render("message_received", strike(158, ms=95, hardness=.28),
           *chord([57], 18, 205, .24), peak=.17, room=.3)
    render("mentioned", strike(150, ms=105, hardness=.3), *chord([57, 64], 8, 300, .62, 9),
           *chord([64, 69], 148, 390, .7, 9), peak=.31, room=.6)
    render("reaction_received", *chord([69], 0, 170, .5, 6), *chord([76], 74, 230, .42, 6),
           strike(214, ms=62, level=.35, hardness=.3), peak=.18, room=.35)
    render("file_shared", brush(0, 175, .14), strike(133, 92, .8, 130),
           *chord([52, 59], 104, 275, .36), peak=.24)
    # The reverse of their starts: the chord falls, the brush leaves to the other side.
    render("screen_share_stop", *chord([50, 57], 0, 330, .5, 14),
           brush(48, 236, .13, -1), strike(104, 171, .72, 160), peak=.27)
    render("watch_party_end", *chord([47, 54, 59], 0, 470, .66, 20, 15),
           *chord([36, 43, 52], 214, 610, .72, 24, 19), brush(120, 260, .09, -1), room=.8, peak=.3)
    render("peer_left_server", brush(0, 150, .10, -1), strike(118, 72, .8, 132), peak=.2)
    render("music_started", *chord([45, 52, 57, 61], 0, 520, .6, 16, 41),
           strike(121, 176, .5, 150), peak=.26, room=.8)
    # Two blips of the throttle and a flag chord.
    render("race_room_opened", *rev(0, 210, 52, 96, .62), *rev(205, 395, 58, 148, .9),
           strike(131, 432, .75, 150), *chord([50, 57, 62, 66], 440, 560, .62, 9, 22),
           peak=.34, room=.6)


def rev(start, ms, low, high, level):
    """An engine note rising and settling back: a buzzy four-stroke, felted like the rest."""
    t = timebase(ms)
    u = t * 1000 / ms
    hz = low + (high - low) * np.sin(np.pi * u**.72)**1.3
    phase = 2 * np.pi * np.cumsum(hz) / RATE
    x = np.sin(phase) + .55 * np.sin(2 * phase + .4) + .34 * np.sin(3 * phase) + .2 * np.sin(5 * phase)
    x += .3 * grain(t, 420, 260, ms) * (hz - low) / (high - low)
    x = np.tanh(1.3 * x) * np.sin(np.pi * u)**.55
    return [layer(x, start, level * .8, -.12), layer(np.roll(x, 53), start, level * .5, .3)]


if __name__ == "__main__":
    main()
