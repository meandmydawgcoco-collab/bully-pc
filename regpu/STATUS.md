# ReGPU for Bully: experimental, not in a release yet

An optional renderer: [ReGPU](https://github.com/zer0ducksgiven/ReGPU) (Xbox 360 GPU on Direct3D 12) as a
ReXGlue GPU plugin, `rexgpu-regpu.dll`. Picked with `bully_renderer = regpu` in BullyRecomp.ini `[Graphics]`
(or `--bully_renderer regpu`); the standard renderer stays the default, and Bully falls back to it when the
DLL is missing, won't load, or crashed the last start (`regpu-starting.flag`).

- `regpu/`: the plugin (adapted from ssx-recomp's, MIT), ssx-recomp's ReGPU patches, `build-regpu.ps1`.
- `bullyrecomp-changes/src/BullyRecomp_app.h`: the `bully_renderer` setting and the fallback.

## Measured (2026-12-18, ROG Xbox Ally X, 1280x720 window, autoplay wander seed 1, after 60 s)

| | standard | ReGPU |
|---|---|---|
| average fps | 25.1 | 59.8 |
| seconds under 55 fps (of 183) | 183 | 1 |
| p99 frame time | 110 ms | 21 ms |
| memory | 0.9 GB | 1.6-3.0 GB |

## Blocker: the picture

Bully draws each frame in 4 tiles (predicated tiling), 2x2: `[0,0-640,384]`, `[0,384-640,720]`,
`[640,0-1280,384]`, `[640,384-1280,720]` (`REGPU_TRACE_TILES=1`). With ReGPU the left two come out right,
the top-right one is shown at the wrong size and the bottom-right one is black. Same with
`REGPU_DRAW_THREAD=0` (TileMerge on), `REGPU_NO_TILE_MERGE=1` and `--bully_motion_blur=false`.
The fix belongs in ReGPU's tile resolve / TileMerge for a 2x2 layout (its notes mention PGR4's tiles).
