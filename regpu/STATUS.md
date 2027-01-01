# ReGPU for Bully: the optional faster renderer (since v0.1.4)

An optional renderer: [ReGPU](https://github.com/zer0ducksgiven/ReGPU) (Xbox 360 GPU on Direct3D 12) as a
ReXGlue GPU plugin, `rexgpu-regpu.dll`. Picked with `bully_renderer = regpu` in BullyRecomp.ini `[Graphics]`
(or RecompLauncher's Renderer setting, or `--bully_renderer regpu`); the standard renderer stays the default,
and Bully falls back to it when the DLL is missing, won't load, or crashed the last start
(`regpu-starting.flag`).

- `regpu/`: the plugin (adapted from ssx-recomp's, MIT), ssx-recomp's ReGPU patches 0001-0022, our
  0023, `build-regpu.ps1`.
- `bullyrecomp-changes/src/BullyRecomp_app.h`: the `bully_renderer` setting and the fallback.
- `bullyrecomp-changes/src/settings_ini.cpp`: the setting in the default INI.

## Measured (2026-12-18, ROG Xbox Ally X on mains power, 1280x720 window, autoplay wander seed 1, from 60 s)

| | standard | ReGPU |
|---|---|---|
| average fps | 28.8 | 59.6 |
| lowest 1-second fps | 18.0 | 46.0 |
| seconds under 55 fps | 174 of 174 | 4 of 173 |
| p99 frame time | 94 ms | 22 ms |
| memory | 1.1 GB | 1.7 GB |

Then the release as players get it (GitHub's zip, the one-click build, `bully_renderer = regpu` in the
INI, through `Play Bully.exe`), 10 minutes on another route (seed 2): no crash, average 59.2 fps,
29 of 531 seconds under 55 fps (short dips, the longest 8 s at 41-49 fps on reaching a new area,
likely shaders being compiled the first time), p99 23 ms, up to 2.5 GB.

Screenshots of both, every 40 s, compared by eye: the same picture (school grounds, fences, students,
HUD, radar, help text).

## The picture fix: `regpu-0023-tiles-side-by-side.patch`

Bully draws each frame's scene in 4 tiles (predicated tiling), 2x2: `[0,0-640,384]`, `[0,384-640,720]`,
`[640,0-1280,384]`, `[640,384-1280,720]` (`REGPU_TRACE_TILES=1`). ReGPU (like the games it was made with)
expected tiles stacked top to bottom only. Before the patch the left two tiles came out right, the
top-right one at the wrong size and the bottom-right one black. Three changes, in `src/gpu/renderer.cpp`:

1. **Resolve destination.** A resolve's base address is the tile's place in the 32x32-texel tiled image;
   only the rows above the tile were taken off to find the image's base, so the right-hand tiles became
   images of their own. The tile's columns (`left * 32 * bytes per pixel`) are taken off too.
   Off switch: `REGPU_NO_TILE_COLUMNS=1`.
2. **Tile-relative draws.** Draws that reset the window offset and draw in tile coordinates were moved
   down to the tile's row; now across to its column too (`TileState::originX`, viewport X).
   Off switch: `REGPU_NO_TILE_COLUMN_SHIFT=1`.
3. **Clear after a tile's resolve.** It readies the EDRAM for the next tile, drawn lower on the same host
   surface, so it was extended to the bottom, but only for tiles starting at column 0. The top-right
   tile's clear now readies the bottom-right one; before, that tile drew over the last frame's depth and
   showed only the sky gradient. (Also under `REGPU_NO_TILE_COLUMN_SHIFT`.)

None of these change anything for a game whose tiles all start at column 0.

## Shadows: `regpu-0024-32-bit-float-colour.patch` (v0.1.12)

Bully draws its 1024x1024 sun-shadow map as a colour image, k_32_FLOAT (colour format 14), and resolves it as
k_32_FLOAT (36). ReGPU kept every colour surface as RGBA16F, so distances came in steps of up to 1/2048 and far
walls shadowed themselves in broad stripes (the school's tower, seen from the gate). Such surfaces, their pipelines
and their resolves are R32_FLOAT now. Off switch: `REGPU_NO_FLOAT32_COLOR=1`. Same picture as the standard renderer
at 720p and 1440p, same speed (42.7 fps before, 42.9 after, RX 6550M at 720p).

## The graphics chip: `regpu-0025-choose-the-graphics-chip.patch` (v0.1.15)

ReGPU made its device on the first chip Windows lists. On most laptops with a graphics card beside built-in graphics
that is the built-in one, and the card sat idle. `REGPU_ADAPTER=n` picks the n-th (IDXGIFactory1::EnumAdapters1); Bully's
glue fills it from `d3d12_adapter`, which the launcher already sets to the card for the standard renderer. The speeds of
"an RX 6550M with ReGPU" above and in older notes were the built-in chip's. Measured on that PC (Radeon RX 6550M beside
Radeon Graphics, walking up to the school): 720p 53 fps on the card, 27 built in; 1440p 34 and 14.
The first start on a chip it hasn't used prepares the pipelines again (up to 45 s without a picture).

## Not tested yet

Cutscenes, interiors, night and rain with ReGPU (the automatic play wanders the school grounds by day).
