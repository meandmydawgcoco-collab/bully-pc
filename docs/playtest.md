# Playtest

USA disc (title `5454081A`), Windows 11, a laptop with integrated graphics and 14 GB of memory, built
by this repo's launcher.

| # | What | Result |
|---|---|---|
| 1 | Disc image read and checked (title id) | Correct |
| 2 | Code conversion (ReXGlue codegen) | 353 files, 30 seconds, no errors |
| 3 | Build | 187 steps, about 12 minutes with 2 jobs at once |
| 4 | Boot, intro scene, "Welcome to Bullworth" loading screen | Correct |
| 5 | Tutorial at Bullworth: moving, camera, prompts, radar, other students | Correct, no graphics errors |
| 7 | One-click build from a clean folder (`Play Bully.exe --prepare`), then `--prepare` again and `--play` | Built in 8.5 minutes, second run "Already built", game played; saves in `user`, settings in `BullyRecomp.ini`, log in `logs` |
| 8 | v0.1.1: install on a simulated PC with no compilers (`BULLY_PC_FRESH_TOOLS=1`): every tool downloaded and unpacked by the launcher, then built and played 2.5 minutes | Downloaded CMake, Ninja, LLVM (unpacked by the launcher itself, issue #2) and Microsoft's SDK; 187/187 built; no crash |
| 9 | v0.1.1: `bully_fps_limit = 0` in the INI (issue #1) | The launcher set it back to 60 before starting; played with no crash |
| 6 | 3 minutes of unattended play (BullyRecomp's autoplay) | **PASS**: no crashes, freezes or stalls, 29 fps average on this PC's integrated graphics |

Not yet played: missions past the tutorial, the town, classes and minigames. Results are added here as
they're tested. Found a problem? [Open an issue](https://github.com/meandmydawgcoco-collab/bully-pc/issues)
(never attach game files or saves).
| 10 | v0.1.2 fix, Windows 11 | Pause menu → Options → tabs → back, scripted controller, 120 s | Options opens and closes, no crash (v0.1.0 crashed here for a player: unregistered function 0x824A0768) |
