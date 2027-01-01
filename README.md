# Bully: Scholarship Edition on PC (Xbox 360 recomp)

> [!WARNING]
> **NEVER run random, untrusted PowerShell scripts from strangers.** Not from issues, comments, Discord or videos.
> A command like `iex (irm ...)` downloads and runs a program from someone else's site, and can take over your PC.
> This project never asks you to paste one: the only PowerShell it uses is in its own files and releases.
> If a comment tells you to run one, don't, and report it.

<a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>

**One click to play your own copy of Bully: Scholarship Edition (Xbox 360) natively on Windows.**
This packages [BullyRecomp](https://github.com/coole42-pixel/BullyRecomp), the static recompilation
of the game's code to Windows x64 built on the [ReXGlue SDK](https://github.com/rexglue/rexglue-sdk),
into a launcher that does every step for you.

> **BRING YOUR OWN GAME.** This repository and its releases contain **no game files** and never will:
> no disc image, no game code, no textures, no sounds. You need your own Xbox 360 disc of Bully:
> Scholarship Edition (USA, title `5454081A`) as an `.iso`. The game is built from it on your own PC.
> **USA (NTSC-U) disc only for now.** The European (PAL) and Japanese discs are different builds of
> the game's code, so they don't work; the launcher tells you straight away if you pick one.
> *Solo funciona el disco de EE. UU. (NTSC-U); el europeo (PAL) todavía no.*
> Bully is a trademark of Rockstar Games / Take-Two Interactive. This project is not affiliated with
> or endorsed by them.

## Play it

1. Download `BullyPC-v…-Windows-x64.zip` from [Releases](../../releases/latest) and unzip it anywhere.
2. Double-click **Play Bully.exe** and pick your disc image.
3. The first time, it builds the game for your PC (15 to 60 minutes, depending on the PC). It asks
   nothing: if your PC has no compiler it downloads the free LLVM compiler, CMake, Ninja and
   Microsoft's Windows SDK libraries by itself (about 1.6 GB, once). Every later click goes straight
   to the game.

Or install it from [RecompLauncher](https://recomplauncher.com): pick your disc there, and it does the
same, with the main settings on the game's page.

**Needs:** Windows 10 or 11 (64-bit), a DirectX 12 graphics card, about 12 GB of free disk space for the
build (3 GB of that is your disc's files), and 8 GB of memory or more. The build runs fewer jobs at
once when memory is short, so it doesn't run the PC out.

## What works

Tested on Windows 11 with the USA disc (see [docs/playtest.md](docs/playtest.md)):

- Boots through the logos and intro into the game; the opening scene, loading screens and the
  Bullworth tutorial play correctly; Jimmy runs around the school grounds with students about.
- 3 minutes of unattended play: no crashes, freezes or stalls.
- The one-click build tested end to end from a clean folder: disc read, code converted, 187 build
  steps, game started, saves, settings and log in the data folder.

What BullyRecomp itself covers, and its own measurements, are in its
[README](https://github.com/coole42-pixel/BullyRecomp#readme).

## Settings

`BullyRecomp.ini` in your data folder (created on the first start, with comments): resolution 1x to
3x (720p to 4K), fullscreen, exclusive fullscreen at 120 Hz, VSync, the 60 fps limit, motion blur,
texture filtering, FXAA, keyboard and mouse controls, the language of the texts (English, German, French, Spanish, Italian), and more. RecompLauncher shows the main ones on
the game's page.

### Faster renderer (experimental)

On low-power PCs such as handhelds, the standard renderer can't keep Bully at 60 fps. There's a second
one, [ReGPU](https://github.com/zer0ducksgiven/ReGPU), that is about twice as fast. The default,
**Automatic**, uses ReGPU on PCs with only built-in graphics (handhelds, thin laptops) or a graphics card with 4 GB of
memory or less, and on every PC when `resolution_scale` is above 1 (more than 720p), where the standard renderer gets
very slow even on the fastest cards. Otherwise it uses the standard renderer. On a laptop with both, the game runs on the graphics card. A graphics card the standard renderer can't draw the 3D world on (no
rasterizer-ordered views: Radeon RX 400/500 and older) gets ReGPU too. To choose yourself, set
`bully_renderer = standard` or `regpu` in `BullyRecomp.ini` (in the `[Graphics]` part), or pick
**Renderer** on the game's page in RecompLauncher. If ReGPU ever fails to start, the next start uses
the standard renderer by itself.

Measured on a ROG Xbox Ally X (1280x720 window, 3 minutes of the same automatic play):

| | Standard | ReGPU |
|---|---|---|
| Average fps | 28.8 | 59.6 |
| Seconds under 55 fps | 174 of 174 | 4 of 173 |
| Slowest 1% of frames | 94 ms | 22 ms |

ReGPU builds each of the game's graphics shaders the first time it's needed, so on its first run things can be missing or blurry for a while, longer on slower processors. It keeps them, so later runs are smooth. With a bigger graphics card at 720p, **Automatic** picks the standard renderer, which doesn't do this.

It's new: if something looks wrong with ReGPU that's right with the standard renderer, please
[open an issue](https://github.com/meandmydawgcoco-collab/bully-pc/issues/new) with a screenshot.

## Controls

A controller works as on the Xbox 360. Keyboard: WASD to move, arrow keys for the camera, Space = A.
Turn on `mnk_mouse = true` in the INI to use the mouse for the camera.

## Where things go

Everything is in one folder: `%LOCALAPPDATA%\bully-pc` (or RecompLauncher's data folder for the game,
or a `portable` folder next to the exe: put a `portable.txt` next to it). In it: `game` (your disc's
files), `user` (saves), `BullyRecomp.ini`, `logs`, `build` (the game program), `cache` (the
downloaded tools and the shader cache).

## For the curious

[for-nerds.md](for-nerds.md) explains how it works, what's in the zip and how the build is made.
[docs/remaster-status.md](docs/remaster-status.md) lists every fix and feature from the remaster plan
and where each one stands.

## Credits

- [coole42-pixel/BullyRecomp](https://github.com/coole42-pixel/BullyRecomp) (MIT): the recompilation
  itself, its fixes and its tools.
- [ReXGlue SDK](https://github.com/rexglue/rexglue-sdk): the Xbox 360 recompiler and runtime.
- [xdvdfs](https://github.com/antangelo/xdvdfs) (MIT): reads the disc image.
- [ReGPU](https://github.com/zer0ducksgiven/ReGPU) (MIT): the optional faster renderer, with the
  ReXGlue plugin and patches from [ssx-recomp](https://github.com/AmarilloNL/ssx-recomp) (MIT) and
  AMD's FidelityFX FSR 1 shaders (MIT).
- This launcher, its packaging and the playtesting: meandmydawgcoco-collab, made with Claude (Anthropic)
  through Claude Code.

🤖 Made with [Claude Code](https://claude.com/claude-code).

## Request a feature

Is there something you'd like to see? [Open an issue](https://github.com/meandmydawgcoco-collab/bully-pc/issues/new) and describe it. Feature requests are shared across all of these game ports, and we'll try to add them to every game, not just this one.
