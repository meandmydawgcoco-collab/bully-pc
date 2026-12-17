# Remaster plan: what's in, what's being worked on

The remaster plan for this port lists many fixes and extras. This page says where each one stands,
honestly. "Works" means it's in the release and was checked running the real game.

## Works now

| Feature | Where it comes from | Setting |
|---|---|---|
| One-click build from your own disc, no questions, compilers downloaded if needed | this repo's launcher | — |
| Disc image read and checked (USA retail, title `5454081A`), `$SystemUpdate` left out | launcher | — |
| `--game_data_root` override | ReXGlue / BullyRecomp | command line |
| D3D12 renderer with the black-world fix (ROV render targets) | BullyRecomp | — |
| Internal resolution 1x to 3x, capped at 4K | BullyRecomp | `resolution_scale` |
| Sharper shadows with the scale (scaled shadow filter) | BullyRecomp SDK patch | `scaled_texture_size_constants` |
| 60 fps with a steady frame limiter (no catch-up bursts) | BullyRecomp | `bully_fps_limit` (60, 0 = off) |
| Timer thread waits on a high-resolution waitable timer instead of spinning | BullyRecomp SDK patch | — |
| VSync, frame pacing, exclusive fullscreen at 120 Hz, borderless | BullyRecomp SDK patches | `d3d12_vsync`, `fullscreen_exclusive`, … |
| Anisotropic filtering (off to 16x) | ReXGlue | `anisotropic_override` |
| FXAA, FSR / CAS upscaling and sharpening | ReXGlue | `swap_post_effect`, `present_effect` |
| Motion blur on/off | BullyRecomp | `bully_motion_blur` |
| Keyboard and mouse as a controller, mouse camera | ReXGlue | `mnk_mode`, `mnk_mouse` |
| Controller input fixes (no stuck directions on fast reversals) | BullyRecomp SDK patch | — |
| Settings file with comments, created on the first start | BullyRecomp | `BullyRecomp.ini` |
| In-game settings overlay (F4) | BullyRecomp | F4 |
| Portable mode (`portable.txt` or a `portable` folder) | launcher | — |
| Everything in one data folder (RecompLauncher's `{data}` when it starts the game) | launcher | — |
| Async shader compilation (no freezes on new shaders) | ReXGlue | `async_shader_compilation` |
| Automated playtesting with a PASS/FAIL report | BullyRecomp's autoplay | `autoplay.cmd` |
| No game files anywhere in the repo or the release, checked on every build | this repo's GitHub build | — |

## Being worked on

Each of these changes how the game itself behaves, so the part of Bully's code that does it has to
be found first (reverse engineering the recompiled code), then hooked. Each moves to the table above
only once it works in the game.

| Feature | What it needs |
|---|---|
| Crash minidumps (`logs/*.dmp`) and a crash log line with the build and settings | an unhandled-exception filter in BullyRecomp's start-up |
| `[Live]` / `[Restart Required]` badges and the restart banner in the settings overlay | the overlay's settings list |
| QPC frame limiter replacing `Sleep(16)` in `VdSwap`, 30/60/120/144/unlocked caps | BullyRecomp's limiter is the start; more caps and minigame clamps |
| `mftb` timebase scaled to 49.875 MHz | check the SDK's timebase source |
| High-FPS physics and minigame clamps | find the minigames' timing |
| Softlock recovery hotkey, AI sightline safety (Asylum / Galloway) | find the interaction and guard AI state |
| Hardened collision loader, bigger object pools, Music Class / Nutcrackin' crash guard | find the loaders and pools (SilentPatchBully shows where on PC) |
| Async buffered streaming | the file layer |
| Lighting presets (360 / PS2 warm tone), bloom, colourblind filters | new post-process passes |
| Draw distance / LOD multiplier | find the LOD distances |
| HUD scale, ultrawide safe zone, cutscene pillarbox, auto-hide HUD | find the HUD layout |
| Cutscene pause / skip, skip intro logos | find the cutscene and boot flow |
| Auto-save slots, quick save / load | save system |
| Photo mode, F1 performance overlay | camera and overlay |
| Controller glyphs (PlayStation, Switch, keyboard) | button prompt textures |
| Subtitle size, mash-to-hold assist | text and input hooks |
| Mods folder over the game's files, script hooks | the file layer |
| PS2 "Bully HD" texture pack support (from the player's own copy, never shipped) | texture replacement in the GPU plugin, and matching each PS2 texture to its Xbox 360 one |
| Unit tests: frame limiter, timebase, settings schema | with the features above |
