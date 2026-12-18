Bully: Scholarship Edition on PC (Xbox 360 recomp)
===================================================

BRING YOUR OWN GAME: this zip contains no game files. You need your own Xbox 360 disc image of
Bully: Scholarship Edition (USA, .iso).

1. Double-click "Play Bully.exe" and pick your disc image.
2. The first time it builds the game for your PC (15 to 60 minutes). It asks nothing and downloads
   free compilers by itself if your PC has none (about 1.6 GB, once).
3. Every later click goes straight to the game.

Settings: BullyRecomp.ini in %LOCALAPPDATA%\bully-pc (made on the first start, with comments).
Portable: put a file named portable.txt next to Play Bully.exe to keep everything in this folder.

Faster renderer (experimental): on handhelds and other low-power PCs, set
   bully_renderer = regpu
in BullyRecomp.ini (in [Graphics]) for about twice the frame rate. Set it back to standard to return.
If it ever fails to start, the next start uses the standard renderer by itself.

Controller: as on the Xbox 360. Keyboard: WASD move, arrows camera, Space = A.

Inside: Play Bully.exe (the launcher), xdvdfs.exe (reads the disc image), source\ (BullyRecomp's
code), rexglue\ (the ReXGlue SDK), regpu\ (the optional ReGPU renderer), recomplauncher.json,
licenses.

More: https://github.com/meandmydawgcoco-collab/bully-pc
Bully is a trademark of Rockstar Games / Take-Two Interactive. Not affiliated with or endorsed by them.

REQUEST A FEATURE
Is there something you'd like to see? Open an issue at
https://github.com/meandmydawgcoco-collab/bully-pc/issues/new
and describe it. Feature requests are shared across all of these game ports,
and we'll try to add them to every game, not just this one.
