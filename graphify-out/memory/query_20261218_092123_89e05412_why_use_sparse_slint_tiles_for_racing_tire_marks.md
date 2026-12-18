---
type: "query"
date: "2026-12-18T09:21:23.940383+00:00"
question: "Why use sparse Slint tiles for racing tire marks?"
contributor: "graphify"
---

# Q: Why use sparse Slint tiles for racing tire marks?

## Answer

Slint retains the last published Image. Calling make_mut_slice on the same SharedPixelBuffer copies all shared pixels even for a single tire dot. A full Coast Run layer required 1163520000 bytes of images over 240 skid updates. Only publish changed 64 by 64 tiles once per snapshot. The race view can follow the car (chase camera); the overview still fits the whole course. Standard terrain is 300 by 152 metres plus eight rows for elevation, producing 1500 by 800 pixels at the native scale.