# 0026. Editing photos and videos before sending, and a camera on Android

Accepted for v10.4.0. Extends the attachments of [ADR 0003](0003-native-attachment-playback.md) and the Android client of [ADR 0013](0013-android-client.md).

## Context

A phone video is easily hundreds of MB, and a photo often shows more than it should: a face, an address, or in its hidden data the place where it was taken. Until now people needed another program to cut, shrink or black out something, and on Android another app to take the picture at all.

## Decision

1. **Editing happens on the attachment above the message box.** A click on it shows it full size, or plays it, as it will be sent; the pencil opens the editor. The original file is never changed. The edit can be opened again until the message is sent.
2. **Desktop and Android only.** The web client sends files as they are.
3. **Hidden data is removed by default** (`remove_hidden_data`): location, camera details and embedded previews of JPEG, PNG, WebP, HEIC, AVIF and MP4/MOV. Picture and sound are copied bit for bit. The setting is under *Photos and videos*. Other kinds of files are sent unchanged.
4. **The photo editor is a list of steps** (`mumina-photo`): crop, turn, light and colours, and marks (pen, shapes, text, blur, black out). Undo and redo move along the list, and the full-size picture is only painted at the end. Black out replaces the pixels and is the one to use for secrets. Blur is for looks: strong blur can sometimes be guessed back.
5. **The video editor cuts, resizes and removes the sound.** Sizes are the original, 4K to 480p, or "Fit under … MB". Each size has three qualities. The expected size is shown before converting. Without a new size the video is only cut and its pictures are copied, which is quick and lossless.
6. **HEVC on the device's own encoder first, then H.264 on it, then software.** What a device claims proves little, so an encoder counts only after it has encoded test pictures and they look the same when decoded. *Plays everywhere* chooses H.264, because some browsers and older computers cannot play HEVC.
7. **Bitrates grow slower than the number of pixels**, and never exceed what the source is worth. If the result is larger than the original, the original is sent.
8. **Nothing shrinks by itself.** Large videos get a hint with a button.
9. **Conversions run in the background**, one at a time, with progress and a stop button. A message sent meanwhile waits for them. Results live in the app's cache folder and are deleted when they are no longer needed, at the latest after a week.
10. **The camera is a screen inside the Android app** (`CameraActivity`), not the phone's own camera app. It is opened from the attach button, which asks there whether to take a picture or choose files. It takes one photo or one video, which lands above the message box like a picked file. It writes no location and nothing to the gallery. Videos are at most 1080p, in HEVC if the phone can record it and in H.264 otherwise. It is plain Java on Camera2 and `MediaRecorder`: CameraX would need Gradle and many libraries. The screen itself stays upright, and files are marked with how the phone was held.

11. **AVIF is decoded by `mumina-photo` itself** (added after v10.4.0), with `rav1d`, a Rust port of dav1d, and not by FFmpeg. The Android FFmpeg has no AV1 software decoder, and through our player FFmpeg lost transparency and could not join pictures made of tiles. `rav1d` is built without its assembly, which would need NASM; a 11 megapixel picture still opens in well under a second on a PC. An edited AVIF is saved like other photos, as JPEG, or as PNG if parts are see-through. Animated AVIF shows its first picture and cannot be edited.

12. **Both editors share one layout** (added after v10.4.1). On a desktop the photo tools are on the left and what they offer on the right; on a phone both are under the picture. The video editor fills the window in the same way.
13. **What is drawn stays an object.** It can be selected, moved, resized, restyled, copied and deleted until the photo is sent. There are also a highlighter, lines, boxes, circles, an eraser, crop shapes, mirroring, zoom, and four sliders for light and colours. Any colour can be mixed, typed as a code or taken from the photo. Mixed colours are only remembered until the app closes.
14. **Dragging a slider or a colour is one undo step**, and so is everything the eraser takes in one go. The video editor has undo too: a step is made when a handle or a choice is let go.
15. **Single letters are shortcuts**, except those someone uses as the voice key or a voice shortcut. The lists are in `photo_editor/keys.rs` and `video_editor/cutting.rs`, and `?` shows them.

Left out: ready-made filters, stickers, layers, turning or cropping videos, and joining several clips.

## Consequences

- The Android FFmpeg build now has encoders: MediaCodec for HEVC and H.264, AAC, and the MP4 writer. It stays LGPL, so Android has no x264. A phone without a working encoder can only cut.
- FFmpeg fills MediaCodec's input buffers without the padding some phones want at the end of each row, which turned videos into stripes. `apps/android/patches` makes it ask the encoder. Before Android 9 encoders can't say, so there the check of the test pictures decides.
- A cut without converting can only start at a key frame, so it may begin slightly before the handle. The editor says so.
- HDR videos are converted to ordinary colours.
- A photo that was taken but not sent is gone after the app restarts.
