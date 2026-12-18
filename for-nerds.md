# For nerds: how Bully PC works

## 1. The pipeline

```
your disc image (.iso)
   │  xdvdfs unpack                      (Play Bully.exe, once)
   ▼
game files (3 GB) ── default.xex (the game's PowerPC code)
   │  rexglue codegen BullyRecomp_manifest.toml   (30 s, 353 C++ files, 182 MB)
   ▼
generated C++ ── clang 18+ (MSVC target) + CMake + Ninja   (187 steps)
   ▼
BullyRecomp.exe + rexruntime.dll + rexgpu-xenos.dll (D3D12)
   │  --game_data_root=game --user_data_root=user --cache_root=cache/shaders --bully_ini=BullyRecomp.ini
   ▼
Bully, natively on Windows
```

Nothing from the game is in this repository or its releases. The generated C++ and the program are
made on the player's PC from their own disc and stay there.

## 2. What's in the release zip

| | |
|---|---|
| `Play Bully.exe` | the launcher (`launcher/`, Rust) |
| `source\` | [BullyRecomp](https://github.com/coole42-pixel/BullyRecomp) at the commit in `pins.txt` (MIT) |
| `rexglue\` | the [ReXGlue SDK](https://github.com/rexglue/rexglue-sdk) at `bd833a2` (BSD-3) with BullyRecomp's seven runtime patches applied, built by GitHub (`.github/workflows/sdk.yml`) |
| `xdvdfs.exe` | [xdvdfs](https://github.com/antangelo/xdvdfs) 0.8.3, built from source by GitHub |
| `regpu\` | `rexgpu-regpu.dll`, the optional ReGPU renderer (section 6), Microsoft's `d3dcompiler_47.dll` from the Windows SDK, and their licences |
| `recomplauncher.json` | RecompLauncher's manifest |

Why build the SDK: BullyRecomp was made with ReXGlue `0.10.0.24-dev.gbd833a2`, a development build no
longer offered for download, and it needs its own runtime patches (scaled textures and shadows, the
timer queue, performance, VSync, fullscreen refresh, controller input). GitHub builds that exact commit
with the patches (`sdk-bd833a2` release), once.

Every file in the zip gets an old date: a zip stores times without a time zone, so files zipped by
GitHub at 04:00 UTC unzip on a PC six hours behind as "from the future", and Ninja then thinks the SDK
keeps changing and re-runs CMake forever ("manifest still dirty after 100 tries"). That happened in
testing.

## 3. The launcher

`Play Bully.exe` with no arguments asks for the disc image once (remembered), builds if needed, then
plays. For RecompLauncher: `--prepare --game=<iso>` builds only, printing `progress <0..1> <text>`
lines and `progress 1 Already built` when the build is current; `--play` starts the game.

The steps of `--prepare`:

1. **Disc.** `xdvdfs unpack` into `game-unpacking`, `$SystemUpdate` removed, renamed to `game`. The
   XEX2 header's execution info (optional header `0x00040006`) must say title `5454081A`.
2. **Tools.** CMake and Ninja from `PATH` (or `C:\Program Files\CMake`), clang 18+ from
   `C:\Program Files\LLVM`. Missing ones are downloaded from their official GitHub releases with
   Windows' own `curl.exe` and unpacked with Windows' own `tar.exe`, into `cache\tools`: CMake 4.5.1,
   Ninja 1.13.2, LLVM 23.1.6. Without Visual Studio's C++ libraries (found with `vswhere`), Microsoft's
   CRT and Windows SDK are fetched with [xwin](https://github.com/Jake-Shadle/xwin) (which accepts
   Microsoft's license for them) and used with `-Xmicrosoft-windows-sys-root` and `lld`. No
   administrator rights, nothing installed system-wide. LLVM's `.tar.xz` is unpacked by the launcher itself
   (Rust `tar` + `xz2`): the `tar.exe` in many Windows versions can't read `.xz`. Set `BULLY_PC_FRESH_TOOLS=1`
   to make it act like a PC with no compilers, to test exactly that path.
3. **Codegen.** `source\` is copied to `src`, the disc's `default.xex` put in `src\assets`, and
   `rexglue codegen` run.
4. **Build.** CMake + Ninja, Release, `-march=x86-64-v2`, with
   `_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH` (new Visual Studio libraries refuse older clangs). Jobs
   at once: free memory / 2.5 GB, at least 1, at most the core count, so a PC with little memory
   isn't run out. Ninja's `[n/total]` lines become the progress bar.
5. **Stamp.** `built-with.txt` says which launcher version built it, so a new release rebuilds.

`--play` runs `build\BullyRecomp.exe` in the data folder (logs go to `logs`) with the data paths above.
Before that it copies `regpu\*.dll` beside the game (when changed), and adds a `bully_renderer = standard`
line to the `[Graphics]` part of an INI made by an older version, so the choice is there to change.

The data folder: `RECOMPLAUNCHER_DATA` when set (RecompLauncher's rule), else `portable\` next to the
exe when that folder or a `portable.txt` is there, else `%LOCALAPPDATA%\bully-pc`.

## 4. The GitHub builds

- `sdk.yml` (by hand or an `sdk-*` tag): the patched SDK, published as the `sdk-bd833a2` release.
  The first try failed: GitHub's preinstalled clang 20 is older than the newest Visual Studio library
  accepts, fixed by upgrading LLVM and the mismatch define.
- `release.yml` (every push; draft release on a `v*` tag): checks no game files are in the repo,
  runs the launcher's tests, builds it, xdvdfs and the ReGPU plugin (`regpu/build-regpu.ps1` against
  the `sdk-bd833a2` SDK), assembles and zips the release, and checks the zip has no game files.

## 5. How it was playtested

BullyRecomp's own autoplay: input fed inside the game (`XamInputGetState` overridden), A tapped through
the menus for 45 s, then seeded random wandering, with a report: crashes (named from the linker map),
hangs, stalls, black or frozen screens, frame pacing, and a screenshot every 10 s. Results in
[docs/playtest.md](docs/playtest.md).

## 6. ReGPU, the optional renderer

[ReGPU](https://github.com/zer0ducksgiven/ReGPU) emulates the Xbox 360 GPU on Direct3D 12 differently
from ReXGlue's own renderer and is about twice as fast on a handheld (numbers in
[regpu/STATUS.md](regpu/STATUS.md)). It loads as a ReXGlue GPU plugin, `rexgpu-regpu.dll`, beside the
game:

- `bullyrecomp-changes/src/BullyRecomp_app.h` adds the `bully_renderer` setting (`standard`/`regpu`):
  `OnPreSetup` loads the plugin, falls back to the standard renderer when it's missing or won't load,
  and when `regpu-starting.flag` (written at start, removed after 30 s or on a normal quit) shows the
  last ReGPU start crashed.
- `bullyrecomp-changes/src/settings_ini.cpp` puts the setting in the default INI.
- `regpu/` is the plugin: the glue (adapted from
  [ssx-recomp](https://github.com/AmarilloNL/ssx-recomp)'s, MIT), ReGPU pinned at `9171c2f`, ssx-recomp's
  22 patches and one of ours, built by `build-regpu.ps1`.

`regpu-0023-tiles-side-by-side.patch` is what made Bully's picture right. Bully draws its scene in four
tiles, 2x2 (640x384 each). ReGPU only expected tiles stacked top to bottom, so three things were off for
the right-hand tiles: the copy to memory started from the tile's row but not its column (the right
tiles became separate images), draws made relative to the tile weren't moved across to its column, and
the clear after each copy, which readies the next tile below it, was only done for the left column, so
the bottom-right tile drew over the last frame's depth and showed only the sky. Each fix has an off
switch for comparison (`REGPU_NO_TILE_COLUMNS`, `REGPU_NO_TILE_COLUMN_SHIFT`).

## 7. File map

```
launcher/                 Play Bully.exe (Rust)
pins.txt                  BullyRecomp and ReXGlue SDK commits
recomplauncher.json       RecompLauncher manifest
.github/workflows/        sdk.yml, release.yml
regpu/                    the optional ReGPU renderer: glue, patches, build-regpu.ps1, STATUS.md
bullyrecomp-changes/      this project's changes to BullyRecomp's source (renderer setting)
docs/                     playtest, remaster status, release notes
RELEASE-README.txt        README.txt in the zip
```
